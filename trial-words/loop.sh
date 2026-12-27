#!/bin/bash
# loop.sh <name> <n>: the one test n times, three at once; then a table of what each run lost. Never fails itself.
o=$RUNNER_TEMP/out-$1; mkdir -p "$o"
one() { WORDS_DIAG=$1/$2.diag cargo test -p worldd --locked --test words_over_restart -- --exact "$T" --nocapture >"$1/$2.log" 2>&1; echo "exit $?" >>"$1/$2.log"; }
export -f one
seq "$2" | xargs -P 3 -I{} bash -c 'one "$0" {}' "$o"
echo "== $1: $(grep -l '^exit 0' "$o"/*.log | wc -l) green, $(grep -L '^exit 0' "$o"/*.log | wc -l) red of $2"
for f in $(ls "$o"/*.log | sort -V); do
  back=$(sed -n 's/^ *\([0-9]*\) ms  the world listens.*/\1/p' "$f")
  n=$(basename "$f" .log)
  echo "-- $n: $(tail -1 "$f"); the world listens at $back ms; $(grep -c '^  LOST' "$f") missing: $(sed -n 's/^  LOST "Ada, line \([0-9]*\)": sent \([0-9]*\) ms, answered \([0-9]*\) ms/\1 (\2 to \3)/p' "$f" | tr '\n' ' ')"
  [ -f "$o/$n.diag" ] && tail -1 "$o/$n.diag" | cut -c1-600
  grep -q '^exit 0' "$f" || grep -A2 'panicked at' "$f" | head -4
done
exit 0
