set -uo pipefail
rc=0; ALL=1; cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" > /tmp/part.txt 2>&1; local c=$?
  grep -aE "^test .*FAILED|^test .*(beside|second_cup|clear_place|same_moment).*ok|test result|^error|^warning|^ +-->|^ +\||help:|note:|^[+-]|^Diff" /tmp/part.txt | tail -120 | cut -c1-500
  grep -aE -A5 "panicked at" /tmp/part.txt | cut -c1-900 | head -80
  [ $c = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "set-downs" cargo test -p sim --locked --lib -- setdown
part "Clippy" cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings
part "served cups" cargo test -p worldd --locked --test edit_served -- second_cup
part "served places" cargo test -p worldd --locked --test edit_served -- clear_place
part "same moment" cargo test -p worldd --locked --test acts -- same_moment
[ -z "${ALL:-}" ] || { part "sim" cargo test -p sim --locked --lib; part "acts" cargo test -p worldd --locked --test acts; part "edit_served" cargo test -p worldd --locked --test edit_served; part "worldd lib" cargo test -p worldd --locked --lib; }
echo "rc $rc"
sed -i 's/let beside = a.anchor.filter(|_| held \&\& by_a_thing(a.word));/let beside = a.anchor.filter(|_| false \&\& held \&\& by_a_thing(a.word));/' crates/sim/src/setdown/mod.rs; git diff --stat -- crates
part "as before (must fail)" cargo test -p sim --locked --lib -- setdown::tests::beside
part "as before, served (must fail)" cargo test -p worldd --locked --test edit_served -- second_cup
exit 0
