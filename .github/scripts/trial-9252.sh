#!/usr/bin/env bash
# TRIAL, never merged (#9252): one bay with the order of choice (#7767), main's walk (L2V=0) beside the change.
set -uo pipefail
mkdir -p out
for v in 0 1 0 1; do
  n=$((${n:-0} + 1))
  L2V=$v SERVED_ECHO=1 cargo test --locked -p worldd --test edit_served -- --ignored --nocapture --test-threads=1 variant_1_the_joins >"out/bay-$v-$n.txt" 2>&1
  echo "== form $v run $n"; grep -a "^test \|test result\|panicked" "out/bay-$v-$n.txt"
  grep -a " filled$\|\bbuilt\b" "out/bay-$v-$n.txt" | cut -c1-160 | tail -14
done
exit 0
