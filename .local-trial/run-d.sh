set -uo pipefail
R=$PWD; F=$R/.local/import-eden; mkdir -p $F; rc=0
X=v2/tools/import-eden/export/export.ts
node $X --map content/worlds/eden/map.json | cut -c1-200
node $X --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out $F/mars-two.facts.json | cut -c1-200
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -E "^test .*FAILED|^test .*(sized|second_cup)|test result|panicked|left:|right:|^error|^warning|^ +-->|^    [a-z_:]+$" | tail -80 | cut -c1-300; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
red() { # name, cargo test arguments: its tests must fail, and must have been run
  local n=$1; shift; echo "== $n"; cargo test --locked "$@" > /tmp/red.log 2>&1; local got=$?
  grep -E "^test |test result|panicked|^error" /tmp/red.log | cut -c1-300
  if [ $got != 0 ] && grep -q "^test result: FAILED" /tmp/red.log; then echo "== red, as it should be"; else echo "== NOT RED"; rc=1; fi; }
part "format" cargo fmt --all --check
part "Clippy" cargo clippy -p replica -p sim -p worldd --all-targets --locked -- -D warnings
part "sim, replica" cargo test -p sim -p replica --locked --lib
part "sim set-downs on the templates" cargo test --release -p sim --locked --lib -- --ignored setdown
part "second_cup, clear_place" cargo test -p worldd --locked --test edit_served -- --test-threads=2 second_cup clear_place
cat ../.local-trial/tops_list.rs >> crates/sim/src/setdown/tests/sized.rs
export WORLDS=$F/eden-2026.facts.json,$F/mars-two.facts.json
echo "== list"; date -u +%T; timeout 1800 cargo test --release -p sim --locked --lib -- --ignored --nocapture tops_list 2>&1 | grep -aE "^LIST|^TIME|^FULL|^ROW|panicked|^error|^ +-->|test result" | cut -c1-260 | head -9000; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== list FAILED"; }
date -u +%T
git checkout -q crates/sim/src/setdown/tests/sized.rs
[ $rc = 0 ] || exit 1
M=crates/sim/src/setdown/mod.rs; cp $M /tmp/mod.rs
python3 - <<'P'
p='crates/sim/src/setdown/mod.rs'; s=open(p).read(); a='bars: high > LOW && !sizes.lain_on,'
assert s.count(a)==1; open(p,'w').write(s.replace(a,'bars: false && high > LOW && !sizes.lain_on,'))
P
red "without the rule, sim" -p sim --lib -- setdown::tests::sized
red "without the rule, served" -p worldd --test edit_served -- --test-threads=1 second_cup
cp /tmp/mod.rs $M; git diff --exit-code -- crates || exit 1
export RUST_TEST_THREADS=8
part "edit_served, whole" cargo test -p worldd --locked --test edit_served
part "worldd's own tests" cargo test -p worldd --locked --lib
part "acts and set-downs" cargo test -p worldd --locked --test acts --test setdown
date -u +%T
exit $rc
