#!/bin/bash
# TRIAL, never merged.
set -uo pipefail
BASE=8fd3141d1494a38c6b76be44bcc8c96dad56fcbd; a=0; : > /tmp/said.txt; mkdir -p /tmp/late
t() { echo "::group::$*"; "$@" 2>&1 | tee -a /tmp/said.txt; [ ${PIPESTATUS[0]} = 0 ] || { a=1; echo "RED $*"; }; echo "::endgroup::"; }
cd v2
case "$PART" in
  new) t cargo fmt --all; git diff | sed 's/^/FMT /'; git checkout -q .; t cargo test --locked -p sim --test sunken_buildings; t cargo test --locked -p sim --lib -- i11437 i11408 headroom roofs what_lies ;;
  red) git checkout -q $BASE -- crates/sim/src/ground; cargo test --locked -p sim --test sunken_buildings i11437 2>&1 | tee /tmp/said.txt; cargo test --locked -p sim --lib i11437 2>&1 | tee -a /tmp/said.txt; [ "$(grep -ac 'test result: FAILED' /tmp/said.txt)" = 2 ] || { a=1; echo "RED it is green without the change"; } ;;
  gate) sed -i 's/ && stands_over(t, solid, \*bb, sq)//' crates/sim/src/ground/headroom.rs; git diff --stat; cargo test --locked -p sim --lib i11437_a_post 2>&1 | tee /tmp/said.txt; grep -aq 'test result: FAILED' /tmp/said.txt || { a=1; echo "RED the post test is green without the gate"; } ;;
  time) cat ../.github/trial/time_test.rs >> crates/sim/src/walk/town_local_tests.rs
    for k in 1 2; do echo "TIME with"; t cargo test --release --locked -p sim --lib i11437_time -- --ignored --nocapture
    git checkout -q $BASE -- crates/sim/src/ground; echo "TIME without" | tee -a /tmp/said.txt; t cargo test --release --locked -p sim --lib i11437_time -- --ignored --nocapture
    git checkout -q HEAD -- crates/sim/src/ground; done ;;
  sim) t cargo test --locked -p sim --no-fail-fast ;;
  quick) t env V2_QUICK_BASE=$BASE bash tools/ci.sh quick ;;
  facts) (cd ..; npm i -g pnpm@10 >/dev/null 2>&1; pnpm install --frozen-lockfile >/tmp/pnpm.log 2>&1 || tail -20 /tmp/pnpm.log)
    cd ..; D=$PWD/.local/import-eden; mkdir -p $D; X=v2/tools/import-eden/export/export.ts; M=content/worlds/mars/map.json
    t node $X; for w in mars-camp mars-two; do t node $X --template worlds/templates/$w.json --map $M --out .local/import-eden/$w.facts.json; done; ls -la $D
    export COVER_FACTS=$D/eden-2026.facts.json,$D/mars-two.facts.json FACTS=$D/eden-2026.facts.json EDEN_FACTS=$D/eden-2026.facts.json MARS_CAMP_FACTS=$D/mars-camp.facts.json; cd v2
    find crates/sim -name '*.rs' | sort | xargs awk 'FNR == 1 { want = 0 } /#\[ignore = "needs [^"]*facts/ { want = 1; next } want && match($0, /fn [a-z0-9_]+\(/) { print substr($0, RSTART + 3, RLENGTH - 4); want = 0 }' > /tmp/names; wc -l /tmp/names
    paths=$(cargo test -p sim --release --locked -- --ignored --list --format terse 2>/dev/null | sed -n 's/: test$//p' | awk 'NR == FNR { want[$0] = 1; next } { k = $0; sub(/.*::/, "", k) } want[k]' /tmp/names - | sort -u)
    t cargo test -p sim --release --locked --no-fail-fast -- --ignored --exact $paths ;;
  walk) (cd ..; npm i -g pnpm@10 >/dev/null 2>&1; pnpm install --frozen-lockfile >/tmp/pnpm.log 2>&1 || { tail -20 /tmp/pnpm.log; })
    t cargo build -q --locked --release -p walk-gate; cp target/release/walk-gate /tmp/walk-gate.new
    git checkout -q $BASE -- crates; t cargo build -q --locked --release -p walk-gate; cp target/release/walk-gate /tmp/walk-gate.old; git checkout -q HEAD -- crates
    t node ../.github/trial/walks.mjs ;;
esac
grep -a "^test .*FAILED\|panicked\|^error\|^test result\|^WALK\|^TIME" /tmp/said.txt | head -120
echo "TRIAL $PART result $a"; [ $a = 0 ]
