# Next release

Collected while merging. Short and for people; what only we notice doesn't go in.

- On Windows, Zesty can check which certificates are distrusted without permission to change the certificate stores.
- Zesty now reports total unanswered writes even when older requests fall outside the 100-item waiting list.
- Faults by time: `phases` in a rules file, on top of its rules, from the app's first request.
- A slow answer can vary: `latency_ms: { min: 100, max: 300 }`, the same again with the same seed.
- `zesty-fault-proxy run FILE` runs a file's phases once and says whether its expectations held, for CI.
