#!/bin/bash
# TRIAL, never merged: whoever lies near a driven thing's way.
cd v2
case "$PART" in
  style)
    cargo fmt --all -- --check | head -150; f=${PIPESTATUS[0]}
    cargo clippy -p sim -p worldd --all-targets -- -D warnings; c=$?
    echo "TRIAL fmt $f clippy $c"; [ $((f + c)) = 0 ] ;;
  served) cargo test -p worldd --test edit_served -- --nocapture i4932 i10182 ;;
esac
