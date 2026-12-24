#!/bin/bash
# TRIAL, never merged: somebody in each of four behind the first one; and the format and lints of the tests.
cd v2
case "$PART" in
  style) cargo fmt --all -- --check | head -120; f=${PIPESTATUS[0]}; cargo clippy -p worldd --tests -- -D warnings; a=$? ;;
  ride) f=0; cargo test -p worldd --test edit_served --locked -- i10182_somebody_in_each i10182_what_a_line_hauls i10182_whichever i10182_what_loses i10182_two_strangers --nocapture --test-threads=2; a=$? ;;
esac
echo "TRIAL $PART fmt $f result $a"; [ $((f + a)) = 0 ]
