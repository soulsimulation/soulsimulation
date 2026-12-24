set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE "^\[|^named|^test .*FAILED|test result|panicked|called|left:|right:|one in the other|Vec3 \{|reads among|lie there|choices|clear of|^error|^warning|^ +-->|^[0-9 ]+\|.*|= note|crates/|^[+-]" | tail -120 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "Clippy" cargo clippy -p replica -p sim -p worldd --all-targets --locked -- -D warnings
part "definitions" cargo test -p replica --locked --lib -- kinds edit
part "served definitions" cargo test -p worldd --locked --test edit_served -- defin
part "slots, kinds" cargo test -p worldd --locked --test resting_slots --test god_kind_floors
part "sim kinds" cargo test -p sim --locked --lib -- defined slots
echo "green so far: rc $rc"
git checkout -q -- crates
sed -i 's/^    not_too_many(&d.entry)?;$//' crates/replica/src/kinds/defined.rs; git diff --stat -- crates
part "without the check (must fail)" cargo test -p replica --locked --lib -- a_new_definition_has_a_most
git checkout -q -- crates
echo "end rc $rc"
exit 0
