#!/bin/bash
# TRIAL, never merged: a rider is met where the thing is, with and without each sort of thing in `on_the_way`.
cd v2
F=crates/sim/src/slots/mod.rs
case "$PART" in
  nolines) sed -i 's/self.driven.iter().copied().chain(calling)/self.driven.iter().copied().chain(calling.filter(|_| false))/' $F; git diff --stat; git diff --quiet && exit 9 ;;
  nodriven) sed -i 's/self.driven.iter().copied().chain(calling)/self.driven.iter().copied().filter(|_| false).chain(calling)/' $F; git diff --stat; git diff --quiet && exit 9 ;;
  with) cargo fmt --all -- --check | head -60; f=${PIPESTATUS[0]}; cargo clippy -p sim --all-targets -- -D warnings; c=$? ;;
esac
cargo test -p sim --lib -- slots; a=$?
echo "TRIAL $PART fmt ${f:-0} clippy ${c:-0} sim $a"; [ $((${f:-0} + ${c:-0} + a)) = 0 ]
