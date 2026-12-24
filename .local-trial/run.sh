set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE -A2 "^test .*FAILED|test result|panicked|called|left:|right:|choices:|attempt to|^error|^warning|^ +-->|^[0-9 ]+\|.*|= note|= help|crates/|^[+-]" | tail -220 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "check" cargo check -p sim -p worldd --all-targets --locked
part "own, sim" cargo test -p sim --locked --lib -- setdown::tests::choice --nocapture
part "own, worldd" cargo test -p worldd --locked --lib -- i10498 i7748 placed_into
part "Clippy" cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings
part "sim, whole" cargo test -p sim --locked
part "worldd lib" cargo test -p worldd --locked --lib
part "acts" cargo test -p worldd --locked --test acts
part "edit_served" cargo test -p worldd --locked --test edit_served
part "stage_restart" cargo test -p worldd --locked --test stage_restart
part "landing_stranger" cargo test -p worldd --locked --test landing_stranger
echo "green so far: rc $rc"
sed -i 's/self.seen.borrow_mut().entry(into).or_insert_with(look)/self.seen.borrow_mut().entry(into).insert_entry(look()).get()/' crates/sim/src/forms/amounts.rs; git diff --stat -- crates
part "looked anew (must fail)" cargo test -p sim --locked --lib -- a_choice_among_many
git checkout -q -- crates
echo "end rc $rc"
exit 0
