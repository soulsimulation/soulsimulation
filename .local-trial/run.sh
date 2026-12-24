set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE -A2 "^test .*FAILED|test result|panicked|called|left:|right:|stopped|does not start|attempt to|^error|^warning|^ +-->|^[0-9 ]+\|.*|= note|= help|crates/|^[+-]" | tail -200 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "own" cargo test -p sim --locked --lib -- i10471
part "own, edits" cargo test -p replica --locked --lib -- reach i10471 a_things_own a_new_definitions a_records_kind
part "own, on a world" cargo test -p worldd --locked --test edit
part "Clippy" cargo clippy -p replica -p sim -p worldd --all-targets --locked -- -D warnings
part "sim, whole" cargo test -p sim --locked
part "replica" cargo test -p replica --locked
part "acts" cargo test -p worldd --locked --test acts
part "edit_served" cargo test -p worldd --locked --test edit_served
echo "green so far: rc $rc"
sed -i 's/^const MOST: i64 = 256;/const MOST: i64 = i64::MAX;/' crates/sim/src/ground/grid.rs; git diff --stat -- crates
part "every cell of a large one (must fail)" timeout 900 cargo test -p sim --locked --lib -- i10471_a_box_is_entered
git checkout -q -- crates
sed -i 's/if share(c, asked) \&\& first.is_none_or(|f| at < f) \&\& meets(\*k)/if meets(*k)/' crates/sim/src/ground/grid.rs; git diff --stat -- crates
part "the first of any order (must fail)" cargo test -p sim --locked --lib -- i10471_large_boxes
git checkout -q -- crates
sed -i 's/DRAWN_LENGTHS.contains(&k) =>/k.is_empty() =>/' crates/replica/src/kinds/defined.rs; git diff --stat -- crates
part "a drawn shape of any size (must fail)" cargo test -p replica --locked --lib -- i10471_a_drawn
git checkout -q -- crates
echo "end rc $rc"
exit 0
