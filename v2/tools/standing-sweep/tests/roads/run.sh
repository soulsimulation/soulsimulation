#!/usr/bin/env bash
# MEASURE ONLY (#4932): from the repository's root. The town's facts from its template as it is here, the drives a client asks
# for in it (its own planner, read from its public repository), and each of them over the town's ground.
set -euo pipefail
T=$PWD/v2/tools/standing-sweep/tests/roads; W=${WORK:-$PWD/.local/roads}; mkdir -p "$W/out"
pnpm --version >/dev/null 2>&1 || corepack enable pnpm || npm i -g pnpm@10
[ -d node_modules/.pnpm ] || pnpm install --frozen-lockfile --ignore-scripts >"$W/install" 2>&1 || { tail -20 "$W/install"; exit 1; }
node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-bombay-beach.json --map content/worlds/mars/map.json --out "$W/facts.json" 2>&1 | tail -3
curl -sSfL -o "$W/route.mjs" https://raw.githubusercontent.com/soulsimulation/soul/e4bd7b59f0695828040e2de71c60f05fc40902ee/src/drive/route.mjs
ARMS=${ARMS:-marked,paved,camp,none} node "$T/rows.mjs" "$W" worlds/templates/mars-bombay-beach.json
cd v2; WORK=$W cargo test --locked --release -p standing-sweep --test way_there -- --ignored --nocapture 2>&1 | grep -E "^(DRIVE|ROADS|error|test |thread)|panicked|-->"
