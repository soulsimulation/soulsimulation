#!/bin/bash
# TRIAL, never merged: main, five and ten maps, in turn on ONE machine.
set -u
grep -m1 "model name" /proc/cpuinfo; nproc
cd v2
M=8232ea8d38
python3 - <<'PZ' || exit 9
p='crates/worldd/tests/edit_served/busy_edits.rs'; s=open(p).read()
for a,b in [('for _ in 0..50 {','for _ in 0..20 {'),('std::thread::sleep(Duration::from_secs(30));','std::thread::sleep(Duration::from_secs(60));')]:
    assert s.count(a)==1,a; s=s.replace(a,b)
open(p,'w').write(s)
PZ
python3 ../.github/trial/instrument.py || exit 9
(cd .. && git worktree add -q /tmp/main "$M") || exit 9
cp crates/worldd/tests/edit_served/busy_edits.rs /tmp/main/v2/crates/worldd/tests/edit_served/busy_edits.rs
python3 - <<'PZ' || exit 9
P='/tmp/main/v2/crates/worldd/tests/edit_served.rs'; s=open(P).read()
A='#[path = "edit_served/carry_blocked.rs"]\nmod carry_blocked;'
if 'edit_served/busy_edits.rs' not in s:
    assert s.count(A)==1
    open(P,'w').write(s.replace(A,'#[path = "edit_served/busy_edits.rs"]\nmod busy_edits;\n'+A))
PZ
HERE=$PWD
T="cargo test -p worldd --release --test edit_served"
$T --no-run || exit 9
(cd /tmp/main/v2 && $T --no-run) || exit 9
a=0
one() { # <name> <folder> <most>
  rm -f /tmp/arm.txt /tmp/line.txt; echo "TRIAL run $1 $(date -u +%T) load $(cut -d' ' -f1 /proc/loadavg)"
  (cd "$2" && TRIAL_MOST=$3 $T -- i10384_how_often --ignored --nocapture 2>&1) | python3 -u "$HERE/../.github/trial/stamp.py" | grep -a "#10384\|^test \|panicked\|^error"; [ ${PIPESTATUS[0]} = 0 ] || a=1
  [ -e /tmp/line.txt ] && python3 "$HERE/../.github/trial/times.py"
  echo "TRIAL ended $1 most $(cat /tmp/arm.txt 2>/dev/null) result $a"
}
one main.1 /tmp/main/v2 0
one ten.1 . 10
one five.1 . 5
one five.2 . 5
one ten.2 . 10
one main.2 /tmp/main/v2 0
echo "TRIAL $PART result $a"; [ $a = 0 ]
