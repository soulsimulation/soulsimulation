#!/bin/bash
# TRIAL, never merged: a boat boarded where an edit or an undo leaves it, with and without the mend; style; the cost.
cd v2
f=0
case "$PART" in
  style) cargo fmt --all -- --check | head -400; f=${PIPESTATUS[0]}; cargo clippy -p worldd -p sim --all-targets -- -D warnings; a=$? ;;
  before) git checkout 42cd9f7d7f2 -- crates/worldd/src crates/sim/src || git checkout 42cd9f7d7f -- crates/worldd/src crates/sim/src
    git diff --cached --stat
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10384 --nocapture --test-threads=2; a=$? ;;
  nofollow) python3 - <<'PY'
P='crates/worldd/src/edit_places.rs'; s=open(P).read()
A='            if *reach > 0\n                && let Some(was) = filed\n'
assert s.count(A)==1
open(P,'w').write(s.replace(A,'            if *reach > i64::MAX - 1\n                && let Some(was) = filed\n'))
PY
    git diff --stat; git diff --quiet && exit 9
    cargo test -p worldd --lib --locked -- i10384 --nocapture; cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10384 --nocapture --test-threads=2; a=$? ;;
  busy|busyb) cargo test -p worldd --release --test edit_served --locked -- i10384_how_often --ignored --nocapture; a=$? ;;
  busy197|busymain) cp crates/worldd/tests/edit_served/busy_edits.rs /tmp/b.rs
    if [ "$PART" = busy197 ]; then T=v0.197; git fetch -q --depth 1 origin tag v0.197; else T=$(git rev-parse 9fd21419bd) || { git fetch -q origin main; T=$(git rev-parse 9fd21419bd); }; fi
    (cd .. && git checkout "$T" -- v2 content) && cp /tmp/b.rs crates/worldd/tests/edit_served/busy_edits.rs
    python3 - <<'PY'
P='crates/worldd/tests/edit_served.rs'; s=open(P).read()
A='#[path = "edit_served/carry_blocked.rs"]\nmod carry_blocked;'
if 'edit_served/busy_edits.rs' not in s:
    assert s.count(A)==1
    open(P,'w').write(s.replace(A,'#[path = "edit_served/busy_edits.rs"]\nmod busy_edits;\n'+A))
PY
    echo "TRIAL engine $T"; git diff --cached --stat | tail -1
    cargo test -p worldd --release --test edit_served -- i10384_how_often --ignored --nocapture; a=$? ;;
  busyold) git checkout 42cd9f7d7f -- crates/worldd/src crates/sim/src; git diff --cached --stat | tail -1
    cargo test -p worldd --release --test edit_served --locked -- i10384_how_often --ignored --nocapture; a=$? ;;
  turn) cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10418 i10384 i10360 --nocapture --test-threads=1; a=$? ;;
  turnfast) cargo test -p worldd --release --test edit_served --locked --no-fail-fast -- i10418 --nocapture --test-threads=1; a=$? ;;
  reds) a=0
    cargo test -p worldd --test landing_stranger --locked --no-fail-fast -- i4932 i9369 i9477 --nocapture || a=1
    cargo test -p worldd --test acts --locked --no-fail-fast -- i8920 i8991 i9223 --nocapture || a=1
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- a_raise_ a_prepared_slot i9223 --nocapture --test-threads=2 | cut -c1-3000; [ ${PIPESTATUS[0]} = 0 ] || a=1 ;;
  turnold) git checkout 190a9c6c3cb991c02b790ebfc08a71ba8898d73d -- crates/worldd/src crates/sim/src; git diff --cached --stat | tail -1
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10418 --nocapture --test-threads=1; a=$? ;;
  overred) python3 - <<'PZ'
P='crates/worldd/src/answers.rs'; s=open(P).read()
A='if matches!(q.turns.borrow().waits(id), Some(Some(_))) {'
assert s.count(A)==1
open(P,'w').write(s.replace(A,'if q.turns.borrow().waits(id).is_some() {'))
PZ
    git diff --stat; git diff --quiet && exit 9
    for n in 1 2 3; do cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10418_a_look --nocapture; echo "TRIAL overred $n: $?"; done; a=0 ;;
  count) cargo test -p worldd --release --test edit_served --locked -- i10384_how_often --ignored --nocapture; a=$? ;;
  stranger) cargo test -p worldd --test landing_stranger --locked --no-fail-fast; b=$?
    cargo test -p worldd --test wear --test wear_reach --locked --no-fail-fast; a=$?; a=$((a + b)) ;;
  bodiesred) for m in with without; do
    if [ $m = without ]; then python3 - <<'PZ'
P='crates/worldd/src/answers.rs'; s=open(P).read()
A='worn: apart(&mut self.worn, |(_, k)| k.is_ok()),'
assert s.count(A)==1
open(P,'w').write(s.replace(A,'worn: Vec::new(),'))
PZ
    git diff --stat; git diff --quiet && exit 9; fi
    for n in 1 2 3; do cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10418_who_change --nocapture > /tmp/b.txt 2>&1; r=$?; grep -a "beside changing\|bodies changed\|^test \|panicked\|^error" /tmp/b.txt | cut -c1-260; echo "TRIAL bodies $m the mend, $n: $r"; done; done; a=0 ;;
  moment) cargo test -p worldd --test acts --locked --no-fail-fast -- same_moment --nocapture --test-threads=2; b=$?
    cargo test -p worldd --test setdown --locked --no-fail-fast; a=$?; a=$((a + b)) ;;
  momentred) python3 - <<'PZ'
P='crates/worldd/src/answers.rs'; s=open(P).read()
A='self.plan_set_down(a, (again + 1, behind), (actor, sequence));'
assert s.count(A)==1
open(P,'w').write(s.replace(A,'let _ = behind;\n                    self.plan_set_down(a, (again + 1, false), (actor, sequence));'))
PZ
    git diff --stat; git diff --quiet && exit 9
    cargo test -p worldd --test acts --locked --no-fail-fast -- same_moment --nocapture --test-threads=2; echo "TRIAL momentred without the mend: $?"; a=0 ;;
  lib) cargo test -p worldd --lib --locked --no-fail-fast 2>&1 | tail -400; a=${PIPESTATUS[0]} ;;
  served) cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10384 --nocapture --test-threads=2; a=$? ;;
  cost) cargo test -p worldd --release --lib --locked -- i10384_what --ignored --nocapture; a=$? ;;
  boat) cargo test -p worldd --lib --locked --no-fail-fast -- undo edit_places places --nocapture; b=$?
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10384 i10360 undo --nocapture --test-threads=2; a=$?; a=$((a + b)) ;;
  waits) cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10418_what_came i10418_every i10498 i10415 member_choice undo_after --nocapture --test-threads=2; b=$?
    cargo test -p worldd --test carry_served --locked --no-fail-fast; a=$?; a=$((a + b)) ;;
  laid) cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10418_a_stool --nocapture --test-threads=1; b=$?
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- laid_alone kept_share --nocapture --test-threads=2 | cut -c1-2000; a=$((PIPESTATUS[0] + b)) ;;
  laidred) a=0
    python3 - <<'PZ' || exit 9
P='crates/worldd/src/assembly.rs'; s=open(P).read()
A='self.ends() && !matches!(self, Self::GenericLanding | Self::LetDown)'
assert s.count(A)==1
open(P,'w').write(s.replace(A,'self.ends() && matches!(self, Self::Probe)'))
PZ
    git diff --stat; cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10418_a_stool --nocapture --test-threads=1; echo "TRIAL red: without the mend: $?" ;;
  touched) cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10418 i10498 i10415 member_choice undo_after --nocapture --test-threads=2 | cut -c1-2000; b=${PIPESTATUS[0]}
    cargo test -p worldd --test carry_served --locked --no-fail-fast; a=$?; a=$((a + b)) ;;
  waitsred) a=0
    cp crates/worldd/src/answers.rs /tmp/a.rs
    python3 - <<'PZ' || exit 9
P='crates/worldd/src/answers.rs'; s=open(P).read()
A='matches!(self, CheckJob::Edit(..) | CheckJob::Undo(_))'
assert s.count(A)==1
open(P,'w').write(s.replace(A,'matches!(self, CheckJob::Edit(..))'))
PZ
    git diff --stat; cargo test -p worldd --lib --locked --no-fail-fast -- undos_past; echo "TRIAL red: an undo is no edit: $?"
    cp /tmp/a.rs crates/worldd/src/answers.rs ;;
esac
echo "TRIAL $PART fmt $f result $a"; [ $((f + a)) = 0 ]
