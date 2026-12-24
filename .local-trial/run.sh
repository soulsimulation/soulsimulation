set -uo pipefail
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" > /tmp/part.txt 2>&1; local c=$?
  grep -aE "^test .*FAILED|^test .*(private|full_hand).*ok|test result|^error|^warning|^ +-->|^ +\||help:|note:|^private-put|^\[ended\] place" /tmp/part.txt | tail -120 | cut -c1-500
  grep -aE -A5 "panicked at" /tmp/part.txt | cut -c1-900 | head -60
  [ $c = 0 ] || echo "== $n FAILED"; }
echo "== format"; cargo fmt --all; git diff -- crates | cat; echo "== format end"
part "check" cargo check -p replica -p sim -p worldd --all-targets --locked
grep -q "^error" /tmp/part.txt && exit 1
part "set-downs" cargo test -p sim --locked --lib -- setdown
rustup target add wasm32-unknown-unknown > /dev/null 2>&1; part "bridge" cargo clippy -p replica --target wasm32-unknown-unknown --locked -- -D warnings
part "who may" cargo test -p replica --locked --lib -- who_may
part "same moment" cargo test -p worldd --locked --test acts -- same_moment setdown set_down place_on --nocapture
part "served" cargo test -p worldd --locked --test edit_served -- second_cup clear_place named_things --nocapture
part "Clippy" cargo clippy -p replica -p sim -p worldd --all-targets --locked -- -D warnings
brk() { local n=$1 f=$2 a=$3 b=$4; shift 4; cp $f /tmp/keep.rs; A="$a" B="$b" perl -0pi -e 's/\Q$ENV{A}\E/$ENV{B}/' $f; cmp -s $f /tmp/keep.rs && echo "NOT CHANGED"; part "break: $n (must fail)" "$@"; cp /tmp/keep.rs $f; touch $f; }
S=(cargo test -p worldd --locked --test edit_served -- a_set_down_on_a_private_thing)
M=(cargo test -p worldd --locked --test acts -- a_table_made_private)
brk "on a private thing" crates/sim/src/setdown/mod.rs "not_ones_to_use(w, a) {" "not_ones_to_use(w, a).filter(|_| false) {" cargo test -p sim --locked --lib -- on_a_thing_that_is_private
brk "asked again as it lands" crates/worldd/src/answers.rs "|| crate::setdown::shut(self.replica.tree(), c, puts)" "|| false" "${M[@]}"
(crates=1; part "all of sim" cargo test -p sim --locked --lib)
exit 0
