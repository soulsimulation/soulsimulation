set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE "^test .*FAILED|^test .*(sized|second_cup)|test result|panicked|Got|left:|right:|^error|^warning|^ +-->|^setdown|^    [a-z_0-9:]+$" | tail -80 | cut -c1-600; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
red() { # name, cargo test arguments: its tests must fail, and must have been run
  local n=$1; shift; echo "== $n"; cargo test --locked "$@" > /tmp/red.log 2>&1; local got=$?
  grep -aE "^test |test result|panicked|^error" /tmp/red.log | cut -c1-300
  if [ $got != 0 ] && grep -q "^test result: FAILED" /tmp/red.log; then echo "== red, as it should be"; else echo "== NOT RED"; rc=1; fi; }
part "format" cargo fmt --all --check
part "Clippy" cargo clippy -p replica -p sim -p worldd --all-targets --locked -- -D warnings
part "second_cup" cargo test -p worldd --locked --test edit_served -- --test-threads=2 second_cup clear_place
part "sim, replica" cargo test -p sim -p replica --locked --lib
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
