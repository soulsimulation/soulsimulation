set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE -A2 "^test .*FAILED|test result|panicked|called|left:|right:|stopped|far ground|past the open|is drawn|^edit\.|attempt to|^error|^warning|^ +-->|^[0-9 ]+\|.*|= note|= help|crates/|^[+-]" | tail -200 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "own, sim" cargo test -p sim --locked --lib -- i10490 --nocapture
part "own, replica" cargo test -p replica --locked --lib -- reach
part "own, served" cargo test -p worldd --locked --test edit_served -- far_ground edge_walk --nocapture
part "Clippy" cargo clippy -p sim -p replica -p worldd --all-targets --locked -- -D warnings
part "sim, whole" cargo test -p sim --locked
part "replica, whole" cargo test -p replica --locked
part "edit" cargo test -p worldd --locked --test edit
part "edit_served" cargo test -p worldd --locked --test edit_served
part "gatewayd edits" cargo test -p gatewayd --locked --test edit_buildsafe
part "templates" cargo test -p worldd --locked --lib -- template
echo "green so far: rc $rc"
sed -i 's/pub const DRAWN_PAST: i64 = 1_000_000_000;/pub const DRAWN_PAST: i64 = 100_000_000_000_000;/' crates/sim/src/ground/open.rs; git diff --stat -- crates
part "drawn anywhere (must fail)" cargo test -p sim --locked --lib -- i10490_a_line
git checkout -q -- crates
echo "end rc $rc"
exit 0
