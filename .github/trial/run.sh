#!/bin/bash
# TRIAL, never merged: the train's own tests, the format and the lint.
cd v2
case "$PART" in
  style)
    cargo fmt --all -- --check | head -150; f=${PIPESTATUS[0]}
    cargo clippy -p sim -p worldd --all-targets -- -D warnings; c=$?
    cargo test -p sim --lib -- courses; a=$?
    cargo test -p worldd --lib -- lines --nocapture; b=$?
    echo "TRIAL fmt $f clippy $c sim $a worldd $b"; [ $((f + c + a + b)) = 0 ] ;;
  hauled) cargo test -p worldd --test edit_served -- --nocapture hauled i10182 ;;
esac
