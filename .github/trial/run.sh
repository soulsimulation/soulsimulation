#!/bin/bash
# TRIAL, never merged: an undo of a thing that was on its way, with and without the mend; the undo's own tests; style.
cd v2
f=0
case "$PART" in
  style) cargo fmt --all -- --check | head -160; f=${PIPESTATUS[0]}; cargo clippy -p worldd -p sim --all-targets -- -D warnings; a=$? ;;
  noundo) sed -i 's/fields: brought_back(&w.fields),/fields: { let _ = brought_back(\&w.fields); (*w.fields).clone() },/' crates/sim/src/edit/undo/mod.rs; git diff --stat; git diff --quiet && exit 9
    cargo test -p worldd --test edit_served --locked -- i10182_an_undo i4932_it_is_taken --nocapture; a=$?
    cargo test -p sim --lib --locked -- i10182_a_removed; b=$?; echo "TRIAL without: served $a, sim $b" ;;
  undo) cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10182_an_undo i4932_it_is_taken undo g4_ b10_ --nocapture --test-threads=2; a=$?
    cargo test -p sim --lib --locked -- undo; b=$?; a=$((a + b)) ;;
esac
echo "TRIAL $PART fmt $f result $a"; [ $((f + a)) = 0 ]
