#!/bin/bash
# TRIAL, never merged.
set -uo pipefail
cd v2
export RUSTFLAGS="${RUSTFLAGS:-}"
a=0
t() { echo "::group::$*"; "$@" 2>&1 | tee -a /tmp/said.txt; [ ${PIPESTATUS[0]} = 0 ] || { a=1; echo "RED $*"; }; echo "::endgroup::"; }
case "$PART" in
  quick) t cargo fmt --all; git diff | head -3000 | sed 's/^/FMT /'; git diff --quiet || { a=1; echo 'RED format'; }; t cargo clippy -p worldd -p sim --all-targets -- -D warnings ;;
  acts) t env WORLDD_TEST_MAP=1 cargo test -p worldd --test acts same_moment -- --nocapture ;;
  counts) t env WORLDD_TEST_MAP=1 cargo test -p worldd --test acts counts -- --nocapture ;;
  own) t cargo test -p worldd --lib buildsafe ;;
  near) t cargo test -p sim --lib search_for_ground -- --nocapture; t cargo test -p sim --test mars_kitchen --test shores ;;
  lines) t cargo test -p worldd --lib lines:: -- --nocapture; t cargo test -p worldd --lib away::; t cargo test -p worldd --test edit_served i10926 -- --nocapture; t cargo test -p worldd --test edit_served line ;;
  lib) t cargo test -p worldd --lib; t cargo test -p worldd --bin worldd entries_upgrade; t cargo test -p replica --lib ;;
  said) t cargo test -p sim --lib said:: -- --nocapture; t cargo test -p sim --test said -- --nocapture; t cargo test -p worldd --lib clock_end; t cargo test -p worldd --bin worldd stopped; t cargo test -p worldd --test stopped --test watchdog --test audit_print ;;
  sim) t cargo test -p sim --lib; t cargo test -p replica --lib schedule ;;
  served) t cargo test -p worldd --test edit_served -- ${FILTER:-i10418} --nocapture ;;
  leg-*) t env V2_LEG="${PART#leg-}" bash tools/ci.sh "${PART#leg-}" ;;
  *) t cargo test -p worldd --test "$PART" ;;
esac
grep -a "^test .*FAILED\|panicked\|^error\|^test result" /tmp/said.txt | head -80
echo "TRIAL $PART result $a"; [ $a = 0 ]
