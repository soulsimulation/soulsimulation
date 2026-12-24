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
  busy) cargo test -p worldd --release --test edit_served --locked -- i10384_how_often --ignored --nocapture; a=$? ;;
  busy197|busymain|busymainb|busy198|busypre379|busy379|busy087|busy393|busy408) cp crates/worldd/tests/edit_served/busy_edits.rs /tmp/b.rs
    case "$PART" in busy197) T=v0.197; git fetch -q --depth 1 origin tag v0.197 ;; busymain|busymainb) T=9fd21419bd02d08ef28abce2e935ed08e1745a4a ;; busy087) T=c086b3f43b ;; busy393) T=b7b9a03210 ;; busy408) T=af3c774981 ;; busy198) T=9dacf0f4d6d1089f28a3353cbaa8642e0d33f4ac ;; busypre379) T=81b56fd9569697b8b8f022b259709355070873b1 ;; busy379) T=c540e84eea ;; esac
    git cat-file -e "$T^{commit}" || git fetch -q origin main; T=$(git rev-parse "$T^{commit}")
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
  turnold) git checkout 190a9c6c3cb991c02b790ebfc08a71ba8898d73d -- crates/worldd/src crates/sim/src; git diff --cached --stat | tail -1
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10418 --nocapture --test-threads=1; a=$? ;;
  lib) cargo test -p worldd --lib --locked --no-fail-fast 2>&1 | tail -400; a=${PIPESTATUS[0]} ;;
  served) cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10384 --nocapture --test-threads=2; a=$? ;;
  cost) cargo test -p worldd --release --lib --locked -- i10384_what --ignored --nocapture; a=$? ;;
  boat) cargo test -p worldd --lib --locked --no-fail-fast -- undo edit_places places --nocapture; b=$?
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10384 i10360 undo --nocapture --test-threads=2; a=$?; a=$((a + b)) ;;
esac
echo "TRIAL $PART fmt $f result $a"; [ $((f + a)) = 0 ]
