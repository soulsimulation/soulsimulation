#!/bin/bash
# loop.sh <name> <n>: test $T n times, three at once, then the table. Never fails itself.
o=$RUNNER_TEMP/out-$1; mkdir -p "$o"
one() { WORDS_DIAG=$1/$2.diag cargo test -p worldd --locked --test words_over_restart -- --exact "$T" --nocapture >"$1/$2.log" 2>&1; echo "exit $?" >>"$1/$2.log"; }
export -f one
seq "$2" | xargs -P 3 -I{} bash -c 'one "$0" {}' "$o"
python3 "$RUNNER_TEMP/p/table.py" "$o"
exit 0
