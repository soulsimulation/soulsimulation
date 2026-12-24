set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE "^\[|^test .*FAILED|test result|panicked|called|the part|left:|right:|^error|^warning|^ +-->|problem|runs back|crates/|^[+-]" | tail -90 | cut -c1-900; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "stated" cargo test -p sim --locked --lib -- setdown::tests::stated
part "sim" cargo test -p sim --locked --lib --test ordinary_tops --test ordinary_consumers
part "same moment" cargo test -p worldd --locked --test acts -- same_moment --nocapture
part "worldd set-downs" cargo test -p worldd --locked --test setdown
part "acts" cargo test -p worldd --locked --test acts
part "worldd lib" cargo test -p worldd --locked --lib
part "Clippy" cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings
echo "green so far: rc $rc"
sed -i 's/&& again < SET_DOWN_AGAIN/\&\& again > SET_DOWN_AGAIN/' crates/worldd/src/answers.rs
part "without planning again (must fail)" cargo test -p worldd --locked --test acts -- same_moment --nocapture
sed -i 's/if !counted(&x.pos.x) || !counted(&x.pos.z)/if false/' crates/sim/src/setdown/mod.rs
part "height alone counted (must fail)" cargo test -p sim --locked --lib -- setdown::tests::stated
exit 0
