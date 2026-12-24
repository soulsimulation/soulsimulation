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
  m0?|m5?|m10?|ta|tb) T=; case "$PART" in m0*) M=usize::MAX ;; m5*) M=5 ;; m10*) M=10 ;; t*) M=10; T=turns ;; esac
    python3 ../.github/trial/count_test.py && python3 ../.github/trial/instrument.py "$M" $T || exit 9
    cargo test -p worldd --release --test edit_served --locked -- i10384_how_often --ignored --nocapture 2>&1 | python3 -u ../.github/trial/stamp.py; a=${PIPESTATUS[0]}
    python3 ../.github/trial/times.py ;;
  main1|main2) cp crates/worldd/tests/edit_served/busy_edits.rs /tmp/b.rs; T=ac56922e91
    (cd .. && git checkout "$T" -- v2 content) && cp /tmp/b.rs crates/worldd/tests/edit_served/busy_edits.rs
    python3 - <<'PZ'
P='crates/worldd/tests/edit_served.rs'; s=open(P).read()
A='#[path = "edit_served/carry_blocked.rs"]\nmod carry_blocked;'
if 'edit_served/busy_edits.rs' not in s:
    assert s.count(A)==1
    open(P,'w').write(s.replace(A,'#[path = "edit_served/busy_edits.rs"]\nmod busy_edits;\n'+A))
PZ
    python3 ../.github/trial/count_test.py || exit 9
    echo "TRIAL engine $T"; git diff --cached --stat | tail -1
    cargo test -p worldd --release --test edit_served -- i10384_how_often --ignored --nocapture; a=$? ;;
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
