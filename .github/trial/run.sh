#!/bin/bash
# TRIAL, never merged.
set -uo pipefail
cd v2
export RUSTFLAGS="${RUSTFLAGS:-}"
a=0
t() { echo "::group::$*"; "$@" 2>&1 | tee -a /tmp/said.txt; [ ${PIPESTATUS[0]} = 0 ] || { a=1; echo "RED $*"; }; echo "::endgroup::"; }
case "$PART" in
  quick) t cargo fmt --all; git diff | head -3000 | sed 's/^/FMT /'; git diff --quiet || { a=1; echo 'RED format'; }; t cargo clippy -p worldd -p sim --all-targets -- -D warnings ;;
  driven) t cargo test -p worldd --test driven -- --nocapture ;;
  hut) t cargo test -p worldd --test driven one_hut -- --nocapture ;;
  one) t cargo test -p worldd --test driven one_place -- --nocapture ;;
  near) t cargo test -p sim --lib driven::tests::near -- --nocapture ;;
  sim) t cargo test -p sim --lib courses:: -- --nocapture ;;
  lib) t cargo test -p worldd --lib ;;
  lines) t cargo test -p worldd --test edit_served line -- --nocapture ;;
  client) t cargo build -p worldd -p gatewayd -p testworld -p directoryd --locked; B=$PWD/target/debug; git clone -q https://github.com/soulsimulation/soul.git /tmp/soul && git -C /tmp/soul checkout -q 6c533cef37e41008cadc2439e92d848563ebf7d7 || a=1
    cd /tmp/soul && (npm ci --silent || true); t npm run kit
    echo "BEFORE: the pinned kit's own world"; sha256sum kit/bin/linux-x64/worldd
    if node tools/test.mjs src/drive/two.world.test.mjs > /tmp/before.txt 2>&1; then a=1; echo 'RED the test passes on a world without the change'; fi; grep "^✖\|^✔\|: drive:\|in all\|AssertionError" /tmp/before.txt | cut -c1-260; echo "AFTER: this branch's world"
    for p in worldd gatewayd testworld directoryd; do cp $B/$p kit/bin/linux-x64/$p && cmp $B/$p kit/bin/linux-x64/$p || a=1; done; sha256sum $B/worldd kit/bin/linux-x64/worldd
    t node tools/test.mjs src/drive/two.world.test.mjs; sha256sum kit/bin/linux-x64/worldd ;;
  leg-*) t env V2_LEG="${PART#leg-}" bash tools/ci.sh "${PART#leg-}" ;;
  *) echo "no such part"; a=1 ;;
esac
grep -a "^not ok\|^✖\|^test .*FAILED\|panicked\|^error\|^test result\|^WRONG" /tmp/said.txt | head -80
echo "TRIAL $PART result $a"; [ $a = 0 ]
