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
  gate)
    T check
    cargo clippy -p replica -p gatewayd --all-targets -- -D warnings 2>&1 | grep -v "Compiling\|Checking\|Download" | tail -200 || red clippy
    T tests
    cargo build -p assets --bin assets-check 2>&1 | tail -3
    cargo test -p gatewayd --test operator -- --nocapture 2>&1 | tail -60 || red operator
    cargo test -p gatewayd --lib 2>&1 | grep -v "\.\.\. ok$" | tail -80 || red lib
    for t in creator uploads gateway edits mailbox_put views; do
      cargo test -p gatewayd --test $t 2>&1 | grep -v "\.\.\. ok$" | tail -60 || red $t
    done
    ;;
  world)
    T check
    cargo clippy -p worldd --all-targets -- -D warnings 2>&1 | grep -v "Compiling\|Checking\|Download" | tail -200 || red clippy
    T tests
    cargo test -p replica --lib edit 2>&1 | grep -v "\.\.\. ok$" | tail -30 || red replica
    cargo test -p worldd --lib buildsafe 2>&1 | grep -v "\.\.\. ok$" | tail -30 || red buildsafe
    cargo test -p worldd --test edit_served operator -- --nocapture 2>&1 | tail -80 || red operator
    for f in kept hidden_edit r17 g1e undo; do
      cargo test -p worldd --test edit_served $f 2>&1 | grep -v "\.\.\. ok$" | tail -60 || red $f
    done
    ;;
  site)
    cd ..
    npm ci --ignore-scripts 2>&1 | tail -3
    node --test v2/tools/origin/*.test.mjs 2>&1 | tail -40 || red origin
    ;;
esac
T done; exit $bad
