set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE "^\[|^named|^test .*FAILED|test result|panicked|called|left:|right:|one in the other|Vec3 \{|reads among|lie there|choices|clear of|^error|^warning|^ +-->|^[0-9 ]+\|.*|= note|crates/|^[+-]" | tail -120 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "Clippy" cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings
part "same moment" cargo test -p worldd --locked --test acts -- same_moment --nocapture --test-threads=1
part "acts" cargo test -p worldd --locked --test acts
part "sim set-down" cargo test -p sim --locked --lib -- setdown
echo "green so far: rc $rc"
git checkout -q -- crates
sed -i 's/false => self.landing(),/false => Vec::new(),/' crates/worldd/src/answers.rs; git diff --stat -- crates
part "what waits not counted (must fail)" cargo test -p worldd --locked --test acts -- in_the_tick_in_which --nocapture
git checkout -q -- crates
part "release build of the act tests" cargo test -p worldd --release --locked --test acts --no-run
echo "end rc $rc"
exit 0
