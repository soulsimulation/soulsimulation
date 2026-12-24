#!/bin/bash
# TRIAL, never merged: what a creator's undo says of a bus that has gone on since.
cd v2
cargo test -p worldd --test edit_served --locked -- i10182_trial_an_undo --nocapture; a=$?
echo "TRIAL later $a"; [ $a = 0 ]
