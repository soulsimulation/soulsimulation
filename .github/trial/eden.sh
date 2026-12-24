#!/usr/bin/env bash
# TRIAL, never merged (#4932): the edits measured on Eden, before the change, with it, and with what follows it.
set -uo pipefail
cd "$(dirname "$0")/../.."
bad=0
export EDEN_FACTS="$PWD/.local/import-eden/eden-2026.facts.json" LAND_ROUNDS=1
for one in before:4df2216540 with:5cabe64c95 after:e4f2437bc0; do
  name=${one%%:*}; sha=${one##*:}
  git checkout -q "$sha" -- v2 || exit 1
  export REFILE_LOG="$RUNNER_TEMP/refile-$name.txt"; : > "$REFILE_LOG"
  python3 .github/trial/probe.py || exit 1
  for t in i5216_the_27_nov_edit_on_eden_by_stage i8366_land_edits_on_eden_send_to_answer; do
    (cd v2 && TMPDIR=/dev/shm cargo test --release -p worldd --test edit_served --locked -- --ignored --exact "slow_edit::$t" --nocapture) > "$RUNNER_TEMP/out.txt" 2>&1
    c=$?; [ $c = 0 ] || { bad=1; tail -60 "$RUNNER_TEMP/out.txt"; }
    sed -E "s/^/EDEN $name /" "$RUNNER_TEMP/out.txt" | grep -E "#5216|LAND|p50|p95|tick lag|test result|panicked|running" | cut -c1-900
    echo "TRIAL $name $t exit $c"
  done
  echo "REFILE $name: $(wc -l < "$REFILE_LOG") times"; sort -t= -k2 -n "$REFILE_LOG" | tail -5; awk -F= '{s+=$2; n++} END {if (n) print "mean us", s/n}' "$REFILE_LOG"
done
exit $bad
