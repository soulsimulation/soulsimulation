case "$1" in
  compile)
    say sim-check cargo check -p sim --all-targets --locked
    say clippy cargo clippy -p sim --all-targets --locked -- -D warnings ;;
  way)
    YARDS=200 say sim-driven cargo test --release -p sim --lib --locked -- courses::driven --nocapture --test-threads=2 ;;
  town)
    gunzip -c ../.github/trial/town.facts.json.gz > "${RUNNER_TEMP:-target}/town.facts.json"
    TOWN_FACTS="$(cd "${RUNNER_TEMP:-target}" && pwd)/town.facts.json" say town cargo test --release -p worldd --test town_cost --locked -- --ignored --nocapture ;;
esac
