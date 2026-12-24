set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE -A2 "^test .*FAILED|test result|panicked|called|left:|right:|stopped|far ground|^edit\.|attempt to|^error|^warning|^ +-->|^[0-9 ]+\|.*|= note|= help|crates/|^[+-]" | tail -200 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "own" cargo test -p sim --locked --lib -- i10490 --nocapture
part "terrain" cargo test -p sim --locked --lib -- edit::terrain
part "own, served" cargo test -p worldd --locked --test edit_served -- far_ground edge_walk --nocapture
part "Clippy" cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings
part "sim, whole" cargo test -p sim --locked
part "edit" cargo test -p worldd --locked --test edit
part "edit_served" cargo test -p worldd --locked --test edit_served
echo "green so far: rc $rc"
sed -i 's/if squares_in(b) > SQUARES_MOST {/if false {/' crates/sim/src/ground/mod.rs; git diff --stat -- crates
part "every square of the box (must fail)" timeout 300 bash -c "ulimit -v 12000000; cargo test -p sim --locked --lib -- i10490_a_ground_whose"
git checkout -q -- crates
echo "end rc $rc"
exit 0
