case "$1" in
  town)
    gunzip -c ../.github/trial/town.facts.json.gz > "${RUNNER_TEMP:-target}/town.facts.json"
    TOWN_SPLIT=1 TOWN_FACTS="$(cd "${RUNNER_TEMP:-target}" && pwd)/town.facts.json" say town cargo test --release -p worldd --test town_cost --locked -- --ignored --nocapture ;;
  cost)
    say sim-cost cargo test --release -p sim --lib --locked -- what_a_search_costs --ignored --nocapture
    TOWN=1 say worldd-cost cargo test --release -p worldd --test driven --locked -- what_a_step_costs --ignored --nocapture ;;
esac
