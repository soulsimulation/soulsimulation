#!/bin/bash
# TRIAL, never merged: who is kept aboard is told why; with and without the mend; style; the West Lake.
cd v2
f=0
case "$PART" in
  style) cargo fmt --all -- --check | head -400; f=${PIPESTATUS[0]}; cargo clippy -p worldd -p sim --all-targets -- -D warnings; a=$? ;;
  kept) cargo test -p sim --lib --locked --no-fail-fast -- slots forms; b=$?
    cargo test -p worldd --lib --locked --no-fail-fast -- a_rise_kept --nocapture; a=$?; a=$((a + b)) ;;
  red) a=0; git show HEAD^^:v2/crates/worldd/src/bodies.rs > crates/worldd/src/bodies.rs
    git diff --stat; git diff --quiet && exit 9
    cargo test -p worldd --lib --locked --no-fail-fast -- a_rise_kept --nocapture; echo "TRIAL red: the answer without the mend: $?" ;;
  rises) cargo test -p worldd --test class_seats --test rise_clear --test checkpoint_rising --test climb_restart --test slot_exits --test moves --test driven --test acts --locked --no-fail-fast; a=$? ;;
  lake) (cd .. && corepack enable && pnpm install --frozen-lockfile >/dev/null && node v2/tools/import-eden/export/export.ts --map content/worlds/eden/map.json) || exit 8
    python3 ../.github/trial/lake.py || exit 9
    export FACTS=$GITHUB_WORKSPACE/.local/import-eden/eden-2026.facts.json; export EDEN_FACTS=$FACTS COVER_FACTS=$FACTS
    cargo test -p worldd --release --locked --no-fail-fast --test eden -- --ignored --exact --nocapture p2_only_the_driver_steers_and_nobody_boards_the_punt_offshore p2_two_ride_the_west_lakes_punt_and_get_off_at_its_steps > /tmp/1.txt 2>&1; a=$?
    grep -a "TRIAL\|\.\.\. ok\|FAILED\|panicked\|^test result\|rowing-punt-[0-9]*, home\|rise at the plank\|feet and ground\|^error" -A1 /tmp/1.txt | cut -c1-500 ;;
esac
echo "TRIAL $PART fmt $f result $a"; [ $((f + a)) = 0 ]
