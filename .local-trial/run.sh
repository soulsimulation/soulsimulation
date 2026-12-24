set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE -A2 "^test .*FAILED|test result|panicked|called|left:|right:|stopped|does not start|no kind here|numbers;|were laid|attempt to|^error|^warning|^ +-->|^[0-9 ]+\|.*|= note|= help|crates/|^[+-]" | tail -200 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "Clippy" cargo clippy -p replica -p sim -p worldd --all-targets --locked -- -D warnings
part "replica kinds" cargo test -p replica --locked --lib -- kinds unnamed --nocapture
part "limits, with the limits" cargo test -p worldd --locked --test acts -- entry_limits
echo "green so far: rc $rc"
sed -i 's/^    within_most(&mut entry);$/    let _ = \&mut entry;/' crates/replica/src/kinds/defined.rs; git diff --stat -- crates
part "an old one read as it is (must fail)" cargo test -p replica --locked --lib -- a_records_kind a_new_definitions a_things_own
git checkout -q -- crates
sed -i 's/^const NUMBERED: \[&str; 2\] = .*/const NUMBERED: [\&str; 2] = ["", ""];/' crates/replica/src/kinds/defined.rs; git diff --stat -- crates
part "numbers read as amounts (must fail)" cargo test -p replica --locked --lib -- a_stored_records_fields
git checkout -q -- crates
sed -i 's/^const NUMBERED: \[&str; 2\] = .*/const NUMBERED: [\&str; 2] = ["state", ""];/' crates/replica/src/kinds/defined.rs; git diff --stat -- crates
part "a link's number read as an amount (must fail)" cargo test -p replica --locked --lib -- a_stored_records_fields
git checkout -q -- crates
echo "end rc $rc"
exit 0
