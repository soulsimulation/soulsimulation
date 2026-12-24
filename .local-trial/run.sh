set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE "^test .*FAILED|test result|panicked|called|the part|left:|right:|^error|^warning|^ +-->|problem|refus|crates/|^[+-]" | tail -90 | cut -c1-900; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "stated" cargo test -p sim --locked --lib -- setdown::tests::stated
part "replica" cargo test -p replica --locked --lib
part "sim" cargo test -p sim --locked --lib --test ordinary_tops --test ordinary_consumers
part "Clippy" cargo clippy -p sim -p replica --all-targets --locked -- -D warnings
part "worldd set-downs" cargo test -p worldd --locked --test setdown
exit $rc
