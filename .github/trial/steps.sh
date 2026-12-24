case "$1" in
  types) cd ..; say typecheck pnpm typecheck ;;
  built)
    cd ..
    say web-build pnpm --filter @souls/web build
    say budget node tools/test-harness/bundle-budget/budget.mjs --check
    say viewer-build pnpm build:viewer
    say vite node --test apps/web/vite.test.ts ;;
  page)
    cd ..
    say page node --import=./tools/test-harness/web-loader.mjs --test --test-concurrency=2 'apps/web/src/v2-engine/**/*.test.ts' 'apps/web/src/gen-mesh/*.test.ts' 'mars/viewer/app/engine-view/*.test.ts' ;;
  packs)
    cd ..
    say entry-tests node --test tools/entry/*.test.mjs
    say form-rules pnpm --filter ./packages/form-rules test
    say compiler pnpm --filter ./packages/world-compiler test ;;
  compile) say arch node tools/arch/check.mjs ;;
  check) say worldd-check cargo check -p worldd --all-targets --locked ;;
  clippy) say clippy cargo clippy --workspace --all-targets --locked --keep-going -- -D warnings ;;
  wasm) say wasm-check cargo clippy -p replica --target wasm32-unknown-unknown --locked -- -D warnings ;;
  lines)
    say lines-lib cargo test -p worldd --lib --locked --no-fail-fast -- lines
    say lines-served cargo test -p worldd --test edit_served --locked --no-fail-fast -- lines line_hauled i10182 --nocapture --test-threads=4 ;;
  without)
    git checkout -q 7b177eeaad4bc4de995f0cb6d3fef1505c616a37 -- crates/worldd/src/engine/driven.rs
    say without cargo test -p worldd --test edit_served --locked --no-fail-fast -- i4932_a_line_is_never i4932_another_line --nocapture --test-threads=2 ;;
  lib) say worldd-lib cargo test -p worldd --lib --locked --no-fail-fast ;;
  new)
    say edit-served cargo test -p worldd --test edit_served --locked --no-fail-fast -- undone i4932_a_line_is i4932_another --nocapture --test-threads=4 ;;
  way) say sim-lib cargo test -p sim --lib --locked --no-fail-fast ;;
  ride) say worldd-driven cargo test -p worldd --test driven --locked --no-fail-fast -- steered_elsewhere --nocapture ;;
  sits)
    gunzip -c ../.github/trial/town.facts.json.gz > "${RUNNER_TEMP:-target}/town.facts.json"
    TOWN_FACTS="$(cd "${RUNNER_TEMP:-target}" && pwd)/town.facts.json" say sits cargo test --release -p worldd --lib --locked -- what_those_who_sit --ignored --nocapture ;;
  old) say old-log bash ../.github/trial/old.sh ;;
  cost) say sim-release cargo test --release -p sim --lib --locked -- courses::driven --nocapture --test-threads=1 ;;
  same)
    say sim-lib cargo test -p sim --lib --locked --no-fail-fast -- courses::rides courses::punts courses::tests setdown slots links ground
    say worldd-lib cargo test -p worldd --lib --locked --no-fail-fast -- course carrier steer driven
    say sim-courses cargo test -p sim --locked --no-fail-fast --test courses --test schedules --test balloon_trip --test punt_boarding
    say worldd-balloon cargo test -p worldd --locked --no-fail-fast --test balloon_land --test stage_restart --test climb_restart --test eden
    say replica cargo test -p replica --locked --no-fail-fast ;;
esac
