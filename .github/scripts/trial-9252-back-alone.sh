#!/usr/bin/env bash
# TRIAL, never merged (#9252). On main's walk (L2MAIN) and on the pull request's, eight at a time:
# 1. deck::a_part_that_comes_back_is_held_by_its_carriers_alone in its mended form, 4 times each. Red unless all 8 pass.
# 2. l2_probe, the same scene with Soul 1 setting out 0 to 44 ticks after the put, and the carrier by the bay sent 0, 3
#    or 20 mm off the line. Read, not judged by its colour.
# The rule for 2, set before the run: something in the world is worse with the pull request's walk if Soul 1's walk there
# does not arrive or stands for more than 3 s where main's does not, or if the 2x4 goes up at another time after the put
# although the carriers stand at the same places. If only their places differ, it is the test's timing.
set -uo pipefail
mkdir -p out; export OUT=$PWD/out V2=$PWD CARGO_TERM_COLOR=never L2TRACE=1 SERVED_ECHO=1
cargo test --locked --no-run -p worldd --test edit_served >out/build.log 2>&1 || { grep -E '^error' -A14 out/build.log; echo "NOT BUILT"; exit 1; }
B=$V2/$(sed -n 's#.*Executable tests/edit_served.rs (\(target/[^)]*\)).*#\1#p' out/build.log | head -1); [ -x "$B" ] || { echo "no edit_served"; exit 1; }
export B
one() { # main or new, test, late, skew, number
  local f=$OUT/$1-$2-late$3-skew$4-$5 rc=0 t=deck::l2_probe
  [ "$2" = mended ] && t=deck::a_part_that_comes_back_is_held_by_its_carriers_alone
  (cd crates/worldd && if [ "$1" = main ]; then export L2MAIN=1; fi; L2LATE=$3 L2SKEW=$4 timeout 400 "$B" --exact $t --nocapture) >"$f.txt" 2>&1 || rc=$?
  echo "$1 $2 late $3 skew $4 #$5 exit $rc | $(grep -aE '^(PLACES put|BODIES|WALK ENDS|PUT ENDS|CARRIED)' "$f.txt" | sed 's/part.way-blocked//' | cut -c1-110 | tr '\n' '|') $(grep -a -A1 'panicked at' "$f.txt" | tail -1 | cut -c1-110)"
  gzip -f "$f.txt"
}
export -f one
nproc; date +"== built %T"
{ for n in 1 2 3 4; do echo "main mended 0 0 $n"; echo "new mended 0 0 $n"; done
  for k in 0 3 20; do for l in 0 4 8 12 16 20 24 28 32 36 40 44; do echo "main probe $l $k 1"; echo "new probe $l $k 1"; done; done
} | xargs -P 8 -L 1 bash -c 'one "$@"' _ | tee out/lines.txt
date +"== end %T"
for v in main new; do echo "$v: mended green $(grep -c "^$v mended .*exit 0 " out/lines.txt) of 4; probe green $(grep -c "^$v probe .*exit 0 " out/lines.txt) of 36"; done
G=$(grep -c "mended .*exit 0 " out/lines.txt); echo "VERDICT: the mended test green $G of 8"
[ "$G" = 8 ]
