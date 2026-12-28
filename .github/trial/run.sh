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
  replica) t cargo test -p replica $FILTER ;;
  acts) t cargo test -p worldd --test acts $FILTER -- --nocapture ;;
  red) # the new rows without the change: main's own offer.rs and mod.rs, then only the crew not read again
    cp ../.github/trial/red/offer.rs ../.github/trial/red/mod.rs crates/sim/src/activity/
    t cargo test -p sim 11433 -- --nocapture; t cargo test -p worldd --test edit_served 11433 -- --nocapture
    git checkout crates/sim/src/activity; sed -i '/self.crew_again(/d' crates/sim/src/activity/offer.rs; git diff --stat
    t cargo test -p sim 11433 -- --nocapture; a=0 ;;
  activity) t cargo test -p sim --lib activity::; t cargo test -p worldd --test edit_served offered_build -- --nocapture ;;
  simall) t cargo test -p sim ;;
  allacts) t cargo test -p worldd --test acts ;;
  *) t cargo test -p worldd --test "$PART" ;;
esac
grep -a "^test .*FAILED\|panicked\|^error\|^test result" /tmp/said.txt | head -80
echo "TRIAL $PART result $a"; [ $a = 0 ]
