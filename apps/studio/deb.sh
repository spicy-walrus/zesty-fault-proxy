#!/bin/bash
# deb.sh PROGRAM: the app and zesty-fault-proxy in one package for Debian and Ubuntu, for this kind of computer. PROGRAM is the
# finished zesty-fault-proxy, the very one that is released. Prints where the package is. After `npm ci`.
set -euo pipefail
program=$(realpath "${1:?deb.sh PROGRAM: the finished zesty-fault-proxy}")
cd "$(dirname "$0")"
# One version for both: zesty's.
v=$(sed -n 's/^version = "\(.*\)"$/\1/p' ../../Cargo.toml | head -1)
is=$("$program" --version)
[ "$is" = "zesty-fault-proxy $v" ] || { echo "$program says \"$is\", and this is $v" >&2; exit 1; }
install -m 755 "$program" src-tauri/deb/zesty-fault-proxy
node licences.mjs > src-tauri/deb/libraries.txt
npx tauri build --ci --no-bundle --config "{\"version\":\"$v\"}" -- --locked --features package-update-check >&2
release="${CARGO_TARGET_DIR:-src-tauri/target}/release"
# The package says which glibc it needs. Else an older system installs without a word what can't start there.
glibc=$(objdump -T "$program" "$release/zesty-studio" | grep -oE 'GLIBC_[0-9.]+' | sort -Vu | tail -1)
npx tauri bundle --ci --bundles deb --config "{\"version\":\"$v\",\"bundle\":{\"linux\":{\"deb\":{\"depends\":[\"libc6 (>= ${glibc#GLIBC_})\"]}}}}" >&2
cd "$release/bundle/deb"
deb="zesty-studio_${v}_$(dpkg --print-architecture).deb" # newer.rs asks for this name
mv "zesty Studio_${deb#*_}" "$deb"
realpath "$deb"
