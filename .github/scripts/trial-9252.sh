#!/usr/bin/env bash
# TRIAL, never merged (#9252).
set -uo pipefail
mkdir -p out
run() { # variant seed place
  L2V=$1 L2SEED=$2 L2PLACE=$3 cargo test --release --locked -q -p sim --test walk_host trial_walks -- --nocapture >"out/w-$1-$2-$3.txt" 2>&1
}
export -f run
for v in 0 1 3 5 7 9 11; do for s in 0 1 2 3; do for p in 0 1; do echo "$v $s $p"; done; done; done |
  xargs -P 4 -L 1 bash -c 'run "$@"' _
python3 ../.github/scripts/trial-9252.py out
for v in 0 1 3 7; do echo "== corner $v"; L2V=$v cargo test --release --locked -q -p sim --test walk_host i9252 -- --nocapture 2>&1 | grep -E "I9252|test result"; done
for v in 0 3; do
  echo "== suites $v"
  L2V=$v cargo test --release --locked --no-fail-fast -p skills --tests >"out/skills-$v.txt" 2>&1
  L2V=$v cargo test --release --locked --no-fail-fast -p sim --test walk_host --test turns --test unstick --test spots --test step_aside_way --test rest_room --test link_ends -- --skip trial_walks >"out/sim-$v.txt" 2>&1
  grep -hE "^test .*FAILED|^test result|panicked at" "out/skills-$v.txt" "out/sim-$v.txt"
done
exit 0
