set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE -A2 "^test .*FAILED|test result|panicked|called|left:|right:|stopped|far ground|past the open|is drawn|^edit\.|attempt to|^error|^warning|^ +-->|^[0-9 ]+\|.*|= note|= help|crates/|^[+-]" | tail -200 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "Clippy" cargo clippy -p sim -p replica -p worldd --all-targets --locked -- -D warnings
part "own, sim" cargo test -p sim --locked --lib -- i10490 --nocapture
part "own, replica" cargo test -p replica --locked --lib -- reach i10471
part "sim edits and ground" cargo test -p sim --locked --lib -- edit ground town i10471
part "own, served" cargo test -p worldd --locked --test edit_served -- far_ground edge_walk --nocapture
part "worldd's test files" cargo test -p worldd --locked --no-fail-fast $(ls crates/worldd/tests/*.rs | xargs -n1 basename | sed 's/\.rs$//' | grep -vx "edit_served\|acts" | sed 's/^/--test /')
echo "green so far: rc $rc"
sed -i 's/pub const DRAWN_PAST: i64 = 1_000_000_000;/pub const DRAWN_PAST: i64 = 100_000_000_000_000;/' crates/sim/src/ground/open.rs; git diff --stat -- crates
part "drawn anywhere (must fail)" cargo test -p sim --locked --lib -- i10490_a_line
git checkout -q -- crates
echo "end rc $rc"
exit 0
