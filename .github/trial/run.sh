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
  cost) cat ../.github/trial/cost.rs >> crates/worldd/src/undo/aside/tests.rs
    cargo test -p worldd --lib --locked --no-fail-fast -- i10415_trial_ --nocapture --test-threads=1; a=$? ;;
  red) # The same tests on main's own code: each must fail, but for the one where nobody used it.
    git checkout "$(git merge-base HEAD origin/main)" -- crates/replica/src crates/sim/src crates/worldd/src
    git diff --stat HEAD | tail -1
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10401_ --test-threads=3 2>&1 | tee red.txt | tail -400
    grep -E "^test .*i10401_.* (ok|FAILED)$" red.txt | sort
    ok=$(grep -cE "^test .*i10401_.* ok$" red.txt); no=$(grep -cE "^test .*i10401_.* FAILED$" red.txt)
    echo "TRIAL red: $no failed, $ok passed"; [ "$ok" = 1 ] && [ "$no" -ge 15 ] && grep -qE "i10401_nobody_used_it_since .* ok|i10401_nobody_used_it_since \.\.\. ok" red.txt; a=$? ;;
  red150) # The served tests of a taken place on the code before that rule: the two where something came must fail. Then
    # each part of the rule taken out alone: its own test must fail.
    mine=$(git rev-parse HEAD); a=0
    git checkout 2ba046d661ec336ba1ad47bf0cd889d76ec62c98 -- crates/replica/src crates/sim/src crates/worldd/src
    git diff --stat HEAD | tail -1
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10415_ --nocapture --test-threads=3 2>&1 | tee red.txt | tail -200
    grep -E "i10415_.* (ok|FAILED)$" red.txt
    for t in i10415_what_comes_back_to_where_a_bicycle i10415_what_has_no_other_place; do
      grep -qE "^    .*$t" red.txt || { echo "TRIAL not red: $t"; a=$((a + 1)); }; done
    aside=crates/worldd/src/undo/aside.rs; spot=crates/sim/src/edit/safety/overlap/spot.rs; left=crates/sim/src/edit/undo/left.rs
    # <file> <sed> <crate> <tests that must fail>
    out() {
      git checkout "$mine" -- crates/replica/src crates/sim/src crates/worldd/src; git reset -q
      sed -i -E "$2" "$1"
      echo "TRIAL without: $(git diff -U0 | grep -E '^[-+] ' | tr -s ' ' | head -6 | tr '\n' '|')"
      [ "$(git diff --numstat | wc -l)" = 1 ] || { echo "TRIAL nothing taken out: $2"; a=$((a + 1)); return; }
      cargo test -p "$3" --lib --locked --no-fail-fast -- i10415_ 2>&1 > red2.txt; tail -60 red2.txt
      grep -q "^test result" red2.txt || { echo "TRIAL did not build: $2"; a=$((a + 1)); }
      for t in $4; do grep -qE "$t.* FAILED$" red2.txt || { echo "TRIAL not red: $t"; a=$((a + 1)); }; done
    }
    out $aside 's/ \&\& !stood.again\(&after, o.thing, o.other\)//' worldd i10415_what_stood_through_another_before
    out $spot 's/ \&\& on.count\(\) >= most//' worldd i10415_what_stood_on_a_top
    out $spot 's/feet.iter\(\).all\(\|p\| within\(ring, to\(p\), TOUCH\)\)/true/' worldd i10415_what_stood_at_the_wall
    out $spot 's/!walls.iter\(\).any\(\|w\| cuts\(\[\*from, to\(from\)\], w\)\)/true/' worldd i10415_what_stood_at_a_fence
    out $spot 's/ \&\& !\(land \&\& dry \&\& wet\(&waters, p\)\)//' worldd i10415_it_does_not_go_into_the_water
    out $spot 's/let step = if on_land \&\& land \{ STEP \* 1000 \}/let step = if on_land \&\& land { STEP * 100_000 }/;s/up.abs\(\) <= STEP \* 1000/up.abs() <= STEP * 100_000/' worldd i10415_it_goes_down_a_slope
    out $aside 's/let door = tree.node\(h\)/let door = tree.node(h).filter(|_| false)/' worldd i10415_what_stands_in_a_doorway
    out $left 's/ \|\| stands_as\(tree, node, &left.reads, beside\)//' sim i10415_one_put_beside_its_place_twice
    git checkout "$mine" -- crates/replica/src crates/sim/src crates/worldd/src ;;
  redagain) # What is said again: on main's code the served test must fail, and the unit tests with the asking taken out.
    base=$(git merge-base HEAD origin/main); mine=$(git rev-parse HEAD)
    git checkout "$base" -- crates/replica/src crates/sim/src crates/worldd/src
    git diff --stat HEAD | tail -1
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10401_what_was_hauled_is_back --nocapture 2>&1 | tee red.txt | tail -60
    [ "$(grep -cE "i10401_what_was_hauled_is_back.* FAILED$" red.txt)" = 1 ]; a=$?
    git checkout "$mine" -- crates/replica/src crates/sim/src crates/worldd/src
    sed -i 's/^        next.asks_again(&b.turned, &b.rows);$//' crates/sim/src/edit/undo/mod.rs
    git diff --stat | tail -1
    cargo test -p sim --lib --locked --no-fail-fast -- edit::undo::left_tests 2>&1 | tee red2.txt | tail -80
    grep -E "^test .* FAILED$" red2.txt
    grep -qE "what_stayed_is_named_again_and_taken_back_once_it_can_be \.\.\. FAILED" red2.txt; a=$((a + $?)) ;;
  red422) # The door in its doorway on the code before that rule: it must fail.
    git checkout dcaeef0615 -- crates/replica/src crates/sim/src crates/worldd/src
    git diff --stat HEAD | tail -1
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10422_ --nocapture --test-threads=3 2>&1 | tee red.txt | tail -200
    [ "$(grep -cE "i10422_.* FAILED$" red.txt)" = 1 ]; a=$? ;;
  timed) # How long the undo of the largest removal takes, with its output shown, three times.
    for i in 1 2 3; do cargo test -p sim --lib --locked -- i10422_a_removal_as_large --nocapture; a=$((a + $?)); done ;;
  redborrow) # Beside a first borrowed entry, on the code before this change: the test must fail.
    git checkout 18c9439dde12ce30aa0bda623a9d330451c191ec -- crates/sim/src/edit/undo/mod.rs
    cargo test -p sim --lib --locked --no-fail-fast -- i10422_a_first_borrowed --nocapture 2>&1 | tee red.txt | tail -60
    [ "$(grep -cE "i10422_a_first_borrowed.* FAILED$" red.txt)" = 1 ]; a=$? ;;
  redaway) # What goes behind another, on the code before that rule: each of the three must fail.
    git checkout 753c73d34aa6671bedab16f95b8de8bfb19f2c99 -- crates/replica/src crates/sim/src crates/worldd/src
    git diff --stat HEAD | tail -1
    cargo test -p worldd --test edit_served --locked --no-fail-fast -- i10401_what_is_hauled i10401_what_was_hauled i10401_a_move_of_what_is_hauled --nocapture --test-threads=3 2>&1 | tee red.txt | tail -200
    [ "$(grep -cE "^test .*i10401_.* FAILED$|^    line_undo::i10401|^    .*i10401_what_|^    .*i10401_a_move_of_what" red.txt)" -ge 3 ]; a=$? ;;
esac
echo "TRIAL $PART fmt $f result $a"; [ $((f + a)) = 0 ]
