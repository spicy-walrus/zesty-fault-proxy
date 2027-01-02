//! Faults for a connection that nobody reads (docs/spec/01-rules.md, "Hosts that aren't read"). It knows two byte streams and a
//! fault, and nothing of TLS or of names: a port for another protocol takes the same.
//!
//! The one thing that must never happen: bytes go on after the app left, or after the fault that held them was undone. A write
//! would then reach the server twice, once late.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use futures_util::FutureExt as _;
use tokio::io::{AsyncRead, AsyncReadExt as _};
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
