#!/bin/bash
# TRIAL, never merged: is an act with no steps that moves a solid thing told its time is up, on main and on the turn?
set -u
H=$PWD
git worktree add -q /tmp/main 8232ea8d38 || exit 9
for t in "$H" /tmp/main; do
  cp "$H/.github/trial/counts.rs" "$t/v2/crates/worldd/tests/acts/counts.rs"
  T="$t" python3 - <<'PZ' || exit 9
import os
P=os.environ['T']+'/v2/crates/worldd/tests/acts/place_on_another.rs'; s=open(P).read()
A='use super::*;\n'
assert 'mod counts' not in s
open(P,'w').write(s.replace(A,A+'\n#[path = "counts.rs"]\nmod counts;\n',1))
PZ
done
for n in main turn; do
  [ $n = main ] && D=/tmp/main || D="$H"
  cd "$D/v2"; echo "TRIAL $n $(git rev-parse --short HEAD)"
  for k in 1 2; do cargo test -p worldd --test acts -- i10484_two_who --nocapture > /tmp/said.txt 2>&1; r=$?
    grep -a "^#10484\|^test \|^error" /tmp/said.txt | cut -c1-400 | sed 's/^/TRIAL   /'; echo "TRIAL $n $k result $r"; done
done
