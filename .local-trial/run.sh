set -uo pipefail
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" > /tmp/part.txt 2>&1; local c=$?
  grep -aE "^test .*FAILED|^test .*.*ok|test result|^error|^warning|^ +-->|^ +\||help:|note:" /tmp/part.txt | tail -120 | cut -c1-500
  grep -aE "^(carry:|part:)" /tmp/part.txt | cut -c1-420 | head -40
  grep -aE -A5 "panicked at" /tmp/part.txt | cut -c1-900 | head -60
  [ $c = 0 ] || echo "== $n FAILED"; }
echo "== format"; cargo fmt --all; git diff -- crates | cat; echo "== format end"
N() { cargo test -p worldd --locked --test edit_served -- "$@"; }
A() { cargo test -p worldd --locked --test acts -- "$@"; }
part "Clippy" cargo clippy -p replica -p worldd -p sim --all-targets --locked -- -D warnings
part "forms" cargo test -p sim --locked --lib -- forms::
part "served" N named_things crew_marks a_frame_is_raised_into_its_bays_upright_slot
brk() { local n=$1 f=$2 a=$3 b=$4; shift 4; cp $f /tmp/keep.rs; A="$a" B="$b" perl -0pi -e 's/\Q$ENV{A}\E/$ENV{B}/' $f; cmp -s $f /tmp/keep.rs && echo "NOT CHANGED"; part "break: $n (must fail)" "$@"; cp /tmp/keep.rs $f; touch $f; }
F=crates/sim/src/forms/mod.rs; W=crates/worldd/src/answers.rs
brk "the own thing as it lands" $F "let (own, leave) = (!fr.noted.lets_go, fr.noted.leave);" "let (own, leave) = (false, fr.noted.leave);" N made_private_before_the_act_lands
brk "a leave, in the runner" $F "&& !lets_go(tree, node, body, entry, form)" "" N a_leave_is_taken
brk "a leave, at the intake" $W "taken => !self.lets_go(&intent, taken)," "_ => true," N a_leave_is_taken
brk "the prepared lift" $W "find_map(|m| self.private_prepared(m))" "find_map(|m| self.private_prepared(m).filter(|_| false))" A a_load_made_private
exit 0
