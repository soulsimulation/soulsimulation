#!/usr/bin/env bash
# TRIAL, never merged (#9252): deck::a_part_that_comes_back_is_held_by_its_carriers_alone, 40 times on main's walk and 40
# on the pull request's, in turn, eight at a time as in ci, the wait before Soul 1's walk from 600 to 1770 ms. Ends red
# when a walk of the 80 did not arrive, or did not run to a result. The rule, set before the run: a walk that did not arrive
# counts against the pull request's walk only if its record shows it began a way round somebody; else its code is main's.
set -uo pipefail
mkdir -p out; export OUT=$PWD/out V2=$PWD CARGO_TERM_COLOR=never L2TRACE=1 SERVED_ECHO=1
cargo test --locked --no-run -p worldd --test edit_served >out/build.log 2>&1 || { grep -E '^error' -A14 out/build.log; echo "NOT BUILT"; exit 1; }
B=$V2/$(sed -n 's#.*Executable tests/edit_served.rs (\(target/[^)]*\)).*#\1#p' out/build.log | head -1); [ -x "$B" ] || { echo "no edit_served"; exit 1; }
export B
one() { # main or new, number
  local f=$OUT/$1-$2 w=$((600 + 30 * $2)) rc=0
  (cd crates/worldd && if [ "$1" = main ]; then export L2MAIN=1; fi; L2WAIT=$w timeout 400 "$B" --exact deck::a_part_that_comes_back_is_held_by_its_carriers_alone --nocapture) >"$f.txt" 2>&1 || rc=$?
  local me round=no
  me=$(grep -a '^BODIES' "$f.txt" | sed 's/^BODIES \[\([0-9]*\),.*/\1/')
  sed -n '/^BODIES/,$p' "$f.txt" | grep -a "TRACE [0-9]* body $me " | grep -aqE 'round Some|rounded [1-9]' && round=yes
  echo "$1 $2 wait $w exit $rc round $round | $(grep -a '^WALK ENDS' "$f.txt" | cut -c1-120) | $(grep -a '^PUT ENDS' "$f.txt" | cut -c1-90) | $(grep -a '^AT ' "$f.txt" | tr '\n' ' ') | $(grep -a 'panicked at' "$f.txt" | head -1 | sed 's/.*panicked at//' | cut -c1-80)"
  gzip -f "$f.txt"
}
export -f one
nproc; date +"== built %T"
for k in $(seq 0 39); do echo "main $k"; echo "new $k"; done | xargs -P 8 -L 1 bash -c 'one "$@"' _ | tee out/lines.txt
date +"== end %T"
for v in main new; do echo "$v: $(grep -c "^$v .*WALK ENDS" out/lines.txt) walks ended, $(grep -c "^$v .*WALK ENDS kind 1" out/lines.txt) arrived, $(grep -c "^$v .*goal-unreachable" out/lines.txt) goal-unreachable; whole test green $(grep -c "^$v .*exit 0 " out/lines.txt)"; done
N=$(grep -c "^new .*WALK ENDS kind [^1]" out/lines.txt); NR=$(grep "^new .*WALK ENDS kind [^1]" out/lines.txt | grep -c "round yes"); M=$(grep -c "^main .*WALK ENDS kind [^1]" out/lines.txt)
echo "ways round begun: main $(grep -c '^main .*round yes' out/lines.txt), new $(grep -c '^new .*round yes' out/lines.txt)"
echo "VERDICT: walks that did not arrive: main $M, new $N (of them with a way round begun: $NR); runs without a result: $((80 - $(grep -c 'WALK ENDS' out/lines.txt)))"
[ "$(grep -c 'WALK ENDS kind 1' out/lines.txt)" = 80 ]
