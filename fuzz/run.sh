#!/bin/sh
# Every fuzz target, one after the other: ./run.sh [SECONDS for each, 10 if left out]. Needs a nightly Rust (TOOLCHAIN) and cargo-fuzz.
set -eu
cd "$(dirname "$0")"
seconds=${1:-10}
for target in front_door dns tunnel rules write_block body; do
  mkdir -p "corpus/$target"
  # The first folder is where what is learnt goes; the others are only read.
  more="seeds/$target"
  [ "$target" = rules ] && more=../tests/rules-corpus/valid
  cargo "+${TOOLCHAIN:-nightly}" fuzz run --fuzz-dir . "$target" "corpus/$target" "$more" -- -max_total_time="$seconds" -timeout=10 -rss_limit_mb=2048 -max_len=4096 -dict=dict.txt
done
