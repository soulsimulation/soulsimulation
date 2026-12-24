set -uo pipefail
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" > /tmp/part.txt 2>&1; local c=$?
  grep -aE "^test .*FAILED|^test .*crew_marks.*ok|test result|^error|^warning|^ +-->|^ +\||help:|note:" /tmp/part.txt | tail -120 | cut -c1-500
  grep -aE "^(carry:|part:)" /tmp/part.txt | cut -c1-420 | head -40
  grep -aE -A5 "panicked at" /tmp/part.txt | cut -c1-900 | head -60
  [ $c = 0 ] || echo "== $n FAILED"; }
echo "== format"; cargo fmt --all; git diff -- crates | cat; echo "== format end"
part "check" cargo check -p worldd --all-targets --locked
grep -q "^error" /tmp/part.txt && exit 1
T=(cargo test -p worldd --locked --test edit_served -- crew_marks --nocapture)
part "crew" "${T[@]}"
part "Clippy" cargo clippy -p worldd --all-targets --locked -- -D warnings
part "names" cargo test -p worldd --locked --lib -- engine::named
part "acts" cargo test -p worldd --locked --test acts
brk() { local n=$1 f=$2 a=$3 b=$4; shift 4; cp $f /tmp/keep.rs; A="$a" B="$b" perl -0pi -e 's/\Q$ENV{A}\E/$ENV{B}/' $f; cmp -s $f /tmp/keep.rs && echo "NOT CHANGED"; part "break: $n (must fail)" "$@"; cp /tmp/keep.rs $f; touch $f; }
F=crates/worldd/src/answers.rs
brk "a crew lets down what it holds" $F "let (mut names, aimed) = a.named(held.as_deref(), held.is_some());" "let (mut names, _) = a.named(held.as_deref(), held.is_some()); let aimed = a.target;" "${T[@]}"
brk "the owner in the crew" $F "e.souls_in(crew)" "{ let _ = crew; Vec::new() }" "${T[@]}"
brk "what the step names" $F "if !(lets_down || uses) {" "if !lets_down {" "${T[@]}"
part "served crews" cargo test -p worldd --locked --test edit_served
exit 0
