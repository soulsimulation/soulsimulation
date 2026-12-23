#!/usr/bin/env bash
# TRIAL, never merged (#9252): two restart tests again and again with the first form of the walk (L2V=7), as the trial
# of #9719 runs main's and the final form; then what a tick costs with 300 walkers, main's walk beside both forms.
set -uo pipefail
mkdir -p out
binary() { cargo test -p worldd --locked --no-run --test "$1" 2>&1 | tee "out/build-$1.log" | grep -E '^error|^ +-->' ; sed -n "s#.*tests/$1.rs (\(.*\))#\1#p" "out/build-$1.log"; }
arm() { # name, form, binary, test, seconds, side by side
  local o=$PWD/out/$1 end=$((SECONDS + $5)) b=$PWD/$3 i
  mkdir -p "$o"
  for i in $(seq "$6"); do (
    n=0; while [ $SECONDS -lt $end ]; do n=$((n + 1)); s=$SECONDS
      if (cd crates/worldd; L2V=$2 SERVED_ECHO=1 timeout 400 "$b" --exact "$4" --nocapture) >"$o/$i-$n.log" 2>&1; then e=ok; else e=FAILED; fi
      echo "$e $((SECONDS - s))" >"$o/$i-$n.end"
      [ $e = ok ] && [ $n -gt 1 ] && rm "$o/$i-$n.log"
    done ) & done; wait
  echo "RESULT $1: failed $(cat "$o"/*.end | grep -c FAILED) of $(cat "$o"/*.end | wc -l); seconds $(cut -d' ' -f2 "$o"/*.end | sort -n | uniq -c | awk '{printf "%sx%s ", $2, $1}')"
}
D=$(binary edit_served | tail -1); S=$(binary landing_stranger | tail -1); echo "binaries $D $S"
arm deck-first-form 7 "$D" deck::a_part_cut_off_half_over_a_beam_by_a_restart_does_not_rest_on_that_beam_alone 1200 6
T=$("$S" --list 2>/dev/null | sed -n 's/^\(.*i9586_a_load_both_holders_wait_to_leave_comes_down_after_a_restart_too\): test$/\1/p')
for v in 7 4 0; do arm "i9586-form-$v" $v "$S" "$T" 120 12; done
(cd .. && node v2/tools/import-eden/export/export.ts --map content/worlds/eden/map.json | tail -1)
cargo build --release --locked -q -p bench --bin walkers 2>&1 | tail -5
for k in 1 2; do for v in 0 7 4; do for a in uniform event; do
  L2V=$v target/release/walkers ../.local/import-eden/eden-2026.facts.json $a 1 300 60 >"out/w300-$a-$v-$k.txt" 2>&1; echo "done $a $v $k: $?"
done; done; done
grep -a "tick" out/w300-*.txt | cut -c1-260
