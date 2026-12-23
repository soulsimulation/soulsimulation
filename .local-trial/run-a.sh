set -uo pipefail
cd v2; rc=0
part() { local n=$1; shift; echo "== $n"; "$@" 2>&1 | grep -E "^test |test result|panicked|left:|right:|^error|^warning|^ +-->|OTHER-WAY|^named:|place-blocked|assert|step|v2:" | tail -90 | cut -c1-400; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; return 1; }; }
part "format, kind names, Clippy" bash -c 'cargo fmt --all --check && cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings'
part "new cases" cargo test -p worldd --locked --test edit_served -- --nocapture --test-threads=1 clear_place room_in_a_place named_things
part "sim forms and edits" cargo test -p sim --locked --lib -- forms:: edit:: slots:: setdown::
cat ../.local-trial/other_way.rs >> crates/worldd/tests/edit_served/clear_place.rs
part "other way round" cargo test -p worldd --locked --test edit_served -- --nocapture other_way_round
sed -i 's|^    let Some(there) = in_the_way(view, rules, what, into, slot) else {|    let Some(there) = in_the_way(view, rules, what, into, slot).filter(\|_\| false) else {|' crates/sim/src/forms/amounts.rs
git diff --stat; grep -c "filter(|_| false)" crates/sim/src/forms/amounts.rs
echo "== without the rule"
cargo test -p worldd --locked --test edit_served -- --test-threads=1 a_thing_goes_into_a_place_only a_blank_goes_on 2>&1 | grep -E "^test |test result|panicked|left:|right:|^error" | cut -c1-300
r=${PIPESTATUS[0]}; [ "$r" != 0 ] && echo "== red without the rule, as it should be" || { echo "== PASSES WITHOUT THE RULE"; rc=1; }
exit $rc
