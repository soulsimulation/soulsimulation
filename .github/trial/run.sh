#!/bin/bash
# TRIAL, never merged.
set -uo pipefail
BASE=9433528f6e70e9d8d20108586585de5fd9acb2a6; a=0; : > /tmp/said.txt; mkdir -p /tmp/late
t() { echo "::group::$*"; "$@" 2>&1 | tee -a /tmp/said.txt; [ ${PIPESTATUS[0]} = 0 ] || { a=1; echo "RED $*"; }; echo "::endgroup::"; }
cd v2
case "$PART" in
  new) t cargo fmt --all; git diff | sed 's/^/FMT /'; git checkout -q .; t cargo test --locked -p sim --test sunken_buildings; t cargo test --locked -p sim --lib -- i11437 i11408 headroom roofs what_lies ;;
  red) git checkout -q $BASE -- crates/sim/src/ground; cargo test --locked -p sim --test sunken_buildings i11437 2>&1 | tee /tmp/said.txt; cargo test --locked -p sim --lib i11437 2>&1 | tee -a /tmp/said.txt; [ "$(grep -ac 'test result: FAILED' /tmp/said.txt)" = 2 ] || { a=1; echo "RED it is green without the change"; } ;;
  sim) t cargo test --locked -p sim --no-fail-fast ;;
  quick) t env V2_QUICK_BASE=$BASE bash tools/ci.sh quick ;;
  walk) (cd ..; npm i -g pnpm@10 >/dev/null 2>&1; pnpm install --frozen-lockfile >/tmp/pnpm.log 2>&1 || { tail -20 /tmp/pnpm.log; })
    t cargo build -q --locked --release -p walk-gate; cp target/release/walk-gate /tmp/walk-gate.new
    git checkout -q $BASE -- crates; t cargo build -q --locked --release -p walk-gate; cp target/release/walk-gate /tmp/walk-gate.old; git checkout -q HEAD -- crates
    t node ../.github/trial/walks.mjs ;;
esac
grep -a "^test .*FAILED\|panicked\|^error\|^test result\|^WALK" /tmp/said.txt | head -120
echo "TRIAL $PART result $a"; [ $a = 0 ]
