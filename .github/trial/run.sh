#!/bin/bash
# TRIAL, never merged: the places of what an undo brings back, with and without the mend; style.
cd v2
f=0
T="i10360 i4932_it_is_taken i10182_an_undo"
case "$PART" in
  style) cargo fmt --all -- --check | head -200; f=${PIPESTATUS[0]}; cargo clippy -p worldd -p sim --all-targets -- -D warnings; a=$? ;;
  noundo) python3 - <<'PY'
P='crates/worldd/src/answers.rs'; s=open(P).read()
a=s.index('                        if let Err(e) = places.install(&mut b.slots, &c.names, Some(&mut b.town)) {\n                            self.faults += 1;\n                            eprintln!("worldd: undo places')
b=s.index('                        }\n',a)+len('                        }\n')
s=s[:a]+'                        let _ = (&b, places);\n'+s[b:]
open(P,'w').write(s)
PY
    git diff --stat; git diff --quiet && exit 9
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- $T --nocapture --test-threads=2; a=$? ;;
  nobrake) python3 - <<'PY'
P='crates/worldd/src/engine/driven.rs'; s=open(P).read()
A='            if !there {\n                slots.stands(id);\n            }\n'
assert s.count(A)==1
open(P,'w').write(s.replace(A,''))
PY
    git diff --stat; git diff --quiet && exit 9
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10360_taken i4932_it_is_taken --nocapture --test-threads=2; a=$? ;;
  undo) cargo test -p worldd --test edit_served --locked --no-fail-fast -- $T undo --nocapture --test-threads=2; a=$?
    cargo test -p worldd --lib --locked -- undo edit_places; b=$?; a=$((a + b)) ;;
esac
echo "TRIAL $PART fmt $f result $a"; [ $((f + a)) = 0 ]
