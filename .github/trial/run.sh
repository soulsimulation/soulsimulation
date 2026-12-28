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
  play) T=$PWD/target; R=$(cd ..; pwd); L=$R/.github/trial/play
    t cargo build --release --locked -p worldd -p gatewayd -p directoryd -p testworld
    t cargo build --release --locked -p assets --bin assets-check; t cargo build --release --locked -p directoryd --bin register-world
    V=$(sed -n '/^name = "wasm-bindgen"$/{n;s/^version = "\(.*\)"$/\1/p;}' Cargo.lock)
    t cargo install wasm-bindgen-cli --version "$V" --locked --root /tmp/tools --quiet
    t cargo build -p replica --release --target wasm32-unknown-unknown --locked --features vectors
    t /tmp/tools/bin/wasm-bindgen --target web --out-dir /tmp/pkg target/wasm32-unknown-unknown/release/replica.wasm
    t git clone -q --depth 1 https://github.com/soulsimulation/soul /tmp/soul; cd /tmp/soul; t npm ci --no-audit --no-fund; t node tools/kit.mjs fetch
    for f in tools/entry/format.mjs tools/entry/own-moves.mjs tools/entry/activity.mjs content/own-moves.json content/reactions.json packages/form-rules/placements.json packages/form-rules/shapes.json content/ground/palettes.json content/sky/palettes.json; do mkdir -p $(dirname $f); cp $R/$f $f; done
    (cd kit/share && find content -type f) | while read -r f; do [ -f $R/$f ] && cp $R/$f kit/share/$f; done
    export SOUL_DIR=/tmp/soul WORLDD=$T/release/worldd GATEWAYD=$T/release/gatewayd TESTWORLD=$T/release/testworld SOULS_REPLICA_PKG=/tmp/pkg BRAIN_MODE=fake
    timeout 900 node --test --test-reporter=spec $L/play.mjs 2>&1 | tee /tmp/late/play.log; [ ${PIPESTATUS[0]} = 0 ] || a=1
    timeout 700 node --test --test-reporter=spec $L/cost.mjs 2>&1 | tee /tmp/late/cost.log; [ ${PIPESTATUS[0]} = 0 ] || a=1; cd $R/v2 ;;
  replica) t cargo test -p replica $FILTER ;;
  acts) t cargo test -p worldd --test acts $FILTER -- --nocapture ;;
  allacts) t cargo test -p worldd --test acts ;;
  twice) t cargo test -p worldd --test acts $FILTER -- --nocapture
    python3 - <<'P'
p='crates/worldd/src/reacts.rs'; s=open(p).read()
for a,b in [('.filter(was)',''),('due - since < TICK','*due <= w.at + TICK'),('let seen = !(hides &&','let seen = !(false && hides &&'),('if hides && w.closed','if false && hides && w.closed'),('*by == id || !w.closed.hidden_beside','true || !w.closed.hidden_beside'),('*by == id || !kept(field)','true || !kept(field)')]:
    assert s.count(a)==1,(a,s.count(a)); s=s.replace(a,b)
open(p,'w').write(s)
P
    [ $? = 0 ] || a=1
    echo "WITHOUT THE MENDS (red is right here)"; cargo test -p worldd --test acts $FILTER 2>&1 | grep -a "^test \|panicked\|^error\|left:\|right:" | sed 's/^/WITHOUT /' ;;
  share) bash ../.github/trial/share.sh 6039586fca; a=$? ;;
  rel) t cargo test --release -p worldd --test acts i11548_770 -- --nocapture; t cargo test --release -p worldd --test acts i11548_770 -- --nocapture ;;
  *) t cargo test -p worldd --test "$PART" ;;
esac
grep -a "#11548" /tmp/said.txt
grep -a "^test .*FAILED\|panicked\|^error\|^test result" /tmp/said.txt | head -80
echo "TRIAL $PART result $a"; [ $a = 0 ]
