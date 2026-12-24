set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE -A2 "^test .*FAILED|test result|panicked|called|left:|right:|stopped|far ground|^edit\.|attempt to|^error|^warning|^ +-->|^[0-9 ]+\|.*|= note|= help|crates/|^[+-]" | tail -200 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "Clippy" cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings
part "own" cargo test -p sim --locked --lib -- i10490 --nocapture
part "terrain, town" cargo test -p sim --locked --lib -- edit::terrain walk::town ground
part "own, served" cargo test -p worldd --locked --test edit_served -- far_ground edge_walk undo --nocapture
part "undo" cargo test -p worldd --locked --lib -- undo
echo "green so far: rc $rc"
sed -i 's/^        if open.apart {$/        if false {/' crates/sim/src/walk/town.rs; git diff --stat -- crates
part "only the edge compared (must fail)" cargo test -p sim --locked --lib -- i10490_between
git checkout -q -- crates
echo "end rc $rc"
exit 0
