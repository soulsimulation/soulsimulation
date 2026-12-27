#!/bin/bash
# TRIAL, never merged.
set -uo pipefail
BASE=$(git merge-base HEAD origin/main); a=0; : > /tmp/said.txt; T=$PWD/.github/trial
t() { echo "::group::$*"; "$@" 2>&1 | tee -a /tmp/said.txt; [ ${PIPESTATUS[0]} = 0 ] || { a=1; echo "RED $*"; }; echo "::endgroup::"; }
cd v2
case "$PART" in
  kinds) t cargo fmt --all; git diff | sed 's/^/FMT /' | tee /tmp/fmt.txt; git checkout -q .
    t cargo test --locked -p worldd --test god_kind_floors -- --nocapture; t cargo test --locked -p replica --lib -- kinds::; t cargo test --locked -p import-eden
    cp $T/records.rs crates/worldd/tests/t2_records.rs; OWN_RECORDS=$T/records t cargo test --locked -p worldd --test t2_records -- --nocapture ;;
  served) t timeout 2400 cargo test --locked -p worldd --test edit_served -- own_tower --nocapture
    python3 $T/patch.py; 
    OWN_TOWER=$T/records/tower.json t timeout 2400 cargo test --locked -p worldd --test edit_served -- own_tower --nocapture ;;
  quick) t env V2_QUICK_BASE=$BASE bash tools/ci.sh quick ;;
esac
grep -a "^test .*FAILED\|panicked\|^error\|^test result\|REFUSED\|taken,\|µm\|it goes\|somebody in it" /tmp/said.txt | cut -c1-400 | head -120
echo "TRIAL $PART result $a"; [ $a = 0 ]
