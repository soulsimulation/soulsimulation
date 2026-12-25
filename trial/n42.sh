#!/bin/bash
# TRIAL, never merged: the campus walk, each end of a walk printed.
set -euo pipefail
cd "$(dirname "$0")/.."
command -v pnpm node cargo
[ -d node_modules ] || pnpm install --frozen-lockfile 2>&1 | tail -2
f=.local/import-eden/mars-two.facts.json
[ -s $f ] || node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out $f | tail -2
cd v2
cargo test -p worldd --release --locked --test first_walk the_first_soul_born_on_the_mars_campus_walks -- --ignored --exact --nocapture 2>&1 | grep -vE '^ +(Compiling|Downloaded|Downloading)'
