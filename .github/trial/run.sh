#!/bin/bash
# TRIAL, never merged: ten Souls carry a stool each while a creator edits twenty chairs, in a RELEASE build, on 0.197
# and on the 0.198 prepared, in turn on ONE machine; with no pause between two edits, and with one of a second.
set -u
grep -m1 "model name" /proc/cpuinfo; nproc
R=9dacf0f4d6d1089f28a3353cbaa8642e0d33f4ac; O=$(git rev-parse 'v0.197^{commit}') || exit 9; echo "TRIAL 197 is $O, 198 is $R"; [ "$PART" = pause ] && MS=1000 || MS=0
B=v2/crates/worldd/tests/edit_served/busy_edits.rs
python3 .github/trial/patch_test.py $B || exit 9
for w in "$O 197" "$R 198"; do set -- $w; git worktree add -q /tmp/$2 "$1" || exit 9; cp $B /tmp/$2/$B; done
python3 - <<'PZ' || exit 9
for n in ('197','198'):
    P=f'/tmp/{n}/v2/crates/worldd/tests/edit_served.rs'; s=open(P).read()
    A='#[path = "edit_served/carry_blocked.rs"]\nmod carry_blocked;'
    assert s.count(A)==1 and 'edit_served/busy_edits.rs' not in s
    open(P,'w').write(s.replace(A,'#[path = "edit_served/busy_edits.rs"]\nmod busy_edits;\n'+A))
PZ
H=$PWD
T="cargo test -p worldd --release --test edit_served"
for n in 197 198; do (cd /tmp/$n/v2 && $T --no-run) || exit 9; done
one() { # <name> <folder> <n>
  echo "TRIAL run $1.$3 pause $MS ms $(date -u +%T) load $(cut -d' ' -f1 /proc/loadavg)"
  (cd "$2" && TRIAL_PAUSE_MS=$MS $T -- i10418_everybody --nocapture) > /tmp/said.txt 2>&1; r=$?
  grep -a "^TRIAL edits\|^test \|longest waits\|panicked\|^error\|^assertion" /tmp/said.txt | cut -c1-420
  grep -a "^TRIAL edit refused" /tmp/said.txt | cut -c1-90 | sort | uniq -c
  python3 "$H/.github/trial/tab.py"
  echo "TRIAL ended $1.$3 $(date -u +%T) result $r"
}
one 197 /tmp/197/v2 1
one 198 /tmp/198/v2 1
one 198 /tmp/198/v2 2
one 197 /tmp/197/v2 2
echo "TRIAL $PART done"
