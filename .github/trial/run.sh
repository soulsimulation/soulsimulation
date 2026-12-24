#!/bin/bash
# TRIAL, never merged: whether anybody can use what an undo brought back.
cd v2
cargo test -p worldd --test edit_served --locked -- i10182_trial_used_again --nocapture; a=$?
echo "TRIAL seat $a"; [ $a = 0 ]
