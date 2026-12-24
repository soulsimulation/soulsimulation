set -uo pipefail
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" > /tmp/part.txt 2>&1; local c=$?
  grep -aE "^test .*FAILED|^test .*(beside|second_cup).*ok|test result|^error|^warning|^ +-->|^ +\||help:|note:|^[+-]|^Diff" /tmp/part.txt | tail -120 | cut -c1-500
  grep -aE -A5 "panicked at" /tmp/part.txt | cut -c1-900 | head -80
  [ $c = 0 ] || echo "== $n FAILED"; }
part "format" cargo fmt --all --check
part "set-downs" cargo test -p sim --locked --lib -- setdown
part "Clippy" cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings
part "served" cargo test -p worldd --locked --test edit_served -- second_cup clear_place
F=crates/sim/src/setdown/mod.rs; cp $F /tmp/mod.rs
sed -i 's/return Ok((!too_large_for_its_place/return Ok((true || !too_large_for_its_place/' $F; cmp $F /tmp/mod.rs && echo "NOT CHANGED"
part "break: no size asked (must fail)" cargo test -p sim --locked --lib -- setdown::tests::beside
cp /tmp/mod.rs $F; sed -i 's/beside_now(w, a, &what, clock)?/beside_now(w, a, \&what, at)?/' $F; cmp $F /tmp/mod.rs && echo "NOT CHANGED"
part "break: the tick's time (must fail)" cargo test -p sim --locked --lib -- setdown::tests::beside
exit 0
