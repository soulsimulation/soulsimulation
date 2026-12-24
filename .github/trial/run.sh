#!/bin/bash
# TRIAL, never merged: ten Souls carry a stool each while a creator edits twenty chairs, in a RELEASE build, on main and
# on the turn, in turn on ONE machine; with no pause between two edits, and with one of a second.
set -u
grep -m1 "model name" /proc/cpuinfo; nproc
M=8232ea8d38; [ "$PART" = pause ] && MS=1000 || MS=0
B=v2/crates/worldd/tests/edit_served/busy_edits.rs
python3 .github/trial/patch_test.py $B || exit 9
git worktree add -q /tmp/main $M || exit 9
cp $B /tmp/main/$B
python3 - <<'PZ' || exit 9
P='/tmp/main/v2/crates/worldd/tests/edit_served.rs'; s=open(P).read()
A='#[path = "edit_served/carry_blocked.rs"]\nmod carry_blocked;'
assert s.count(A)==1 and 'edit_served/busy_edits.rs' not in s
open(P,'w').write(s.replace(A,'#[path = "edit_served/busy_edits.rs"]\nmod busy_edits;\n'+A))
PZ
H=$PWD
T="cargo test -p worldd --release --test edit_served"
(cd v2 && $T --no-run) || exit 9
(cd /tmp/main/v2 && $T --no-run) || exit 9
one() { # <name> <folder> <n>
  echo "TRIAL run $1.$3 pause $MS ms $(date -u +%T) load $(cut -d' ' -f1 /proc/loadavg)"
  (cd "$2" && TRIAL_PAUSE_MS=$MS $T -- i10418_everybody --nocapture) > /tmp/said.txt 2>&1; r=$?
  grep -a "^TRIAL edits\|^test \|longest waits\|panicked\|^error\|^assertion" /tmp/said.txt | cut -c1-420
  grep -a "^TRIAL edit refused" /tmp/said.txt | cut -c1-90 | sort | uniq -c
  python3 "$H/.github/trial/tab.py"
  echo "TRIAL ended $1.$3 $(date -u +%T) result $r"
}
one main /tmp/main/v2 1
one turn "$H/v2" 1
one turn "$H/v2" 2
one main /tmp/main/v2 2
echo "TRIAL $PART done"
