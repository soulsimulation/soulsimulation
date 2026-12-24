#!/bin/bash
# TRIAL, never merged.
cd v2
cargo test --release -p worldd --locked --test edit_served -- --ignored i10182_measures_fifty --nocapture; a=$?
echo "TRIAL measure $a"; [ $a = 0 ]
