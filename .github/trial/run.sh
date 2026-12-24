#!/bin/bash
# TRIAL, never merged: the bus's own tests, the format and the lint, on today's main.
cd v2
case "$PART" in
  style)
    cargo fmt --all -- --check | head -150; f=${PIPESTATUS[0]}
    cargo clippy --workspace --all-targets -- -D warnings; c=$?
    cargo test -p sim --lib -- courses slots; a=$?
    cargo test -p worldd --lib -- lines owed; b=$?
    echo "TRIAL fmt $f clippy $c sim $a worldd $b"; [ $((f + c + a + b)) = 0 ] ;;
  served) cargo test -p worldd --test edit_served -- --nocapture i4932 i10182 driven lines; a=$?
    cargo test -p worldd --test acts -- i9150; b=$?
    echo "TRIAL served $a acts $b"; [ $((a + b)) = 0 ] ;;
esac
