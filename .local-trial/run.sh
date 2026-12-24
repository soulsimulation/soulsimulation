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
part "who may" cargo test -p replica --locked --lib -- who_may
part "served" N named_things crew_marks a_frame_is_raised_into_its_bays_upright_slot
part "acts" cargo test -p worldd --locked --test acts
brk() { local n=$1 f=$2 a=$3 b=$4; shift 4; cp $f /tmp/keep.rs; A="$a" B="$b" perl -0pi -e 's/\Q$ENV{A}\E/$ENV{B}/' $f; cmp -s $f /tmp/keep.rs && echo "NOT CHANGED"; part "break: $n (must fail)" "$@"; cp /tmp/keep.rs $f; touch $f; }
F=crates/sim/src/forms/mod.rs
brk "whose the place is, before the body is in it" $F ".or_else(whose)" ".or_else(|| whose().filter(|_| false))" N a_place_made_private
brk "the place of another thing" $F "[fr.node, to.0]" "[fr.node, fr.node]" N a_place_made_private
brk "a role at a thing in the hand" $F "            return true;
        }
    }
    let up" "        }
        return effects.is_some_and(|all| !all.is_empty() && all.iter().all(moves));
    }
    let up" cargo test -p sim --locked --lib -- forms::who_tests
exit 0
