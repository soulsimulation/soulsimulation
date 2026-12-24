set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE -A2 "^test .*FAILED|test result|panicked|called|left:|right:|^error|^warning|^ +-->|^[0-9 ]+\|.*|= note|crates/|^[+-]" | tail -160 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "Clippy" cargo clippy -p replica -p sim -p worldd --all-targets --locked -- -D warnings
part "replica" cargo test -p replica --locked
part "sim edits and forms" cargo test -p sim --locked --lib -- edit forms timed
part "served definitions" cargo test -p worldd --locked --test edit_served -- defin creator kind
part "other readers of a definition" cargo test -p worldd --locked --test god_kind_floors --test roam --test creator_geometry --test resting_slots
echo "green so far: rc $rc"
sed -i 's/^    if new {$/    if false \&\& new {/' crates/replica/src/kinds/defined.rs; git diff --stat -- crates
part "not asked when new (must fail)" cargo test -p replica --locked --lib -- a_new_definitions_numbers
git checkout -q -- crates
sed -i 's/^    within_most(&mut entry);$/    let _ = \&mut entry;/' crates/replica/src/kinds/defined.rs; git diff --stat -- crates
part "an old one read as it is (must fail)" cargo test -p replica --locked --lib -- a_new_definitions_numbers
git checkout -q -- crates
echo "end rc $rc"
exit 0
