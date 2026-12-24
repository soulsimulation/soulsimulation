#!/bin/bash
# TRIAL, never merged: what a whole train costs, in a release build.
cd v2
cargo test --release -p worldd --test edit_served --locked -- --ignored i10182_measures_a_whole_train --nocapture; a=$?
echo "TRIAL measure $a"; [ $a = 0 ]
