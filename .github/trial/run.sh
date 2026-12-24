#!/bin/bash
# TRIAL, never merged: what a line hauls after a restart, somebody between two of them; and without the order.
cd v2
f=0
case "$PART" in
  style) cargo fmt --all -- --check | head -160; f=${PIPESTATUS[0]}; cargo clippy -p worldd -p sim --all-targets -- -D warnings; a=$? ;;
  without) sed -i '/said.sort_by_key(|(_, c)| c.behind.is_some());/d' crates/worldd/src/lines.rs; git diff --stat; git diff --quiet && exit 9
    cargo test -p worldd --test edit_served --locked -- i10182_those_behind --nocapture; a=$? ;;
  ride) cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10182_those_behind i10182_somebody_between i10182_one_whose_entry i10182_what_loses i10182_two_on_one --nocapture --test-threads=2; a=$?
    cargo test -p sim --lib --locked -- i10182_a_rider_is_met; b=$?; a=$((a + b)) ;;
esac
echo "TRIAL $PART fmt $f result $a"; [ $((f + a)) = 0 ]
