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
  raisemine|raisemain)
    if [ "$PART" = raisemain ]; then git fetch -q origin main; (cd .. && git checkout 5ff20e44b21a0d529f0d8517830fdf576808c5f6 -- v2 content); git diff --cached --stat | tail -1; fi
    python3 - <<'PY2'
P='crates/worldd/tests/edit_served.rs'; s=open(P).read()
A='    println!("the 12 ft frame raised: {got:?}");\n'
assert s.count(A)==1
s=s.replace(A,A+"""    let short = |c: Id| -> Vec<String> {
        words(c).iter().filter(|s| !s.starts_with("souls:carry-grips"))
            .map(|s| s.chars().take(110).collect::<String>() + " @" + s.rsplit('@').next().unwrap()).collect()
    };
    for n in 0..1400 {
        pass(&w, step);
        if n % 100 == 99 { println!("DIAG {n} now {} A {:?} B {:?}", world_now(), short(crew).last(), short(crew_b).last()); }
    }
    for l in short(crew) { println!("DIAG A {l}"); }
    for l in short(crew_b) { println!("DIAG B {l}"); }
    for l in s.lines.try_iter() { println!("DIAG w {l}"); }
""")
open(P,'w').write(s)
PY2
    cargo test -p worldd --test edit_served --no-fail-fast -- a_raise_into_a_slot a_raise_with_a_short a_raise_stopped_held --nocapture --test-threads=1 2>&1 | cut -c1-3000; a=${PIPESTATUS[0]} ;;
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
  lib) cargo test -p worldd --lib --locked --no-fail-fast 2>&1 | tail -400; a=${PIPESTATUS[0]} ;;
  served) cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10384 --nocapture --test-threads=2; a=$? ;;
  cost) cargo test -p worldd --release --lib --locked -- i10384_what --ignored --nocapture; a=$? ;;
  boat) cargo test -p worldd --lib --locked --no-fail-fast -- undo edit_places places --nocapture; b=$?
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10384 i10360 undo --nocapture --test-threads=2; a=$?; a=$((a + b)) ;;
esac
echo "TRIAL $PART fmt $f result $a"; [ $((f + a)) = 0 ]
