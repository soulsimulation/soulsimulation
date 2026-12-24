set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE "^\[|^named|^test .*FAILED|test result|panicked|called|left:|right:|one in the other|^error|^warning|^ +-->|^[0-9 ]+\|.*|= note|crates/|^[+-]" | tail -120 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "Clippy" cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings
part "same moment" cargo test -p worldd --locked --test acts -- same_moment
part "clear place" cargo test -p worldd --locked --test edit_served -- clear_place --nocapture --test-threads=1
echo "green so far: rc $rc"
sed -i 's/(spots.len() > 1).then/(spots.len() > 99).then/' crates/sim/src/forms/amounts.rs; git diff --stat -- crates
part "the first free place alone, as before (must fail)" cargo test -p worldd --locked --test edit_served -- goes_to_the_next_place --nocapture
git checkout -q -- crates
part "sim lib" cargo test -p sim --locked --lib -- forms slots edit setdown
part "acts" cargo test -p worldd --locked --test acts
part "edit_served" cargo test -p worldd --locked --test edit_served
part "worldd lib" cargo test -p worldd --locked --lib -- acts
echo "end rc $rc"
exit 0
