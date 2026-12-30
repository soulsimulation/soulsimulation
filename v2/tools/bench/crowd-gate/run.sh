#!/usr/bin/env bash
# The crowd gate (#6523): one command, one verdict, absolute bars. Eden 2026 served in lockstep in one process
# (`v2/crates/worldd/tests/acts/crowd_gate.rs`), four scenes of ten world-minutes, three seeds each, the first seed of
# each run twice, and of `event-60` seeds 3 to 19 once more: its bars 1 and 4 are read over 20 seeds (limits.json). Four runs side
# by side: the three other scenes, and `event-60`'s seeds in parts. Prints a table per scene and `crowd-gate: PASS` or
# `crowd-gate: FAIL` for each run (exit 0 when all pass, 1 when one fails), and writes `.local/crowd-gate/crowd-gate.json`
# and the full log beside it, the parts' in `part-<n>/` there.
#
#   v2/tools/bench/crowd-gate/run.sh [--fast]     # --fast: one seed a scene
#
# Needs Eden's facts (`EDEN_FACTS`, else `.local/import-eden/eden-2026.facts.json`), which are not in git. A local
# command, and the nightly's `v2-crowd-gate` leg, which holds the report against limits.json (check.mjs); not part of a
# pull request's ci.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
seeds=3
case "${1:-}" in
  --fast) seeds=1 ;;
  "") ;;
  *) echo "usage: v2/tools/bench/crowd-gate/run.sh [--fast]" >&2; exit 2 ;;
esac
facts=${EDEN_FACTS:-$root/.local/import-eden/eden-2026.facts.json}
if [[ ! -f $facts ]]; then
  echo "crowd-gate: no Eden facts at $facts" >&2
  echo "crowd-gate: make them from the repository root: node v2/tools/import-eden/export/export.ts" >&2
  exit 2
fi
facts=$(cd "$(dirname "$facts")" && pwd)/$(basename "$facts")
out=$root/.local/crowd-gate
mkdir -p "$out"
rm -f "$out"/crowd-gate.json "$out"/part-*/crowd-gate.json # an older run's report is never read as this one's
cd "$root/v2"
cargo build -p worldd --release --test acts --quiet
gate() { # <folder> <first seed> <seeds> [<variable>=<value> ...]
  local dir=$out/$1 from=$2 n=$3
  shift 3
  mkdir -p "$dir"
  env EDEN_FACTS="$facts" CROWD_GATE_SEED_FROM="$from" CROWD_GATE_SEEDS="$n" CROWD_GATE_OUT="$dir" "$@" \
    cargo test -p worldd --release --test acts --quiet crowd_gate::crowd_gate -- --ignored --nocapture --exact \
    >"$dir/crowd-gate.log" 2>&1 || true
}
if [[ $seeds == 1 ]]; then
  gate . 0 1
  logs=("$out/crowd-gate.log")
else
  event=CROWD_GATE_SCENES=event-60
  gate . 0 3 CROWD_GATE_SCENES=mingle-24,indoors-12,gather-50 &
  { gate part-1 0 3 $event; gate part-2 3 3 $event CROWD_GATE_ONCE=1; } &
  gate part-3 6 7 $event CROWD_GATE_ONCE=1 &
  gate part-4 13 7 $event CROWD_GATE_ONCE=1 &
  wait
  logs=("$out/crowd-gate.log" "$out"/part-{1,2,3,4}/crowd-gate.log)
fi
grep -hE '^(crowd-gate|  )' "${logs[@]}" || true
if [[ $(cat "${logs[@]}" | grep -cE '^crowd-gate: (PASS|FAIL)') == "${#logs[@]}" ]]; then
  if grep -q '^crowd-gate: FAIL' "${logs[@]}"; then exit 1; fi
  exit 0
fi
echo "crowd-gate: a run did not finish; see the logs in $out" >&2
exit 2
