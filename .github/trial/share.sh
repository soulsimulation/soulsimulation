#!/bin/bash
# TRIAL, never merged: #11677. How long a tick takes as it gets dark, now and before, for 770, 5,000 and 20,000 lamps.
set -uo pipefail
cd v2
a=0; T=crates/worldd/tests/acts/reacts.rs
sed -i 's/^const LAMPS: \[usize; 1\] = \[770\];/const LAMPS: [usize; 3] = [770, 5_000, 20_000];/' $T; grep '^const LAMPS' $T
cargo test --release -p worldd --test acts i11677 -- --nocapture 2>&1 | tee /tmp/new.txt | grep -a "#11677\|panicked\|^error\|test result\|left:\|right:"; [ ${PIPESTATUS[0]} = 0 ] || a=1
grep -aq "#11677 20000 lamps: lit over" /tmp/new.txt || { a=1; echo "RED: nothing measured"; }
echo "BEFORE THE CHANGE (red is right here: they light all at once)"
git checkout -q $1 -- crates/worldd/src
cargo test --release -p worldd --test acts i11677 -- --nocapture 2>&1 | tee /tmp/old.txt | grep -a "#11677\|panicked\|^error\|test result" | sed 's/^/BEFORE /'
echo "TRIAL share result $a"; [ $a = 0 ]
