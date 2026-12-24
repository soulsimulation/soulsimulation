#!/bin/bash
# TRIAL, never merged: what shuts a creator's older edits.
cd v2
f=0; a=0
case "$PART" in
  style) cargo fmt --all -- --check | head -3000; f=${PIPESTATUS[0]}; cargo clippy -p replica -p worldd -p sim --all-targets --locked -- -D warnings; a=$? ;;
  unit) cargo test -p sim --lib --locked --no-fail-fast -- edit:: ; a=$?
    cargo test -p replica --lib --locked --no-fail-fast -- intents hash; a=$((a + $?))
    cargo test -p worldd --lib --locked --no-fail-fast -- undo i9771 i10401_ a4_; a=$((a + $?)) ;;
  served) cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10401_ i10415_ i10422_ i9876_ i10360_ i10182_ i4932_ undo --nocapture --test-threads=3; a=$? ;;
  leg-*) bash tools/ci.sh "${PART#leg-}"; a=$? ;;
  many) cat ../.github/trial/many.rs >> crates/worldd/tests/edit_served/undo_after.rs
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10401_trial_ --nocapture --test-threads=1; a=$? ;;
  red) # The same tests on main's own code: each must fail, but for the one where nobody used it.
    git checkout "$(git merge-base HEAD origin/main)" -- crates/replica/src crates/sim/src crates/worldd/src
    git diff --stat HEAD | tail -1
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10401_ --test-threads=3 2>&1 | tee red.txt | tail -400
    grep -E "^test .*i10401_.* (ok|FAILED)$" red.txt | sort
    ok=$(grep -cE "^test .*i10401_.* ok$" red.txt); no=$(grep -cE "^test .*i10401_.* FAILED$" red.txt)
    echo "TRIAL red: $no failed, $ok passed"; [ "$ok" = 1 ] && [ "$no" -ge 15 ] && grep -qE "i10401_nobody_used_it_since .* ok|i10401_nobody_used_it_since \.\.\. ok" red.txt; a=$? ;;
  red150) # The served test of a taken place on the code before that rule: it must fail.
    git checkout "$(git log --format=%H --grep='^One test once' -1)" -- crates/replica/src crates/sim/src crates/worldd/src
    git diff --stat HEAD | tail -1
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10415_ --nocapture --test-threads=3 2>&1 | tee red.txt | tail -200
    [ "$(grep -cE "i10415_.* FAILED$" red.txt)" = 1 ]; a=$? ;;
  red422) # The door in its doorway on the code before that rule: it must fail.
    git checkout "$(git log --format=%H --grep='^The slot test brings a thing back' -1)" -- crates/replica/src crates/sim/src crates/worldd/src
    git diff --stat HEAD | tail -1
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10422_ --nocapture --test-threads=3 2>&1 | tee red.txt | tail -200
    [ "$(grep -cE "i10422_.* FAILED$" red.txt)" = 1 ]; a=$? ;;
  redaway) # What goes behind another, on the code before that rule: each of the three must fail.
    git checkout 753c73d34aa6671bedab16f95b8de8bfb19f2c99 -- crates/replica/src crates/sim/src crates/worldd/src
    git diff --stat HEAD | tail -1
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10401_what_is_hauled i10401_what_was_hauled i10401_a_move_of_what_is_hauled --nocapture --test-threads=3 2>&1 | tee red.txt | tail -200
    [ "$(grep -cE "^test .*i10401_.* FAILED$|^    line_undo::i10401|^    .*i10401_what_|^    .*i10401_a_move_of_what" red.txt)" -ge 3 ]; a=$? ;;
esac
echo "TRIAL $PART fmt $f result $a"; [ $((f + a)) = 0 ]
