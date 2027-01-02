# Next release

Collected while merging. Short and for people; what only we notice doesn't go in.

- A host that zesty doesn't read can be refused, hung, delayed, slowed or cut: `unread` in a rules file.
- For phones on WireGuard a lookup can be answered no such host, refused, server failed, not at all, or late: `dns` in a rules file.
- A phone added for WireGuard now gets a preshared key, in its QR code, so a recorded tunnel stays shut. Phones you have keep working; add one anew to give it a key.
- A database, or anything on a TCP port: `ports` in a rules file forwards a local port to it, and `tcp` faults refuse, hang, delay, slow or cut its connections, also open ones, and `expect` can count the connections (a retry storm shows). A port holds nothing back, and one on this computer can still lead to production (a tunnel, `kubectl port-forward`).
