#!/usr/bin/env bash
# TRIAL, never merged (#9719): the part of the deck test cut off by a restart at other points on its way in, on main's
# own code; then with the 0.8 degrees set by hand. What its crew may still do is asked where it stays up.
set -uo pipefail
mkdir -p out
binary() { cargo test -p worldd --locked --no-run --test "$1" 2>&1 | tee "out/build-$1.log" | grep -E '^error|^ +-->' ; sed -n "s#.*tests/$1.rs (\(.*\))#\1#p" "out/build-$1.log"; }
D=$PWD/$(binary edit_served | tail -1); echo "binary $D"
T=deck::a_part_cut_off_half_over_a_beam_by_a_restart_does_not_rest_on_that_beam_alone
one() { # stop skew
  local f="out/stop-$1-skew-$2.log"
  if (cd crates/worldd; L2W=1 L2WAIT=30 L2STOP=$1 L2SKEW=$2 SERVED_ECHO=1 timeout 400 "$D" --exact "$T" --nocapture) >"$f" 2>&1; then e=ok; else e=FAILED; fi
  echo "RESULT stop $1 skew $2: $e; $(grep -a 'L2 DOWN\|L2 HELD' "$f" | cut -c1-230 | head -1)"
}
export -f one; export D T
for k in 30 -30; do for s in 1000 960 820; do echo "$s $k"; done; done > out/list
for s in 1000 980 960 940 920 900 880 860 840 820 800 780 760 740 720 700 600; do echo "$s 0"; done >> out/list
xargs -P 5 -L 1 bash -c 'one $0 $1' < out/list
for s in 960 820; do echo "== asked at $s"; grep -a "^L2 " out/stop-$s-skew-0.log | cut -c1-700; done
