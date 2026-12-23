#!/usr/bin/env bash
# Trial only: what letting a load down costs the clock on the ground of the facts file $1; its output goes to $2.
set -eo pipefail
facts=$1 out=$2; dir=$(mktemp -d "$RUNNER_TEMP/cost-XXXX"); bin=v2/target/release/worldd
"$bin" seed --facts "$facts" --dir "$dir/w" --entries content/kinds --souls 3 --at -22.6,-9.0 2>&1 | tail -2 | cut -c1-300
TRIAL_HOIST=$dir/hoist "$bin" serve --dir "$dir/w" >"$out" 2>&1 & pid=$!
for _ in $(seq 120); do [ -s "$dir/w/health.json" ] && break; sleep 1; done
[ -s "$dir/w/health.json" ] || { echo "it never served"; tail -5 "$out"; kill "$pid"; exit 1; }
sleep 10
for at in "0 0" "-20000 -20000" "40000 0" "0 60000" "-60000 30000" "20000 -50000" "80000 80000" "-100000 -60000"; do
  echo "$at 900" >"$dir/hoist.tmp"; mv "$dir/hoist.tmp" "$dir/hoist"; sleep 7
done
python3 -c "import json,sys; h=json.load(open(sys.argv[1])); print('ticks', h.get('ticks'), 'in the air', h.get('loads_in_air'))" "$dir/w/health.json"
kill "$pid"; wait "$pid" || true
grep -a "TRIAL\|hung in the air\|let down\|carry\." "$out" | cut -c1-230
for w in asked without frozen pick last drop search; do
  grep -a "TRIAL $w" "$out" | awk '{print $3}' | sort -n | awk -v w="$w" '{a[NR]=$1} END {print "SUM", w, NR, "times, median", a[int((NR+1)/2)], "us, max", a[NR], "us"}' || true
done
grep -aq "TRIAL last .* taken true" "$out"
