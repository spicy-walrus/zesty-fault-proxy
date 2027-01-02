# Code that isn't ours

## ipstack

A phone's TCP over WireGuard, by Narrowlink, under the Apache License 2.0 ([its licence](ipstack/LICENSE)).

- **Version:** 1.1.1, commit [`3ebb250`](https://github.com/narrowlink/ipstack/commit/3ebb2507cc6ce58f009beed54d98218ebce814e8). The first commit here has its files unchanged, so `git log -p vendor/ipstack` shows what
  we did. Its examples, scripts and workflows are left out.
- **What we changed,** in `src/stream/tcb.rs` and `src/stream/tcp.rs`, with tests:
  1. *After a stop, all that was lost comes back at once.* As published, it resends one lost packet for each timer, and the timer doubles: 1, 2, 4, 8 seconds. With the line gone
     for 5 seconds, most downloads never finished. When the answers were only late, it notices by the first that comes sooner than a round trip, and stops: else up to
     the whole download would be sent twice.
     That needs little on its way at a time: we use 32 KB (`max_unacked_bytes`). The library doesn't adapt to a narrow line.
  2. *A gap in an upload no longer shrinks the window.* As published, it refuses packets it had allowed, and a phone can't tell from the answers that one is missing. So it waits
     for its own timer.
  3. *How much may be on its way can change while a connection is open,* for that one alone (`set_max_unacked_bytes`). As published, it is set once for all of them. Behind a line that
     zesty makes slow on purpose, 32 KB is too little.
  4. *A connection says which number the phone's first byte has* (`first_byte`), so that zesty can tell from the packets whether it has read all that was sent.
  5. *A line that loses packets.* The timer follows the measured round trip, from the handshake on (RFC 6298; 200 ms above the round trip, as Linux takes, not the
     RFC's whole second). Fewer than four segments in flight need fewer duplicates (RFC 5827). Selective acknowledgements are offered when the phone offers them, and
     used both ways (RFC 2018, 6675): every hole is repaired at once. A flight that ends in silence has its last segment sent once more after two round trips (RFC 8985 §7). Resends before the timer don't count towards closing a connection, and don't hold the timer off; a timer expiry forgets what the phone said it had (it may take it back), and once a line has let packets overtake, a gap waits a round trip before it counts. There is no congestion window: as before, what may be on its way is fixed.
     The table that measured it: `cargo test --locked --lib --manifest-path vendor/ipstack/Cargo.toml loss_table -- --ignored --nocapture`.
- **Used through** `[patch.crates-io]` in `Cargo.toml`, also by `cargo install` from git. The desktop app has a `Cargo.toml` of its own, which says it too: it opens no tunnel, but is built with the same code.
- **Its tests:** `cargo test --locked --lib --manifest-path vendor/ipstack/Cargo.toml`. CI runs them.
- **Known faults:** `cargo deny` says nothing about a crate from a folder (tried). So CI makes an empty project with the original in our version, and checks the advisories there as well.

**To go back to the original,** once a version has both fixes and a way to do the other two: take out `[patch.crates-io]` in both `Cargo.toml`, that step in CI and this folder, set the new version, run `cargo update ipstack` for both, and leave our tests in
`tests/wireguard.rs` as they are. `what_a_stop_lost_comes_back_at_once_and_not_one_packet_for_each_timer` and `a_gap_in_an_upload_changes_nothing_in_the_answers` fail while either fault is there.
