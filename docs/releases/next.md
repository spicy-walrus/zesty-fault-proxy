# Next release

Collected while merging. Short and for people; what only we notice doesn't go in.

- A phone on a bad Wi-Fi gets through much better over WireGuard: packets that are lost are sent again far sooner (simulated: 2 MB at 5 % lost in 4 s, before 8).

- When ending a session is answered, its proxy port and declared ports are closed; they could still accept for a moment.

- Appearance has four more moods, Blueberry and Chilli, dark and light, and "Same as the Mac": a light mood and a dark one, as the Mac says. The Dock's icon wears it while the app runs.
- Faults by time: `phases` in a rules file, on top of its rules, from the app's first request.
- A slow answer can vary: `latency_ms: { min: 100, max: 300 }`, the same again with the same seed.
- `zesty-fault-proxy run FILE` runs a file's phases once and says whether its expectations held, for CI.
- Zesty checks the latest release only when **Check for updates** is pressed in Settings; it never downloads or installs an update.
- The desktop app is called Zesty, and its downloads use the names `Zesty-macos.zip`, `Zesty-windows.exe` and `Zesty-linux.deb`.
- A host that zesty doesn't read can be refused, hung, delayed, slowed or cut: `unread` in a rules file.
- For phones on WireGuard a lookup can be answered no such host, refused, server failed, not at all, or late: `dns` in a rules file.
- A phone added for WireGuard now gets a preshared key, in its QR code, so a recorded tunnel stays shut. Phones you have keep working; add one anew to give it a key.
- A database, or anything on a TCP port: `ports` in a rules file forwards a local port to it, and `tcp` faults refuse, hang, delay, slow or cut its connections, also open ones, and `expect` can count the connections (a retry storm shows). A port holds nothing back, and one on this computer can still lead to production (a tunnel, `kubectl port-forward`).
