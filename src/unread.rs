//! Faults for a connection that nobody reads (docs/spec/01-rules.md, "Hosts that aren't read"). It knows two byte streams and a
//! fault, and nothing of TLS or of names: a port for another protocol takes the same.
//!
//! The one thing that must never happen: bytes go on after the app left, or after the fault that held them was undone. A write
//! would then reach the server twice, once late.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use futures_util::FutureExt as _;
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio::time::Instant;

/// So many connections are held at once, in all of the daemon. One more is closed, which sends nothing on either.
pub const MOST_HELD: usize = 256;
/// The longest that a `hang` holds one, as for a request that hangs.
pub const LONGEST: Duration = Duration::from_secs(600);
/// A held app's hello is a few hundred bytes. One that sends more is closed rather than remembered.
const MOST_KEPT: usize = 64 * 1024;
/// How often a held connection is asked about its fault.
const LOOK: Duration = Duration::from_millis(100);

/// A place among the held ones, given back when dropped.
pub struct Place<'a>(&'a AtomicUsize);

impl<'a> Place<'a> {
    /// None: too many are held.
    pub fn take(held: &'a AtomicUsize) -> Option<Self> {
        held.try_update(Ordering::SeqCst, Ordering::SeqCst, |n| (n < MOST_HELD).then_some(n + 1)).ok().map(|_| Self(held))
    }
}

impl Drop for Place<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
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

/// How a connection that has gone on is broken.
#[derive(Debug, Clone, Copy, Default)]
pub struct Shape {
    /// Bytes a second, each way.
    pub up: Option<u64>,
    pub down: Option<u64>,
    pub cut_after: Option<Duration>,
    /// The connection breaks at the first byte of the server's beyond these.
    pub cut_beyond: Option<u64>,
}

/// What went on, each way, and whether the cut ended it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Carried {
    pub up: u64,
    pub down: u64,
    pub cut: bool,
}

/// A piece of at most this is read and passed on at a time, so that a rate is felt.
const PIECE: usize = 4096;

async fn one_way(mut first: &[u8], from: &mut (impl AsyncRead + Unpin), to: &mut (impl AsyncWrite + Unpin), rate: Option<u64>, most: Option<u64>, passed: &mut u64) -> std::io::Result<bool> {
    let mut piece = [0; PIECE];
    let started = Instant::now();
    let mut paced = 0u64;
    loop {
        // What was kept while it was held goes first, at the same rate as all that follows.
        let n = if first.is_empty() { from.read(&mut piece).await? } else { first.read(&mut piece).await? };
        if n == 0 {
            to.shutdown().await?;
            return Ok(false);
        }
        let room = most.map_or(n, |most| usize::try_from(most.saturating_sub(*passed)).unwrap_or(usize::MAX).min(n));
        if let Some(rate) = rate {
            paced += room as u64;
            tokio::time::sleep_until(started + Duration::from_micros(paced.saturating_mul(1_000_000) / rate.max(1))).await;
        }
        to.write_all(&piece[..room]).await?;
        *passed += room as u64;
        if room < n {
            return Ok(true);
        }
    }
}

/// Carries a connection both ways as `shape` says, until either side ends it or it is cut. `first`: what the app sent that has
/// not gone on yet.
pub async fn carry(app: &mut (impl AsyncRead + AsyncWrite + Unpin), server: &mut (impl AsyncRead + AsyncWrite + Unpin), shape: Shape, first: &[u8]) -> Carried {
    let (mut from_app, mut to_app) = tokio::io::split(app);
    let (mut from_server, mut to_server) = tokio::io::split(server);
    let mut carried = Carried::default();
    let (mut up, mut down) = (0, 0);
    let cut = {
        let upward = one_way(first, &mut from_app, &mut to_server, shape.up, None, &mut up);
        let downward = one_way(&[], &mut from_server, &mut to_app, shape.down, shape.cut_beyond, &mut down);
        let due = async {
            match shape.cut_after {
                Some(after) => tokio::time::sleep(after).await,
                None => std::future::pending().await,
            }
        };
        tokio::pin!(upward, downward, due);
        let (mut up_over, mut down_over) = (false, false);
        loop {
            tokio::select! {
                () = &mut due => break true,
                done = &mut downward, if !down_over => match done {
                    Ok(true) => break true,
                    Ok(false) => down_over = true,
                    Err(_) => break false,
                },
                done = &mut upward, if !up_over => match done {
                    Ok(_) => up_over = true,
                    Err(_) => break false,
                },
            }
            if up_over && down_over {
                break false;
            }
        }
    };
    (carried.up, carried.down, carried.cut) = (up, down, cut);
    carried
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_many_are_held_and_no_more() {
        let held = AtomicUsize::new(0);
        let places: Vec<_> = std::iter::from_fn(|| Place::take(&held)).take(MOST_HELD + 1).collect();
        assert_eq!(places.len(), MOST_HELD);
        drop(places);
        assert!(Place::take(&held).is_some() && held.load(Ordering::SeqCst) == 0);
    }
}
