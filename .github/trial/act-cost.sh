#!/bin/bash
# TRIAL, never merged: act-cost in three worlds. Run by the farm from the repository's root.
set -eo pipefail
O=${ACT_OUT:-/data/gene/n9}; mkdir -p "$O"
T() { echo "== $1 $(date -u +%T) load $(cut -d' ' -f1 /proc/loadavg)"; }
T build
(cd v2 && CARGO_PROFILE_RELEASE_DEBUG=line-tables-only cargo build --release -p worldd -p bench --bin worldd --bin act-cost 2>&1 | tail -5)
B=$CARGO_TARGET_DIR/release
T facts
KEY=$(git rev-parse HEAD:worlds HEAD:content HEAD:packages HEAD:v2/tools/import-eden HEAD:v2/tools/bench/act-cost | sha256sum | cut -c1-12)
F=$O/facts-$KEY; mkdir -p "$F"
if [ ! -f "$F/bombay.spots.json" ]; then
  pnpm install --frozen-lockfile --ignore-scripts --store-dir "$O/pnpm-store" --reporter=append-only 2>&1 | tail -2
  node v2/tools/bench/act-cost/facts.mjs --template worlds/templates/eden-2026.json --map content/worlds/eden/map.json --out "$F/eden.json" --spots "$F/eden.spots.json"
  node v2/tools/bench/act-cost/facts.mjs --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out "$F/mars.json" --spots "$F/mars.spots.json"
  node v2/tools/bench/act-cost/facts.mjs --template worlds/templates/mars-bombay-beach.json --map content/worlds/mars/map.json --out "$F/bombay.json" --spots "$F/bombay.spots.json"
fi
ls -la "$F"
for run in ${RUNS:-1}; do for w in ${WORLDS:-eden mars bombay}; do
  T "$w run $run"; R=$O/runs/${NAME:-first}/$w-$run; rm -rf "$R"; mkdir -p "$R/prof"
  a=(); [ $w = eden ] && a=(--stock content/worlds/eden/stock.json)
  if [ -n "$PROF" ]; then export WORLDD_PROF=$R/prof; fi
  "$B/act-cost" "$F/$w.json" "$F/$w.spots.json" content/kinds "$R/out" --secs "${SECS:-20}" --souls "${SOULS:-1,20,100}" --phases "${PHASES:-rest,say,wave,carry,walk,mixed}" "${a[@]}" 2>&1 | tee "$R/said.txt" || { echo "RED $w"; tail -20 "$R/out/worldd.log"; }
  [ -z "$PROF" ] || python3 .github/trial/stacks.py "$R"/prof/*.stacks > "$R/clock.txt" || true
  rm -rf "$R/out/w"
done; done
T done
