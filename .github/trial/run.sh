#!/bin/bash
# TRIAL, never merged: what shuts a creator's older edits.
cd v2
f=0; a=0
case "$PART" in
  style) cargo fmt --all -- --check | head -3000; f=${PIPESTATUS[0]}; cargo clippy -p replica -p worldd -p sim --all-targets --locked -- -D warnings; a=$? ;;
  unit) cargo test -p sim --lib --locked --no-fail-fast -- edit:: ; a=$?
    cargo test -p replica --lib --locked --no-fail-fast -- intents hash; a=$((a + $?))
    cargo test -p worldd --lib --locked --no-fail-fast -- undo i9771 a4_; a=$((a + $?)) ;;
  served) cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10401_ i9876_ --nocapture --test-threads=3; a=$? ;;
  many) cat ../.github/trial/many.rs >> crates/worldd/tests/edit_served/undo_after.rs
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10401_trial_ --nocapture --test-threads=1; a=$? ;;
  red) # The same tests on main's own code: each must fail, but for the one where nobody used it.
    git checkout 072681e620c2 -- crates/replica/src crates/sim/src crates/worldd/src 2>/dev/null || git checkout "$(git merge-base HEAD origin/main)" -- crates/replica/src crates/sim/src crates/worldd/src
    git diff --stat HEAD | tail -1
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10401_ --test-threads=3 2>&1 | tee red.txt | tail -400
    grep -E "^test .*i10401_.* (ok|FAILED)$" red.txt | sort
    ok=$(grep -cE "^test .*i10401_.* ok$" red.txt); no=$(grep -cE "^test .*i10401_.* FAILED$" red.txt)
    echo "TRIAL red: $no failed, $ok passed"; [ "$ok" = 1 ] && [ "$no" -ge 14 ] && grep -qE "i10401_nobody_used_it_since .* ok|i10401_nobody_used_it_since \.\.\. ok" red.txt; a=$? ;;
esac
echo "TRIAL $PART fmt $f result $a"; [ $((f + a)) = 0 ]
