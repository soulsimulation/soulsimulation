#!/bin/bash
# TRIAL, never merged. PART: dir (directory and shared id), more later.
set -o pipefail
T() { echo "== $1 $(date -u +%T)"; }
bad=0
red() { echo "RED $1"; bad=1; }
cd v2
T fmt
cargo fmt --all || red fmt
git diff > "$RUNNER_TEMP/fmt.patch"
if [ -s "$RUNNER_TEMP/fmt.patch" ]; then echo "FMT-PATCH-BEGIN"; base64 -w 200 "$RUNNER_TEMP/fmt.patch"; echo "FMT-PATCH-END"; fi
case $PART in
  dir)
    T check
    cargo clippy -p replica -p directoryd --all-targets -- -D warnings 2>&1 | grep -v "Compiling\|Checking\|Download" | tail -150 || red clippy
    T tests
    cargo test -p replica --lib operator 2>&1 | tail -30 || red replica
    cargo test -p directoryd 2>&1 | grep -v "\.\.\. ok$" | tail -120 || red directoryd
    ;;
esac
T done; exit $bad
