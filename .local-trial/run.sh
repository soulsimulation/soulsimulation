set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE -A2 "^test .*FAILED|test result|panicked|called|left:|right:|stopped|^error|^warning|^ +-->|^[0-9 ]+\|.*|= note|= help|crates/|^[+-]" | tail -200 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "same moment" cargo test -p worldd --locked --test acts -- same_moment
part "acts" cargo test -p worldd --locked --test acts
part "Clippy" cargo clippy -p worldd --all-targets --locked -- -D warnings
part "setdown served" cargo test -p worldd --locked --test setdown
echo "green so far: rc $rc"
exit 0
