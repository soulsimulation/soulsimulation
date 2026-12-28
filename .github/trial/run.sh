#!/bin/bash
# TRIAL, never merged.
set -uo pipefail
cd v2
export RUSTFLAGS="${RUSTFLAGS:-}"
mkdir -p /tmp/late; a=0
t() { echo "::group::$*"; "$@" 2>&1 | tee -a /tmp/said.txt; [ ${PIPESTATUS[0]} = 0 ] || { a=1; echo "RED $*"; }; echo "::endgroup::"; }
case "$PART" in
  check) t cargo check -q -p worldd --message-format short; t cargo check -q -p worldd -p replica -p sim --all-targets; t cargo fmt --all; git diff | head -3000 | sed 's/^/FMT /' ;;
  quick) t bash tools/ci.sh quick; t cargo clippy -p worldd -p sim -p replica --all-targets -- -D warnings; t cargo fmt --all; git diff | head -3000 | sed 's/^/FMT /'; git diff --quiet || { a=1; echo 'RED format'; } ;;
  libs) t cargo test -p replica --lib kinds::; t cargo test -p replica --lib edit::; t cargo test -p skills --test form_args; t cargo test -p sim --lib forms:: -- --nocapture ;;
  replica) t cargo test -p replica $FILTER ;;
  acts) t cargo test -p worldd --test acts $FILTER -- --nocapture ;;
  allacts) t cargo test -p worldd --test acts ;;
  *) t cargo test -p worldd --test "$PART" ;;
esac
grep -a "^test .*FAILED\|panicked\|^error\|^test result" /tmp/said.txt | head -80
echo "TRIAL $PART result $a"; [ $a = 0 ]
