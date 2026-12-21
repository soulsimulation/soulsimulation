#!/bin/bash
# TRIAL BRANCH ONLY, never merged (#8852). In v2/: the place tests (worldd-slots); the cost of judging Eden's places a
# tick, main and the branch in turn on one runner (facts-worldd-0).
main=20c5d3b7dd4a6b250b70b8a83ffef9be148f815b
export CARGO_TERM_COLOR=never
if [ "$1" = worldd-slots ]; then
  cargo test -p worldd --locked --lib ground_tests 2>&1 | grep -vE "Compiling|Download" | tail -80; rc=${PIPESTATUS[0]}
  cargo test -p worldd --locked --test stand_side --test moved_places 2>&1 | grep -E "^test |panicked|test result|^error" -A3 | tail -60
  exit "$rc"
fi
O="$RUNNER_TEMP/eden.json"
(cd .. && node v2/tools/import-eden/export/export.ts --template worlds/templates/eden-2026.json --map content/worlds/eden/map.json --out "$O") | tail -2
ls -la "$O" || exit 1
bin() { cargo test -p worldd --locked --release --lib --no-run 2>&1 | grep -o 'target/release/deps/worldd-[0-9a-f]*' | tail -1; }
b=$(bin); cp "$b" "$RUNNER_TEMP/branch" || exit 1
git checkout -q $main -- crates ../content || exit 1; m=$(bin); cp "$m" "$RUNNER_TEMP/main" || exit 1
cmp "$RUNNER_TEMP/main" "$RUNNER_TEMP/branch" && exit 1
cd crates/worldd; nproc
for i in 1 2 3 4 5; do for w in main branch; do echo "##### $w $i"; EDEN_FACTS=$O "$RUNNER_TEMP/$w" eden_judging --ignored --nocapture 2>&1 | grep -vE "^$|running" | cut -c1-300 | tail -40; done; done
uptime
