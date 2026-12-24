set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE "^test .*FAILED|test result|panicked|left:|right:|^error|^warning|^ +-->|^ +\||help:|note:|crates/|^[+-]|beside|\(\{|setdown\." | tail -160 | cut -c1-600; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "set-downs" cargo test -p sim --locked --lib -- setdown
[ $rc = 0 ] || [ -n "$(ls target/debug/deps/sim-* 2>/dev/null)" ] || exit 1
part "Clippy" cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings
part "served cups" cargo test -p worldd --locked --test edit_served -- second_cup
part "same moment" cargo test -p worldd --locked --test acts -- same_moment
part "sim" cargo test -p sim --locked --lib
sed -i 's/let beside = a.anchor.filter(|_| held \&\& by_a_thing(a.word));/let beside = a.anchor.filter(|_| false \&\& held \&\& by_a_thing(a.word));/' crates/sim/src/setdown/mod.rs; git diff --stat -- crates
part "as before (must fail)" cargo test -p sim --locked --lib -- setdown::tests::beside
part "as before, served (must fail)" cargo test -p worldd --locked --test edit_served -- second_cup
echo "rc $rc (the last two must fail)"; exit 0
