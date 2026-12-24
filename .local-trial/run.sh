set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE -A2 "^test .*FAILED|test result|panicked|called|left:|right:|attempt to|^error|^warning|^ +-->|^[0-9 ]+\|.*|= note|= help|crates/|^[+-]" | tail -200 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "worldd's edits" cargo test -p worldd --locked --test edit
part "replica, whole" cargo test -p replica --locked
part "own, sim" cargo test -p sim --locked --lib -- i10490 i10471 edit ground
part "Clippy" cargo clippy -p sim -p replica -p worldd --all-targets --locked -- -D warnings
part "own, served" cargo test -p worldd --locked --test edit_served -- far_ground edge_walk ground line path
echo "green so far: rc $rc"
sed -i 's/reach::points(\*field, now.as_ref(), &to)/reach::points(*field, now.as_ref(), \&Value::Array(rows.clone()))/' crates/replica/src/edit/mod.rs; git diff --stat -- crates
part "as it was (must fail)" cargo test -p worldd --locked --test edit -- i10490
git checkout -q -- crates
sed -i 's/pub const DRAWN_PAST: i64 = 1_000_000_000;/pub const DRAWN_PAST: i64 = 100_000_000_000_000;/' crates/sim/src/ground/open.rs; git diff --stat -- crates
part "drawn anywhere (must fail)" cargo test -p sim --locked --lib -- i10490_a_line
git checkout -q -- crates
echo "end rc $rc"
exit 0
