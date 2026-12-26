#!/bin/bash
# TRIAL, never merged.
set -uo pipefail
cd v2
export RUST_BACKTRACE=1
a=0
t() { echo "::group::$*"; "$@" 2>&1 | tee -a /tmp/said.txt; [ ${PIPESTATUS[0]} = 0 ] || { a=1; echo "RED $*"; }; echo "::endgroup::"; }
case "$PART" in
  quick) cargo fmt --all; git diff | sed 's/^/FMT /'; git diff --quiet || { a=1; echo 'RED format'; }; t cargo clippy -p worldd --all-targets --locked -- -D warnings; t cargo test -p worldd --lib away; t cargo test -p worldd --lib i7028 ;;
  acts-all) t cargo test --no-fail-fast -p worldd --test acts ;;
  lines) for f in i10926 kept_share line_ lines::; do t cargo test --no-fail-fast -p worldd --test edit_served "$f" -- --nocapture; done; t cargo test -p worldd --lib lines:: ;;
  rest) for f in restart_owed landing_stranger ordinary_geometry_commands; do t cargo test --no-fail-fast -p worldd --test $f; done ;;
  many) t cargo test --release -p worldd --test edit_served i10926_measure -- --ignored --nocapture ;;
  *) t cargo test --no-fail-fast -p worldd --test "$PART" ;;
esac
grep -a "^test .*FAILED\|panicked\|^error\|^test result\|MANY" /tmp/said.txt | head -80
echo "TRIAL $PART result $a"; [ $a = 0 ]
