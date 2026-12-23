set -uo pipefail
cd v2; rc=0
export RUST_TEST_THREADS=8
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -E "^test .*(FAILED|failed)|test result|panicked|left:|right:|^error|^ +-->|^    [a-z_:]+$" | tail -60 | cut -c1-300; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "edit_served, whole" cargo test -p worldd --locked --test edit_served
part "worldd's own tests" cargo test -p worldd --locked --lib
part "acts and set-downs" cargo test -p worldd --locked --test acts --test setdown
date -u +%T
exit $rc
