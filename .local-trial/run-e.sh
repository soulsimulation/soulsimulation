set -uo pipefail
cd v2; rc=0
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -E "^test .*(FAILED|failed)|^test .*clear_place|test result|panicked|left:|right:|^error|^warning|^ +-->|^named:.*(take|set_blank)|^    [a-z_:]+$" | tail -60 | cut -c1-400; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
red() { # name, test: its tests must fail
  echo "== $1"; cargo test -p worldd --locked --test edit_served -- --test-threads=1 "$2" 2>&1 | grep -E "^test |test result|panicked|left:|right:|^error" | cut -c1-300
  [ ${PIPESTATUS[0]} != 0 ] && echo "== red, as it should be" || { echo "== PASSES WITHOUT IT"; rc=1; }; }
part "format, Clippy" bash -c 'cargo fmt --all --check && cargo clippy -p replica -p sim -p worldd --all-targets --locked -- -D warnings'
part "clear_place, named" cargo test -p worldd --locked --test edit_served -- --nocapture --test-threads=1 clear_place
part "replica's own tests" cargo test -p replica --locked --lib
part "sim's forms, slots, edit, setdown" cargo test -p sim --locked --lib -- forms slots edit setdown
F=crates/sim/src/forms/amounts.rs; cp $F /tmp/amounts.rs
[ $rc = 0 ] || exit 1
python3 - <<'P'
p='crates/sim/src/forms/amounts.rs'; s=open(p).read(); a=' || !can_take(view, rules, by, id)'
assert s.count(a)==1; open(p,'w').write(s.replace(a,' || (false && !can_take(view, rules, by, id))'))
P
red "without the exception" what_the_asker_cannot
cp /tmp/amounts.rs $F
python3 - <<'P'
p='crates/sim/src/forms/amounts.rs'; s=open(p).read(); a='in_the_way(view, rules, by, what, into, slot)'
assert s.count(a)==1; open(p,'w').write(s.replace(a,a+'.filter(|_| false)'))
P
red "without the rule" a_thing_goes_into_a_place_only
red "without the rule, the bench" a_blank_goes_on
cp /tmp/amounts.rs $F
git diff --exit-code -- crates || exit 1
export RUST_TEST_THREADS=8
part "edit_served, whole" cargo test -p worldd --locked --test edit_served
part "worldd's own tests" cargo test -p worldd --locked --lib
part "acts and set-downs" cargo test -p worldd --locked --test acts --test setdown
date -u +%T
exit $rc
