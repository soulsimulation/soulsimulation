#!/bin/bash
# TRIAL, never merged: what shuts a creator's older edits.
cd v2
f=0; a=0
case "$PART" in
  style) cargo fmt --all -- --check | head -400; f=${PIPESTATUS[0]}; cargo clippy -p worldd -p sim --all-targets --locked -- -D warnings; a=$? ;;
  served) cargo test -p worldd --test edit_served --locked --no-fail-fast -- n26_ --nocapture --test-threads=2; a=$? ;;
esac
echo "TRIAL $PART fmt $f result $a"; [ $((f + a)) = 0 ]
