set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE -A2 "^test .*FAILED|test result|panicked|called|left:|right:|stopped|does not start|no kind here|numbers;|were laid|attempt to|^error|^warning|^ +-->|^[0-9 ]+\|.*|= note|= help|crates/|^[+-]" | tail -200 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "floors and geometry" cargo test -p worldd --locked --test god_kind_floors --test creator_geometry --test resting_slots --test defined_activity
part "limits" cargo test -p worldd --locked --test acts -- entry_limits
part "replica kinds" cargo test -p replica --locked --lib -- kinds unnamed
part "Clippy" cargo clippy -p replica -p worldd --all-targets --locked -- -D warnings
echo "end rc $rc"
exit 0
