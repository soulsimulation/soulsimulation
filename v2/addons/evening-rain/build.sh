#!/usr/bin/env bash
# Builds the rule to evening_rain.wasm, beside this script, with a 16 KiB stack so its memory fits a rule's limit.
# `worldd addon --dir <world folder> --weather evening_rain.wasm` then gives it to a world you run yourself.
set -euo pipefail
cd "$(dirname "$0")"
RUSTFLAGS="-C link-arg=-zstack-size=16384" cargo build --release --target wasm32-unknown-unknown \
  --target-dir ../../target/evening-rain --quiet
cp ../../target/evening-rain/wasm32-unknown-unknown/release/evening_rain.wasm evening_rain.wasm
wc -c evening_rain.wasm
