#!/bin/bash
# TRIAL, never merged.
set -uo pipefail
cd v2
MAIN=7763b12ea1
export RUSTFLAGS="${RUSTFLAGS:-}"
mkdir -p /tmp/late; a=0
t() { echo "::group::$*"; "$@" 2>&1 | tee -a /tmp/said.txt; [ ${PIPESTATUS[0]} = 0 ] || { a=1; echo "RED $*"; }; echo "::endgroup::"; }
case "$PART" in
  drivesim) t cargo test -p sim --lib courses::driven -- --nocapture ;;
  sim) t cargo test -p sim ;;
  intime) t cargo test -p worldd --test driven in_time -- --nocapture ;;
  driven) t cargo test -p worldd --test driven -- --nocapture ;;
  redtime) git checkout -q $MAIN -- crates/sim/src crates/worldd/src; cargo test -p worldd --test driven in_time -- --nocapture 2>&1 | tee /tmp/said.txt; grep -aq "test result: FAILED" /tmp/said.txt || { a=1; echo "RED it is green without the change"; } ;;
  probe) (cd ..; npm i -g pnpm@10 >/dev/null 2>&1; pnpm install --frozen-lockfile >/tmp/pnpm.log 2>&1 || { a=1; tail -20 /tmp/pnpm.log; })
    P=tools/walk-gate/src/bin/drive-probe.rs; mkdir -p tools/walk-gate/src/bin; cp ../.github/trial/drive-probe.rs $P
    t cargo build -q --release -p walk-gate --bin drive-probe; cp target/release/drive-probe /tmp/probe-new
    git checkout -q $MAIN -- crates/sim/src crates/worldd/src; t cargo build -q --release -p walk-gate --bin drive-probe; cp target/release/drive-probe /tmp/probe-old
    node ../.github/trial/facts.mjs $(cd ..; pwd) /tmp/facts eden-2026; F=$(ls /tmp/facts/eden-2026.facts.json)
    E="63.5,0,0:53,57.5 63.5,0,0:57.5,-26.5 63.5,0,0:24,-7 63.5,0,0:92,-28 63.5,0,0:23,6 63.5,0,0:57,-10 63.5,0,0:57.2,-21.5"
    for n in 0 200; do for k in 1 2 3; do for side in old new; do echo "== $side, $n about, round $k"; t /tmp/probe-$side $F ../content/kinds 1 6 $n $E; done; done; done | tee /tmp/late/probe.txt ;;
  quick) t bash tools/ci.sh quick; t cargo clippy -p worldd -p sim --all-targets -- -D warnings; t cargo fmt --all; git diff | head -3000 | sed 's/^/FMT /'; git diff --quiet || { a=1; echo 'RED format'; } ;;
  compare) W=it_says_no_way_only_where; t cargo test -p sim --lib $W -- --nocapture; git checkout -q $MAIN -- crates/sim/src; t cargo test -p sim --lib $W -- --nocapture; grep -a 'driven: DIFFERS\|driven: before and now' /tmp/said.txt | cut -c1-420 ;;
  streetnew) t cargo test -p worldd --test driven two_cars_that_cannot -- --nocapture; grep -a 'searched\|driven\|car [01]\|nearest\|finished in' /tmp/said.txt | cut -c1-300 | tail -40 ;;
  streetold) git checkout -q $MAIN -- crates/sim/src crates/worldd/src; git checkout -q $MAIN -- crates/worldd/tests/driven.rs; t cargo test -p worldd --test driven two_cars_that_cannot -- --nocapture; grep -a 'searched\|driven\|car [01]\|nearest\|finished in' /tmp/said.txt | cut -c1-300 | tail -40 ;;
  *) t cargo test -p worldd --test "$PART" ;;
esac
grep -a "^test .*FAILED\|panicked\|^error\|^test result" /tmp/said.txt | head -80
echo "TRIAL $PART result $a"; [ $a = 0 ]
