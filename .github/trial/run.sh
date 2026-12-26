#!/bin/bash
# TRIAL, never merged.
set -uo pipefail
cd v2
export RUSTFLAGS="${RUSTFLAGS:-}"
a=0
t() { echo "::group::$*"; "$@" 2>&1 | tee -a /tmp/said.txt; [ ${PIPESTATUS[0]} = 0 ] || { a=1; echo "RED $*"; }; echo "::endgroup::"; }
case "$PART" in
  quick) t cargo fmt --all; git diff | head -3000 | sed 's/^/FMT /'; git diff --quiet || { a=1; echo 'RED format'; }; t cargo clippy -p worldd -p sim --all-targets -- -D warnings ;;
  worn) t cargo test -p worldd --test wear -- --nocapture; t cargo test -p worldd --lib worn:: -- --nocapture; t cargo test -p worldd --test join -- --nocapture ;;
  lib) t cargo test -p worldd --lib; t cargo test -p sim --lib text:: ;;
  words) t cargo test -p worldd --test words --test words_over_restart --test restart_answers --test tick --test checker_bodies --test class_seats --test wear_reach --test wind_down ;;
  serve) t cargo test -p worldd --test serve ;;
  leg-*) t env V2_LEG="${PART#leg-}" bash tools/ci.sh "${PART#leg-}" ;;
  *) echo "no such part"; a=1 ;;
esac
grep -a "^not ok\|^✖\|^test .*FAILED\|panicked\|^error\|^test result\|^WRONG" /tmp/said.txt | head -80
echo "TRIAL $PART result $a"; [ $a = 0 ]
