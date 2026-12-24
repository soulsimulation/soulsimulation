#!/bin/bash
# TRIAL, never merged: main and the boats' change alone, in turn on ONE machine; the fault without any count.
set -u
grep -m1 "model name" /proc/cpuinfo; nproc
cd v2
M=8232ea8d38; B=686c61f2500b202d975aad109077f121322dd7ce
if [ "$PART" = proof ]; then
  (cd .. && git worktree add -q /tmp/main "$M") || exit 9
  cp crates/worldd/tests/edit_served/busy_edits.rs /tmp/main/v2/crates/worldd/tests/edit_served/
  cp crates/worldd/tests/acts/same_moment.rs /tmp/main/v2/crates/worldd/tests/acts/
  sed -i 's/^\(#\[path = "edit_served\/carry_blocked.rs"\]\)$/#[path = "edit_served\/busy_edits.rs"]\nmod busy_edits;\n\1/' /tmp/main/v2/crates/worldd/tests/edit_served.rs
  grep -c "mod busy_edits" /tmp/main/v2/crates/worldd/tests/edit_served.rs
  for t in "$PWD" /tmp/main/v2; do cd "$t"; n=$([ "$t" = /tmp/main/v2 ] && echo main || echo turn)
    cargo test -p worldd --test acts -- i10418_two --nocapture 2>&1 | grep -a "^test \|^\[ended\]\|panicked\|left:\|right:\|^error"; echo "TRIAL $n two at once: ${PIPESTATUS[0]}"
    for k in 1 2 3; do cargo test -p worldd --test edit_served -- i10418_everybody --nocapture 2>&1 | grep -a "kind: 2\|^test \|panicked\|edits and undos in\|^error" | cut -c1-700; echo "TRIAL $n everybody $k: ${PIPESTATUS[0]}"; done
  done; exit 0
fi
python3 - <<'PZ' || exit 9
p='crates/worldd/tests/edit_served/busy_edits.rs'; s=open(p).read()
for a,b in [('for _ in 0..50 {','for _ in 0..20 {'),('std::thread::sleep(Duration::from_secs(30));','std::thread::sleep(Duration::from_secs(60));')]:
    assert s.count(a)==1,a; s=s.replace(a,b)
open(p,'w').write(s)
PZ
(cd .. && git worktree add -q /tmp/boats "$B") || exit 9
cp crates/worldd/tests/edit_served/busy_edits.rs /tmp/boats/v2/crates/worldd/tests/edit_served/busy_edits.rs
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
(cd /tmp/boats/v2 && $T --no-run) || exit 9
(cd /tmp/main/v2 && $T --no-run) || exit 9
a=0
one() { # <name> <folder> <most>
  rm -f /tmp/arm.txt /tmp/line.txt; echo "TRIAL run $1 $(date -u +%T) load $(cut -d' ' -f1 /proc/loadavg)"
  (cd "$2" && TRIAL_MOST=$3 $T -- i10384_how_often --ignored --nocapture 2>&1) | python3 -u "$HERE/../.github/trial/stamp.py" | grep -a "#10384\|^test \|panicked\|^error"; [ ${PIPESTATUS[0]} = 0 ] || a=1
  [ -e /tmp/line.txt ] && python3 "$HERE/../.github/trial/times.py"
  echo "TRIAL ended $1 most $(cat /tmp/arm.txt 2>/dev/null) result $a"
}
one main.1 /tmp/main/v2 0
one boats.1 /tmp/boats/v2 0
one boats.2 /tmp/boats/v2 0
one main.2 /tmp/main/v2 0
echo "TRIAL $PART result $a"; [ $a = 0 ]
