//! Faults for a connection that nobody reads (docs/spec/01-rules.md, "Hosts that aren't read"). It knows two byte streams and a
//! fault, and nothing of TLS or of names: a port for another protocol takes the same.
//!
//! The one thing that must never happen: bytes go on after the app left, or after the fault that held them was undone. A write
//! would then reach the server twice, once late.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use futures_util::FutureExt as _;
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio::time::Instant;

/// So many connections are held at once, in all of the daemon. One more is closed, which sends nothing on either.
pub const MOST_HELD: usize = 256;
/// And so many of one session's, so that one app that keeps trying leaves the others theirs.
pub const MOST_EACH: usize = 64;
/// The longest that a `hang` holds one, as for a request that hangs.
pub const LONGEST: Duration = Duration::from_secs(600);
/// A held app's hello is a few hundred bytes. One that sends more is closed rather than remembered.
const MOST_KEPT: usize = 64 * 1024;
/// How often a held connection is asked about its fault.
const LOOK: Duration = Duration::from_millis(100);

/// How many each session holds.
#[derive(Default)]
pub struct Places(Mutex<HashMap<u64, usize>>);

/// A place among the held ones, given back when dropped.
pub struct Place(Arc<Places>, u64);

impl Places {
    /// A place for one of `session`'s. Err: why there is none.
    pub fn take(self: &Arc<Self>, session: u64) -> Result<Place, &'static str> {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if held.values().sum::<usize>() >= MOST_HELD {
            return Err("256 are held at once in all");
        }
        let its = held.entry(session).or_default();
        if *its >= MOST_EACH {
            return Err("this session holds 64 at once already");
        }
        *its += 1;
        Ok(Place(self.clone(), session))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut held = self.0.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(its) = held.get_mut(&self.1) {
            *its -= 1;
            if *its == 0 {
                held.remove(&self.1);
            }
        }
    }
}

/// Holds the connection for `time`, keeping what the app sends in `head`. True: it may go on now. False: never, as the app
/// has left, sent more than is kept, or `still` says that the fault is over.
pub async fn hold<S: AsyncRead + Unpin>(io: &mut S, head: &mut Vec<u8>, time: Duration, still: impl Fn() -> bool) -> bool {
    let until = Instant::now() + time;
    let mut look = tokio::time::interval(LOOK);
    loop {
        tokio::select! {
            biased;
            read = io.read_buf(head) => if !matches!(read, Ok(n) if n > 0) || head.len() > MOST_KEPT {
                return false;
            },
            _ = look.tick() => if !still() {
                return false;
            },
            () = tokio::time::sleep_until(until) => break,
        }
    }
    still() && there(io, head)
}

/// Whether the app is still there, by what can be read without waiting. Asked again right before anything goes on.
pub fn there<S: AsyncRead + Unpin>(io: &mut S, head: &mut Vec<u8>) -> bool {
    loop {
        match io.read_buf(head).now_or_never() {
            None => return head.len() <= MOST_KEPT,
            Some(Ok(n)) if n > 0 && head.len() <= MOST_KEPT => {}
            Some(_) => return false,
        }
    }
}

/// A piece of at most this is read and passed on at a time, so that a rate is felt.
const PIECE: usize = 4096;

/// What one direction of a slowed or cut connection has passed, and what is left of it.
pub struct Meter {
    /// Bytes a second.
    rate: Option<u64>,
    /// The connection breaks at the first byte beyond these.
    most: Option<u64>,
    /// When what has gone on so far is through, at that rate.
    due: Instant,
    /// Shared, so that it can still be read when the connection is dropped half way.
    passed: Arc<AtomicU64>,
}

impl Meter {
    pub fn new(rate: Option<u64>, most: Option<u64>) -> Self {
        Self { rate, most, due: Instant::now(), passed: Arc::default() }
    }

    pub fn passed(&self) -> Arc<AtomicU64> {
        self.passed.clone()
    }

    /// Passes `bytes` on. True: the cut is here, and not all of them went.
    pub async fn pass(&mut self, bytes: &[u8], to: &mut (impl AsyncWrite + Unpin)) -> std::io::Result<bool> {
        let left = self.most.map(|most| most.saturating_sub(self.passed.load(Ordering::SeqCst)));
        let room = left.map_or(bytes.len(), |left| usize::try_from(left).unwrap_or(usize::MAX).min(bytes.len()));
        if let Some(rate) = self.rate {
            // From now, if nothing is still owed: a rest earns no burst.
            self.due = self.due.max(Instant::now()) + Duration::from_micros((room as u64).saturating_mul(1_000_000) / rate.max(1));
            tokio::time::sleep_until(self.due).await;
        }
        to.write_all(&bytes[..room]).await?;
        self.passed.fetch_add(room as u64, Ordering::SeqCst);
        Ok(room < bytes.len())
    }
}

async fn one_way(first: &[u8], from: &mut (impl AsyncRead + Unpin), to: &mut (impl AsyncWrite + Unpin), meter: &mut Meter) -> std::io::Result<bool> {
    // What was kept while it was held goes first, at the same rate as all that follows.
    for piece in first.chunks(PIECE) {
        if meter.pass(piece, to).await? {
            return Ok(true);
        }
    }
    let mut piece = [0; PIECE];
    loop {
        let n = from.read(&mut piece).await?;
        if n == 0 {
            to.shutdown().await?;
            return Ok(false);
        }
        if meter.pass(&piece[..n], to).await? {
            return Ok(true);
        }
    }
}

/// Carries a connection both ways, each by its meter, until either side ends it, it is cut, or `until`. True: it was cut.
/// `first`: what the app sent that has not gone on yet.
pub async fn carry(app: &mut (impl AsyncRead + AsyncWrite + Unpin), server: &mut (impl AsyncRead + AsyncWrite + Unpin), up: &mut Meter, down: &mut Meter, until: Option<Instant>, first: &[u8]) -> bool {
    let (mut from_app, mut to_app) = tokio::io::split(app);
    let (mut from_server, mut to_server) = tokio::io::split(server);
    let upward = one_way(first, &mut from_app, &mut to_server, up);
    let downward = one_way(&[], &mut from_server, &mut to_app, down);
    let due = async {
        match until {
            Some(at) => tokio::time::sleep_until(at).await,
            None => std::future::pending().await,
        }
    };
    tokio::pin!(upward, downward, due);
    let (mut up_over, mut down_over) = (false, false);
    loop {
        tokio::select! {
            () = &mut due => return true,
            done = &mut downward, if !down_over => match done {
                Ok(true) => return true,
                Ok(false) => down_over = true,
                Err(_) => return false,
            },
            done = &mut upward, if !up_over => match done {
                Ok(_) => up_over = true,
                Err(_) => return false,
            },
        }
        if up_over && down_over {
            return false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_holds_its_share_and_all_together_no_more_than_so_many() {
        let places: Arc<Places> = Arc::default();
        let mine: Vec<_> = std::iter::from_fn(|| places.take(1).ok()).take(MOST_EACH + 1).collect();
        assert_eq!(mine.len(), MOST_EACH);
        assert!(places.take(1).is_err_and(|why| why.contains("this session")) && places.take(2).is_ok(), "another has its own");
        let all: Vec<_> = (2..=10).flat_map(|s| std::iter::from_fn(|| places.take(s).ok()).take(MOST_EACH).collect::<Vec<_>>()).collect();
        assert_eq!(mine.len() + all.len(), MOST_HELD);
        assert!(places.take(11).is_err_and(|why| why.contains("in all")));
        drop((mine, all));
        assert!(places.0.lock().expect("nobody panicked").is_empty());
    }
}
