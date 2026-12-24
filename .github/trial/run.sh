#!/bin/bash
# TRIAL, never merged.
cd v2
cargo test -p sim --lib --locked -- trial_a_long_round --nocapture; a=$?
echo "TRIAL round $a"; [ $a = 0 ]
