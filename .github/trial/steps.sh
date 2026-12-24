case "$1" in
  acts)
    say acts cargo test -p worldd --locked --no-fail-fast --test acts
    say eden cargo test -p worldd --locked --no-fail-fast --test eden
    say worldd-lib cargo test -p worldd --lib --locked --no-fail-fast -- acts driven lines carrier
    say host cargo test -p replica --locked --no-fail-fast ;;
  fmt)
    say fmt cargo fmt --all --check
    cargo fmt --all; echo "FMT-PATCH-BEGIN"; git diff . | gzip -9 | base64 -w 150; echo "FMT-PATCH-END"; git checkout -q . ;;
  without)
    f=crates/worldd/src/engine/driven.rs
    [ "$(grep -c 'self.road.unmapped.iter().filter(|(id, _)| \*id != thing);' $f)" = 1 ]
    sed -i 's/self.road.unmapped.iter().filter(|(id, _)| \*id != thing);/self.road.unmapped.iter();/' $f
    git diff --stat
    say without cargo test -p worldd --test landing_stranger --locked --no-fail-fast -- i4932_a_thing --nocapture ;;
  red) say landing cargo test -p worldd --test landing_stranger --locked --no-fail-fast -- i4932 --nocapture --test-threads=2 ;;
  compile) say arch node tools/arch/check.mjs ;;
  check) say worldd-check cargo check -p worldd --all-targets --locked ;;
  clippy) say clippy cargo clippy --workspace --all-targets --locked --keep-going -- -D warnings ;;
  wasm) say wasm-check cargo clippy -p replica --target wasm32-unknown-unknown --locked -- -D warnings ;;
  lines)
    say lines-lib cargo test -p worldd --lib --locked --no-fail-fast -- lines
    say lines-served cargo test -p worldd --test edit_served --locked --no-fail-fast -- lines i10182 --nocapture --test-threads=4 ;;
  new)
    say landing cargo test -p worldd --test landing_stranger --locked --no-fail-fast -- i9369 i9568 i4932 --nocapture --test-threads=4
    say edit-served cargo test -p worldd --test edit_served --locked --no-fail-fast -- i4932 --nocapture --test-threads=2 ;;
  way) say sim-driven cargo test -p sim --lib --locked --no-fail-fast -- courses::driven --nocapture ;;
  ride) say worldd-driven cargo test -p worldd --test driven --locked --no-fail-fast -- --nocapture --test-threads=5 ;;
  sits)
    gunzip -c ../.github/trial/town.facts.json.gz > "${RUNNER_TEMP:-target}/town.facts.json"
    TOWN_FACTS="$(cd "${RUNNER_TEMP:-target}" && pwd)/town.facts.json" say sits cargo test --release -p worldd --lib --locked -- what_those_who_sit --ignored --nocapture ;;
  cost) say sim-release cargo test --release -p sim --lib --locked -- courses::driven --nocapture --test-threads=1 ;;
  same)
    say sim-lib cargo test -p sim --lib --locked --no-fail-fast -- courses::rides courses::punts courses::tests setdown slots links ground
    say worldd-lib cargo test -p worldd --lib --locked --no-fail-fast -- course carrier steer driven
    say sim-courses cargo test -p sim --locked --no-fail-fast --test courses --test schedules --test balloon_trip --test punt_boarding
    say worldd-balloon cargo test -p worldd --locked --no-fail-fast --test balloon_land --test stage_restart --test climb_restart --test eden
    say replica cargo test -p replica --locked --no-fail-fast ;;
esac
