#!/bin/bash
# TRIAL, never merged: what a bus with fifty near costs, in a release build.
cd v2
cargo test --release -p worldd --test edit_served --locked -- --ignored i10182_measures_a_bus_with_fifty_near --nocapture; a=$?
echo "TRIAL measure $a"; [ $a = 0 ]
