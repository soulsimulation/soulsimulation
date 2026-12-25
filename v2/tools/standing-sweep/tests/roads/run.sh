#!/usr/bin/env bash
# MEASURE ONLY (#4932): from the repository's root. The packages, the town's facts with its roads marked, and the drives.
set -euo pipefail
T=v2/tools/standing-sweep/tests/roads; W=${WORK:-$PWD/.local/roads}; mkdir -p "$W/out"
pnpm --version >/dev/null 2>&1 || corepack enable pnpm || npm i -g pnpm@10
[ -d node_modules/.pnpm ] || pnpm install --frozen-lockfile --ignore-scripts >"$W/install" 2>&1 || { tail -20 "$W/install"; exit 1; }
[ -f "$W/facts.json" ] || { node $T/drives.mjs worlds/templates/mars-bombay-beach.json "$W/town.json"; node v2/tools/import-eden/export/export.ts --template "$W/town.json" --map content/worlds/mars/map.json --out "$W/facts.json" 2>&1 | tail -3; }
cd v2; FACTS=$W/facts.json ROWS=$PWD/tools/standing-sweep/tests/roads/${ROWS:-rows.txt} OUT=$W/out cargo test --locked --release -p standing-sweep --test way_there -- --ignored --nocapture 2>&1 | grep -E "^(DIAG|DRIVE|NONE|ROADS|error|test |thread)|panicked|-->|LEG"
