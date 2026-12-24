#!/bin/bash
# TRIAL, never merged: the train's two new tests on the state before the mend: red is wanted.
cd v2
case "$PART" in
  style) cargo test -p worldd --lib -- lines --nocapture ;;
  hauled) cargo test -p worldd --test edit_served -- --nocapture two_on_one_ring ;;
esac
