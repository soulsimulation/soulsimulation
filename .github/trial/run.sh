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
  ticks|ticksboats) [ "$PART" = ticksboats ] && git checkout e7da80493584cd169b32b9cd5fc0f79b52525f65 -- .
    python3 - <<'PZ'
import os
P='crates/worldd/tests/edit_served/lowering.rs'; s=open(P).read()
A='pass(&y.w, Duration::from_millis(750));'
assert s.count(A)==1
s=s.replace(A,'pass(&y.w, Duration::from_millis(std::env::var("TRIAL_MS").unwrap().parse().unwrap()));')
A='        ChangeAt::AtCommit => assert_eq!(changed - started, 19),'
assert s.count(A)==1
s=s.replace(A,'        ChangeAt::AtCommit => println!("TICKS after {} ms: the edit at +{} of {started}", std::env::var("TRIAL_MS").unwrap(), changed - started),')
A='    println!("{tag} landed {landed:?} bad {first:?}");'
assert s.count(A)==1
s=s.replace(A,A+'\n    println!("TICKS landed at +{} last {last:?} reply {}", landed.unwrap() - started, reply.kind);')
open(P,'w').write(s)
P='crates/worldd/src/answers.rs'; s=open(P).read()
D='{ use std::io::Write; let f = std::fs::OpenOptions::new().create(true).append(true).open("/tmp/turns.txt"); if let Ok(mut f) = f { let _ = writeln!(f, %s); } }'
if os.environ['PART']=='ticks':
    A='        let turn = job.turn();\n        match q.sent(job) {'
    assert s.count(A)==1
    s=s.replace(A,'        let turn = job.turn();\n        '+D%'"tick {} asks {turn:?}", now / 50_000'+'\n        match q.sent(job) {')
    A='            a.whole += 1;'; assert s.count(A)==1
    s=s.replace(A,D%'"  whole again {id:?}"'+'\n'+A)
    A='            a.placed += 1;'; assert s.count(A)==1
    s=s.replace(A,D%'"  placed again {id:?}"'+'\n'+A)
open(P,'w').write(s)
PZ
    git diff --stat
    for ms in 600 650 700 750 800 850; do rm -f /tmp/turns.txt; echo "== $ms"
      TRIAL_MS=$ms cargo test -p worldd --test edit_served --locked --no-fail-fast -- lowering::i9351_bearing_removed_at_commit --nocapture 2>&1 | grep -a "TICKS\|panicked\|left\|right\|test result\|^error" ; tail -12 /tmp/turns.txt; done; a=0 ;;
  overred) python3 - <<'PZ'
P='crates/worldd/src/answers.rs'; s=open(P).read()
A='if matches!(q.turns.borrow().waits(id), Some(Some(_))) {'
assert s.count(A)==1
open(P,'w').write(s.replace(A,'if q.turns.borrow().waits(id).is_some() {'))
PZ
    git diff --stat; git diff --quiet && exit 9
    for n in 1 2 3; do cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10418_a_look --nocapture; echo "TRIAL overred $n: $?"; done; a=0 ;;
  lib) cargo test -p worldd --lib --locked --no-fail-fast 2>&1 | tail -400; a=${PIPESTATUS[0]} ;;
  served) cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10384 --nocapture --test-threads=2; a=$? ;;
  cost) cargo test -p worldd --release --lib --locked -- i10384_what --ignored --nocapture; a=$? ;;
  boat) cargo test -p worldd --lib --locked --no-fail-fast -- undo edit_places places --nocapture; b=$?
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10384 i10360 undo --nocapture --test-threads=2; a=$?; a=$((a + b)) ;;
esac
echo "TRIAL $PART fmt $f result $a"; [ $((f + a)) = 0 ]
