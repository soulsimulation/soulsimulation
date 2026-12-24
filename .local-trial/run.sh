set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE "^\[|^named|^test .*FAILED|test result|panicked|called|left:|right:|one in the other|Vec3 \{|reads among|lie there|choices|clear of|^error|^warning|^ +-->|^[0-9 ]+\|.*|= note|crates/|^[+-]" | tail -120 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "release build of the act tests" cargo test -p worldd --release --locked --test acts --no-run
part "release build of every worldd test" cargo test -p worldd --release --locked --no-run
part "same moment, debug" cargo test -p worldd --locked --test acts -- same_moment
echo "end rc $rc"
exit $rc
