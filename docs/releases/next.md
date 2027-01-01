# Next release

Collected while merging. Short and for people; what only we notice doesn't go in.

- On Windows, Zesty can check which certificates are distrusted without permission to change the certificate stores.
- Zesty now reports total unanswered writes even when older requests fall outside the 100-item waiting list.
- The name Android gives the CA is worked out without `openssl`, which Windows lacks, so `device attach --ca` no longer needs it there.
- zesty runs natively on Windows, and releases have a zip for it. It isn't signed, so Windows may warn before it runs.
