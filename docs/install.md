# Installing

| | Works on |
|---|---|
| Homebrew, or a download | Apple silicon Macs with macOS 11 or later. x86_64 Linux with glibc 2.39 or later, such as Ubuntu 24.04 or Debian 13 |
| [Docker](containers.md) | x86_64 and arm64 Linux, an older one too |
| [A download for Windows](windows.md) | Windows 11 on an Intel or AMD processor, from the first release that has the zip. Not signed: Windows may warn |
| [WSL 2](windows.md#or-through-wsl-2) | The same, with Ubuntu 24.04 or later in WSL |
| From source | The same systems, with Rust and CMake. Linux needs libclang too, Windows Microsoft's C++ build tools |

Use the whole name with Homebrew, `spicy-walrus/tap/zesty-fault-proxy`. If you have a copy of your own, remove it: whichever comes first in your `PATH` is
the one that runs.

## Updating

End your sessions and stop the daemon first: a restart ends them. Then `brew update && brew upgrade`, or download the new version as below.

**Stop your apps before that, or start with your hosts:** `zesty-fault-proxy start --target api.example.com`. After a restart zesty-fault-proxy has forgotten them, and the writes of an app that keeps trying
are real from the moment it runs. `start` takes the options that you gave to `serve`.

## zesty Studio (0.8)

Planned zesty Studio packages will be linked from the [GitHub release page](https://github.com/spicy-walrus/zesty-fault-proxy/releases) after a beta build succeeds: a `.zip` for macOS 14 or later on Apple silicon, an unsigned NSIS `.exe` for Windows x86_64, and an Ubuntu 24.04 x86_64 `.deb`. Each package includes the matching `zesty-fault-proxy` program and its third-party licence notices. The app prefers `FAULT_PROXY_BIN` or an installed program; it uses its packaged copy if neither is available.

The downloaded Mac app is unsigned and macOS may block its first start. The expected route is System Settings → Privacy & Security → **Open Anyway**, then **Open** in the confirmation. This needs a trial with the actual app, especially on Apple silicon. Windows shows the SmartScreen warning for the unsigned installer; use **More info** → **Run anyway** only if you chose to run that release. The Ubuntu `.deb` has no app-signing prompt; installing it asks for administrator approval.

The app never updates itself. In Settings, press **Check for updates** to ask GitHub for the newest release number. If one is available, open its release page; Ubuntu also offers a copyable `sudo apt install` command. The app does not fetch or install anything. Stop your apps and zesty before installing an update, then start zesty with its hosts again.

## By hand

```sh
v=v0.7.3; n=zesty-fault-proxy-$v-aarch64-apple-darwin    # on Linux: n=zesty-fault-proxy-$v-x86_64-unknown-linux-gnu
u=https://github.com/spicy-walrus/zesty-fault-proxy/releases/download/$v/$n.tar.gz
curl -fsSLO $u -O $u.sha256
shasum -a 256 -c $n.tar.gz.sha256 && tar -xzf $n.tar.gz    # on Linux: sha256sum -c $n.tar.gz.sha256 && tar -xzf $n.tar.gz
```

Then put `$n/zesty-fault-proxy` in a folder on your `PATH`. macOS stops a copy downloaded with a browser, because the program isn't signed. This way it runs.

**Is it the file that was released?** The sum beside it only finds a broken download. From 0.5.2 on a release can't be changed any more, and GitHub signs what is in it. Its `gh` checks that. With an older version it
only gives an error, which says nothing about the file:

```sh
gh release verify-asset $v $n.tar.gz --repo spicy-walrus/zesty-fault-proxy
```

**Was it built from this repository?** From 0.7.2 on GitHub signs where each archive and the Docker image were built, and `gh` checks that (for the image: `oci://ghcr.io/spicy-walrus/zesty-fault-proxy:0.7.2` in place of the file):

```sh
gh attestation verify $n.tar.gz --repo spicy-walrus/zesty-fault-proxy
```

**Is a fault known in one of its libraries?** From 0.6 on the program carries the list of them. This asks what is known today, also years later:

```sh
cargo install cargo-audit
cargo audit bin "$(command -v zesty-fault-proxy)"
```

For the Docker image, take the program out first, and name the version you use:

```sh
docker create --name zesty-audit ghcr.io/spicy-walrus/zesty-fault-proxy:0.7.3
docker cp zesty-audit:/usr/local/bin/zesty-fault-proxy ./zesty-from-image
docker rm -v zesty-audit
cargo audit bin ./zesty-from-image
```

Two findings are known and don't touch what is released; because of the first, the command ends with an error all the same (exit code 1). `RUSTSEC-2026-0620` in `curve25519-dalek` is only in a build for AVX-512, which needs a nightly compiler. `RUSTSEC-2026-0543` says that nobody looks after `chrono` any more; no fault in it
is known. [deny.toml](../deny.toml) has each one that we let stand, with its reason.

[All releases](https://github.com/spicy-walrus/zesty-fault-proxy/releases)

## Uninstalling

**First remove the certificate wherever you trusted it,** on each phone, simulator and browser: whoever has the key can read what such a device sends.

```sh
zesty-fault-proxy restore           # with your devices still connected: puts back their proxy, and the Simulator's
zesty-fault-proxy stop
brew uninstall zesty-fault-proxy    # or fault-proxy, its old name, if you installed that; or delete the program, if you installed it by hand
```

Without `restore` an emulator or phone that you attached goes on asking a proxy that isn't there any more, and has no network.

**Two folders stay, on purpose.** `~/.config/fault-proxy` has the CA with its private key, the control secret and the phones' keys. Saved runs are in
`~/Library/Application Support/zesty/runs`, on Linux in `~/.local/share/zesty/runs`. Delete both if you won't come back.
If you named another folder in `FAULT_PROXY_HOME`, all of it is there, the runs from 0.6 on under `runs`.

## From source

In a checkout:

```sh
cargo install --locked --path .
```

## From 0.3.0

[Five steps](releases/0.4.0.md), with `v=v0.7.3` in the second, and what changed. Then [what 0.5.0 refuses](releases/0.5.0.md#before-you-update-rule-files-that-are-now-refused).
