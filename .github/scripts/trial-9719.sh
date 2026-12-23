#!/usr/bin/env bash
# TRIAL, never merged (#9719): the part cut off over a beam by a restart, with every place looked at and why it is
# refused, for main's walk (L2V=0, the part straight) and the first form of #9252's (L2V=7, the part 0.8 degrees askew).
set -uo pipefail
mkdir -p out
binary() { cargo test -p worldd --locked --no-run --test "$1" 2>&1 | tee "out/build-$1.log" | grep -E '^error|^ +-->' ; sed -n "s#.*tests/$1.rs (\(.*\))#\1#p" "out/build-$1.log"; }
D=$PWD/$(binary edit_served | tail -1); echo "binary $D"
T=deck::a_part_cut_off_half_over_a_beam_by_a_restart_does_not_rest_on_that_beam_alone
for v in 0 7; do for i in 1 2; do (
  if (cd crates/worldd; L2W=1 L2V=$v SERVED_ECHO=1 timeout 400 "$D" --exact "$T" --nocapture) >"out/form-$v-$i.log" 2>&1; then e=ok; else e=FAILED; fi
  echo "RESULT form $v run $i: $e" ) & done; done; wait
for v in 0 7; do echo "== form $v"; grep -a "L2W" "out/form-$v-1.log" | cut -c1-420 | head -400; done
