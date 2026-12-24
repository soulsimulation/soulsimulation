set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE "^test .*FAILED|^test .*(sized|second_cup)|test result|panicked|Got|left:|right:|^error|^warning|^ +-->|refus" | tail -60 | cut -c1-900; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "second_cup" cargo test -p worldd --locked --test edit_served -- --test-threads=2 second_cup clear_place
part "Clippy" cargo clippy -p replica -p sim -p worldd --all-targets --locked -- -D warnings
exit $rc
