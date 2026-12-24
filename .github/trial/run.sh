#!/bin/bash
# TRIAL, never merged: what shuts a creator's older edits.
cd v2
f=0; a=0
case "$PART" in
  style) cargo fmt --all -- --check | head -3000; f=${PIPESTATUS[0]}; cargo clippy -p replica -p worldd -p sim --all-targets --locked -- -D warnings; a=$? ;;
  unit) cargo test -p sim --lib --locked --no-fail-fast -- edit:: ; a=$?
    cargo test -p replica --lib --locked --no-fail-fast -- intents hash; a=$((a + $?))
    cargo test -p worldd --lib --locked --no-fail-fast -- undo i9771 a4_; a=$((a + $?)) ;;
  served) cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10401_ i9876_ --nocapture --test-threads=3; a=$? ;;
esac
echo "TRIAL $PART fmt $f result $a"; [ $((f + a)) = 0 ]
