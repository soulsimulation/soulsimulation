case "$1" in
  cost)
    say sim-cost cargo test --release -p sim --lib --locked -- what_a_search_costs --ignored --nocapture
    TOWN=1 say worldd-cost cargo test --release -p worldd --test driven --locked -- what_a_step_costs --ignored --nocapture ;;
esac
