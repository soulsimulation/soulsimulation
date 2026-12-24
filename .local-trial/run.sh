set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE "^\[|^named|^test .*FAILED|test result|panicked|called|left:|right:|one in the other|Vec3 \{|reads among|lie there|choices|clear of|^error|^warning|^ +-->|^[0-9 ]+\|.*|= note|crates/|^[+-]" | tail -120 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "Clippy" cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings
part "clear place" cargo test -p worldd --locked --test edit_served -- clear_place --nocapture --test-threads=1
part "choice" cargo test -p sim --locked --lib -- setdown::tests::choice --nocapture
echo "green so far: rc $rc"
sed -i 's/let free = |at: Vec3| loose\.met(at, turn, &|_| true)\.is_none();/let free = |at: Vec3| { let _ = \&loose; loose_on(view, rules, what, into).met(at, turn, \&|_| true).is_none() };/' crates/sim/src/forms/amounts.rs; git diff --stat -- crates
part "looked for at each place (must fail)" cargo test -p sim --locked --lib -- setdown::tests::choice
git checkout -q -- crates
sed -i 's/loose\.met(at, turn, &|_| true)/loose.met(at, turn, \&|id| view.field(id, replica::who_may::F_ACCESS) != Some(Value::Uint(2)))/' crates/sim/src/forms/amounts.rs; git diff --stat -- crates
part "a private one is not counted (must fail)" cargo test -p worldd --locked --test edit_served -- goes_to_the_next_place --nocapture
git checkout -q -- crates
part "sim lib" cargo test -p sim --locked --lib -- forms slots edit setdown
part "acts" cargo test -p worldd --locked --test acts
part "worldd lib" cargo test -p worldd --locked --lib -- acts
echo "end rc $rc"
exit 0
