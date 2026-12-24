case "$1" in
  compile) say arch node tools/arch/check.mjs ;;
  check) say worldd-check cargo check -p worldd --all-targets --locked ;;
  clippy) say clippy cargo clippy --workspace --all-targets --locked --keep-going -- -D warnings ;;
  wasm) say wasm-check cargo clippy -p replica --target wasm32-unknown-unknown --locked -- -D warnings ;;
  lines)
    say lines-lib cargo test -p worldd --lib --locked --no-fail-fast -- lines
    say lines-served cargo test -p worldd --test edit_served --locked --no-fail-fast -- lines line_hauled i10182 --nocapture --test-threads=4 ;;
  lib) say worldd-lib cargo test -p worldd --lib --locked --no-fail-fast ;;
  new)
    say edit-served cargo test -p worldd --test edit_served --locked --no-fail-fast -- i4932 --nocapture --test-threads=2 ;;
  way) say sim-lib cargo test -p sim --lib --locked --no-fail-fast ;;
  ride) say worldd-driven cargo test -p worldd --test driven --locked --no-fail-fast -- --nocapture --test-threads=5 ;;
  sits)
    gunzip -c ../.github/trial/town.facts.json.gz > "${RUNNER_TEMP:-target}/town.facts.json"
    TOWN_FACTS="$(cd "${RUNNER_TEMP:-target}" && pwd)/town.facts.json" say sits cargo test --release -p worldd --lib --locked -- what_those_who_sit --ignored --nocapture ;;
  roof) say worldd-lib cargo test -p worldd --lib --locked --no-fail-fast -- driven i4932 ;;
  without)
    git apply -R ../.github/trial/mend.patch
    say without cargo test -p sim --lib --locked --no-fail-fast -- courses::driven no_area --nocapture
    say without-worldd cargo test -p worldd --lib --locked -- i4932_a_roof ;;
  old) say old-log bash ../.github/trial/old.sh ;;
  cost) say sim-release cargo test --release -p sim --lib --locked -- courses::driven --nocapture --test-threads=1 ;;
  same)
    say sim-lib cargo test -p sim --lib --locked --no-fail-fast -- courses::rides courses::punts courses::tests setdown slots links ground
    say worldd-lib cargo test -p worldd --lib --locked --no-fail-fast -- course carrier steer driven
    say sim-courses cargo test -p sim --locked --no-fail-fast --test courses --test schedules --test balloon_trip --test punt_boarding
    say worldd-balloon cargo test -p worldd --locked --no-fail-fast --test balloon_land --test stage_restart --test climb_restart --test eden
    say replica cargo test -p replica --locked --no-fail-fast ;;
esac
