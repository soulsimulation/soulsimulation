set -uo pipefail
cd v2; rc=0
part() { local n=$1; shift; echo "== $n"; "$@" 2>&1 | grep -E "^test |test result|panicked|left:|right:|^error|^warning|^ +-->|OTHER-WAY|LOOSE-BLANK|^named:" | tail -60 | cut -c1-400; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; return 1; }; }
part "format, Clippy" bash -c 'cargo fmt --all --check && cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings'
part "clear_place" cargo test -p worldd --locked --test edit_served -- --nocapture --test-threads=1 clear_place
cp crates/worldd/tests/edit_served/clear_place.rs /tmp/clear_place.rs
cat ../.local-trial/other_way.rs >> crates/worldd/tests/edit_served/clear_place.rs
part "loose blank" cargo test -p worldd --locked --test edit_served -- --nocapture loose_blank
sed -i 's|^    let Some(there) = in_the_way(view, rules, what, into, slot) else {|    let Some(there) = in_the_way(view, rules, what, into, slot).filter(\|_\| false) else {|' crates/sim/src/forms/amounts.rs
grep -c "filter(|_| false)" crates/sim/src/forms/amounts.rs
echo "== without the rule"
cargo test -p worldd --locked --test edit_served -- --test-threads=1 a_thing_goes_into_a_place_only a_blank_goes_on 2>&1 | grep -E "^test |test result|panicked|left:|right:|^error|^named:" | cut -c1-300
r=${PIPESTATUS[0]}; [ "$r" != 0 ] && echo "== red without the rule, as it should be" || { echo "== PASSES WITHOUT THE RULE"; rc=1; }
exit $rc
