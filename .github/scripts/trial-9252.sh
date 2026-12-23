#!/usr/bin/env bash
# TRIAL, never merged (#9252).
set -uo pipefail
mkdir -p out
run() { # variant seed place
  L2V=$1 L2SEED=$2 L2PLACE=$3 cargo test --release --locked -q -p sim --test walk_host trial_walks -- --nocapture >"out/w-$1-$2-$3.txt" 2>&1
}
export -f run
cargo test --release --locked -q -p sim --test walk_host trial_walks --no-run
one() { L2T=1 L2V=$1 L2SEED=$2 L2PLACE=$3 L2ONE=$4 cargo test --release --locked -q -p sim --test walk_host trial_walks -- --nocapture >"out/t-$1-$2-$3-${4/:/-}.txt" 2>&1; }
for v in 0 1 9; do
  one $v 0 0 corner:127; one $v 2 0 corner:77; one $v 2 0 corner:123; one $v 3 0 corner:226; one $v 1 0 corner:102
  for n in corner:62 corner:110 corner:128 corner:134 goal:185 strip:69 strip:102 strip:196; do one $v 0 1 $n; done
done
grep -h "^W" out/t-*.txt
exit 0
