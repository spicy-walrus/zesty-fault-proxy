# On Windows

`zesty-fault-proxy` runs natively on Windows, and [through WSL 2](#or-through-wsl-2). Tried on Windows 11 on an Intel or AMD processor; [what wasn't tried](#what-wasnt-tried-natively) is below.

## Install

Releases from the first one with Windows support have a `…-x86_64-pc-windows-msvc.zip` among [their files](https://github.com/spicy-walrus/zesty-fault-proxy/releases). In PowerShell, with that release's version in the first line:

```powershell
$v = "vX.Y.Z"
$n = "zesty-fault-proxy-$v-x86_64-pc-windows-msvc"
$u = "https://github.com/spicy-walrus/zesty-fault-proxy/releases/download/$v/$n.zip"
curl.exe -fsSLO $u -O "$u.sha256"
if ((Get-FileHash "$n.zip" -Algorithm SHA256).Hash -ne (-split (Get-Content "$n.zip.sha256"))[0]) { throw "the download is broken" }
Expand-Archive "$n.zip" .
$to = "$env:LOCALAPPDATA\Programs\zesty-fault-proxy"
New-Item -ItemType Directory -Force $to | Out-Null
Copy-Item "$n\zesty-fault-proxy.exe" $to
$env:Path += ";$to"    # this window only; to keep it, add the folder to your Path in Windows' settings
```

**The program isn't signed.** Windows may warn before it runs a copy that a browser downloaded ("Windows protected your PC"). Whether fetching it with `curl.exe`, as above, avoids that warning isn't tried, nor whether Smart App Control blocks it.

**To update,** end your sessions, run `zesty-fault-proxy stop`, then copy the new program over: Windows can't replace one that runs. A restart forgets your hosts and sessions, so stop your apps first, or start with your hosts: `zesty-fault-proxy start --target api.example.com`.

With Rust, CMake and Microsoft's C++ build tools it also builds from a checkout: `cargo install --locked --path .`.

## A first try

No API is called. In an empty folder:

```powershell
@"
version: 1
targets: [api.example.test]       # the hosts to read
rules:
  - id: fails-once
    match: { method: GET, path: /status }
    respond:
      sequence:
        - { status: 503 }         # the first request
        - { status: 200 }         # every one after it
"@ | Set-Content app.yaml -Encoding ascii

zesty-fault-proxy start
zesty-fault-proxy session new demo --port 8901 --rules app.yaml
zesty-fault-proxy ca export --pem demo-ca.pem
foreach ($m in 'GET','GET','POST') { curl.exe --proxy http://127.0.0.1:8901 --cacert demo-ca.pem --ssl-revoke-best-effort -sS -o NUL -w "$m %{http_code}\n" -X $m https://api.example.test/status }
zesty-fault-proxy --session demo flows
zesty-fault-proxy session end demo
zesty-fault-proxy stop
```

curl prints 503, then 200, and 403 for the write that was blocked.

**`--ssl-revoke-best-effort` has to be there.** Windows' own curl asks whether a certificate was revoked, and nobody can answer that for this one. Don't use `--insecure` instead: it takes any certificate from anybody.

## An agent

```json
{ "mcpServers": { "zesty-fault-proxy": { "command": "C:\\Users\\YOU\\AppData\\Local\\Programs\\zesty-fault-proxy\\zesty-fault-proxy.exe", "args": ["mcp"] } } }
```

## What is different

- Settings, the CA with its private key, the control secret and the phones' keys are in `%USERPROFILE%\.config\fault-proxy`.
- Saved runs aren't there yet, and there is no iOS Simulator.
- `doctor` doesn't look at Windows' proxy or firewall.
- Commands that zesty prints for you to copy (`flow --curl`, undo hints) are quoted for a Unix shell. In PowerShell or cmd, check the quotes.

To a real server it trusts Windows' roots and Mozilla's, as Windows fetches a root only once a program of its own needs it. It opens the user's and the machine's certificate stores read-only; if it can't read which roots Windows distrusts, it warns at startup and uses only the Windows roots. Not trusted: a certificate in "Untrusted Certificates" that is a root, and a root that Windows keeps with all purposes off or without the one for servers. A certificate in between, or of a single site, that stands in "Untrusted Certificates" is still accepted. Microsoft's own automatic list of the distrusted isn't read; Mozilla's list leaves out what Mozilla distrusts.

## Uninstalling

**First remove the certificate wherever you trusted it.** Then, with your devices still connected, `zesty-fault-proxy restore` and `zesty-fault-proxy stop`, and delete `%LOCALAPPDATA%\Programs\zesty-fault-proxy`. `%USERPROFILE%\.config\fault-proxy` stays, on purpose: delete it if you won't come back.

## What wasn't tried, natively

- **Phones and emulators:** no `device attach`, no phone over WireGuard, and nothing about what Windows' firewall asks or what a "Public" network does.
- Whether it goes on after its window is closed, and after the PC has slept.
- A browser, Node or Python trusting the CA.

## Or through WSL 2

The Linux program also runs in WSL 2, on a PC with an Intel or AMD processor. curl on Windows goes through it, without a proxy setting in Windows, and an agent there can use it as an MCP server. Tried with 0.7.0 on Windows 11 with Ubuntu 24.04; [what wasn't tried](#what-wasnt-tried-in-wsl) is below.

### 1. In Ubuntu: install and start

It needs Ubuntu 24.04 or newer: `wsl --install -d Ubuntu-24.04` in PowerShell, if you have none; where WSL itself is missing, Windows wants an administrator for that. Then, in Ubuntu:

```sh
v=v0.7.1; n=zesty-fault-proxy-$v-x86_64-unknown-linux-gnu
u=https://github.com/spicy-walrus/zesty-fault-proxy/releases/download/$v/$n.tar.gz
cd "$(mktemp -d)" && curl -fsSLO $u -O $u.sha256 && sha256sum -c $n.tar.gz.sha256 && tar -xzf $n.tar.gz
sudo install $n/zesty-fault-proxy /usr/local/bin/
```

A first try, for which no API is called:

```sh
cat > app.yaml <<'YAML'
version: 1
targets: [api.example.test]       # the hosts to read
rules:
  - id: fails-once
    match: { method: GET, path: /status }
    respond:
      sequence:
        - { status: 503 }         # the first request
        - { status: 200 }         # every one after it
YAML

zesty-fault-proxy start
zesty-fault-proxy session new demo --port 8901 --rules app.yaml
zesty-fault-proxy ca export --pem demo-ca.pem
win="$(cmd.exe /c 'echo %USERPROFILE%' 2>/dev/null | tr -d '\r')"; win="${win:+$(wslpath "$win")}"
cp demo-ca.pem "${win:-no-answer-from-Windows}/"    # into your user folder in Windows
```

Copy only what `ca export` wrote. `ca.pem` in zesty-fault-proxy's own folder holds the private key: it stays in Ubuntu.

### 2. In PowerShell: send something through it

```powershell
cd $env:USERPROFILE
foreach ($m in 'GET','GET','POST') { curl.exe --proxy http://127.0.0.1:8901 --cacert demo-ca.pem --ssl-revoke-best-effort -sS -o NUL -w "$m %{http_code}\n" -X $m https://api.example.test/status }
```

It prints 503, then 200, and 403 for the write that was blocked. A second time it prints 200, 200, 403, as only the first request fails.

- **"Could not connect to server" right after the start:** wait a second. Windows has to open its way into WSL first. On the PC where it was tried that took up to 0.7 seconds; a slower one may need longer. In a script, try again until it connects.
- **`--ssl-revoke-best-effort` has to be there.** Windows' own curl asks whether a certificate was revoked, and nobody can answer that for this one. Don't use `--insecure` instead: it takes any certificate from anybody.

### 3. An agent on Windows

Put this into your agent's settings, where its MCP servers stand. `wsl -l` shows what your Ubuntu is called:

```json
{ "mcpServers": { "zesty-fault-proxy": { "command": "wsl.exe", "args": ["-d", "Ubuntu-24.04", "-e", "/usr/local/bin/zesty-fault-proxy", "mcp"] } } }
```

`wsl.exe` runs as your Ubuntu's default user. That has to be the one who started zesty-fault-proxy: another one hears only `401: send Authorization`. If it was somebody else, put `"-u", "NAME"` before `"-e"`.

The control secret isn't copied to Windows.

### Does it still run?

It goes on in the background when you close the Ubuntu window. `wsl --shutdown`, a restart of Windows, or WSL itself can end it, and nothing on your screen says so. So look before you trust a test:

```powershell
curl.exe -s -o NUL -w "%{http_code}\n" http://127.0.0.1:8790/v1/health    # 401: it runs. 000: it doesn't
```

**While it is gone, a program that has it as its proxy gets no answer,** and nothing of it reaches the API. **After a new start it has forgotten your hosts and sessions,** and what gets through then is real until you name them again. So stop your apps first, or start it with your hosts: `zesty-fault-proxy start --target api.example.com`.

### What wasn't tried in WSL

- A whole agent. The server gave its first answer through `wsl.exe`, no more.
- More than five minutes in the background, a computer that sleeps and wakes, WSL before 3.0, and a Linux without systemd.
- A browser, Node or Python on Windows. The addresses are the same as in [Send your program through it](../README.md#send-your-program-through-it).
- **Phones.** One over Wi-Fi needs WSL's mirrored network and a rule in Windows' firewall; a phone on USB, and so `adb`, belongs to Windows, not to Ubuntu.
- [The Docker image](containers.md) with Docker or Podman on Windows.

### When you're done

In Ubuntu: `zesty-fault-proxy session end demo`, then `zesty-fault-proxy stop`. To remove it, `sudo rm /usr/local/bin/zesty-fault-proxy`, `demo-ca.pem` in your user folder in Windows, and the temporary folder of step 1, where `app.yaml` and the other `demo-ca.pem` lie. Its CA and settings stay in `~/.config/fault-proxy` in Ubuntu: [uninstalling](install.md#uninstalling).
