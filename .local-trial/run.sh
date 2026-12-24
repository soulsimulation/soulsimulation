set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE -A2 "^test .*FAILED|test result|panicked|left:|right:|^error|^warning|^ +-->|^[0-9 ]+\|.*|= note|= help|crates/|^[+-]" | tail -200 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "own, sim" cargo test -p sim --locked --lib -- setdown forms compare
part "own, worldd" cargo test -p worldd --locked --lib -- i10498 i7748 placed_into places_there
part "Clippy" cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings
echo "green so far: rc $rc"
sed -i 's/self.view.taken_in(into, slot).len() >= scene::slot_places(v, slot)/false \&\& scene::slot_places(v, slot) == 0/' crates/sim/src/forms/amounts.rs; git diff --stat -- crates
part "places alone (must fail)" cargo test -p sim --locked --lib -- i10498
git checkout -q -- crates
echo "end rc $rc"
exit 0
