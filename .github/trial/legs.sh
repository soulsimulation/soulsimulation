#!/usr/bin/env bash
# TRIAL, never merged (#4932). From the checked-out source's root. Every step's exit code is kept; one failure ends the leg red.
set -uo pipefail
bad=0; root=$PWD; mkdir -p .local/out
say() { local name=$1; shift; echo "::group::$name"; "$@"; local c=$?; echo "::endgroup::"; echo "TRIAL $name exit $c"; [ $c = 0 ] || bad=1; return $c; }
fmt() { cargo fmt --all; if git diff --quiet; then echo "TRIAL fmt clean"; else bad=1; echo "TRIAL fmt exit 1"; echo "FMT-PATCH-BEGIN"; git diff | gzip -9 | base64 -w 150; echo "FMT-PATCH-END"; fi; }
cd v2
case "$1" in
  lint) fmt; say arch node tools/arch/check.mjs; say clippy cargo clippy --workspace --all-targets --locked --keep-going -- -D warnings; say wasm cargo clippy -p replica --target wasm32-unknown-unknown --locked -- -D warnings ;;
  field)
    say replica cargo test -p replica --locked --no-fail-fast
    say import cargo test -p import-eden --locked --no-fail-fast --test eden
    say edit cargo test -p worldd --test edit --locked --no-fail-fast
    say undo cargo test -p worldd --lib --locked --no-fail-fast -- undo ;;
  kinds) cd ..
    say export node --test v2/tools/import-eden/export/road.test.ts v2/tools/import-eden/export/with.test.ts
    say typecheck pnpm typecheck
    say compiler pnpm --filter ./packages/world-compiler test
    say generators pnpm --filter ./packages/generators test
    say conformance pnpm --filter ./packages/conformance test ;;
  sim) say sim cargo test --release -p sim --lib --locked --no-fail-fast -- courses --nocapture; say driven cargo test -p worldd --lib --locked --no-fail-fast -- driven carrier lines ;;
  ride) say ride cargo test -p worldd --test driven --locked --no-fail-fast -- --nocapture --test-threads=5 ;;
  roads) say roads cargo test -p worldd --test driven --locked --no-fail-fast -- a_car_and_a_bicycle_keep --nocapture ;;
  lines) say lines cargo test -p worldd --test edit_served --locked --no-fail-fast -- lines i10182 i4932 --nocapture --test-threads=4 ;;
  way) cd ..; WORK=$root/.local/roads say way bash v2/tools/standing-sweep/tests/roads/run.sh; cp -r .local/roads/out .local/out/drives || true ;;
  redfield)
    say edit cargo test -p worldd --test edit --locked --no-fail-fast -- i4932
    say import cargo test -p import-eden --locked --no-fail-fast --test eden -- a_way_that_says; cd ..
    say export node --test v2/tools/import-eden/export/road.test.ts ;;
  redright) say sim cargo test --release -p sim --lib --locked --no-fail-fast -- roads
    say roads cargo test -p worldd --test driven --locked --no-fail-fast -- a_car_and_a_bicycle_keep --nocapture ;;
  seats) say seats cargo test -p worldd --test stage_restart --locked --no-fail-fast -- --nocapture --test-threads=4 ;;
  slots) say slots cargo test --release -p sim --lib --locked --no-fail-fast -- slots; say engine cargo test -p worldd --lib --locked --no-fail-fast; say hauled cargo test -p worldd --test edit_served --locked --no-fail-fast -- line_hauled held_entries --test-threads=4 ;;
  entry) cd ..; say entry node --test tools/entry/*.test.mjs; say check node tools/entry/check.mjs content/kinds/vehicles/locomotive.json; say rules pnpm --filter ./packages/form-rules test ;;
  some) say some cargo test --release -p sim --lib --locked --no-fail-fast -- many_lanes_car many_fenced_car many_town_car --nocapture --test-threads=4 ;;
  pick) say pick cargo test --release -p sim --lib --locked --no-fail-fast -- many_ a_plan_over passes_on a_shut --nocapture --test-threads=4 ;;
  comers) say comers cargo test -p worldd --test driven --locked --no-fail-fast -- a_car_waits_for_whoever a_car_drives whoever_asks_all --nocapture --test-threads=3 ;;
  room) say room cargo test -p worldd --test driven --locked --no-fail-fast -- has_room cannot_come_to --nocapture --test-threads=3 ;;
  yards-*) IFS=- read -r _ FROM YARDS <<< "$1"; export FROM YARDS; say yards cargo test --release -p sim --lib --locked -- it_says_no_way_only --nocapture ;;
  look) say look cargo test --release -p sim --lib --locked --no-fail-fast -- roads --nocapture ;;
  named) export ALL=1; say named cargo test --release -p sim --lib --locked --no-fail-fast -- it_is_told_no_worse a_point_on_a_road_that --nocapture ;;
  holds) say holds cargo test -p worldd --lib --locked --no-fail-fast -- holds_it_no_longer waits_ten_seconds --nocapture ;;
  *) echo "no leg $1"; bad=1 ;;
esac
exit $bad
