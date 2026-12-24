judge() {
  local t="cargo test --release -p sim --lib --locked --" out="${RUNNER_TEMP:-target}" f bad=0
  for f in 0 60 120 180; do
    FROM=$f YARDS=$((f + 60)) timeout 2700 $t it_says_no_way --nocapture > "$out/y$f.txt" 2>&1 &
  done
  wait
  for f in 0 60 120 180; do
    cat "$out/y$f.txt"
    grep -q "^test result: ok. 1 passed" "$out/y$f.txt" || bad=1
  done
  return $bad
}
case "$1" in
  compile)
    say sim-check cargo check -p sim --all-targets --locked
    say clippy cargo clippy -p sim --all-targets --locked -- -D warnings ;;
  way)
    say sim-driven cargo test --release -p sim --lib --locked -- courses::driven --skip it_says_no_way --nocapture
    say judge judge ;;
  town)
    gunzip -c ../.github/trial/town.facts.json.gz > "${RUNNER_TEMP:-target}/town.facts.json"
    TOWN_FACTS="$(cd "${RUNNER_TEMP:-target}" && pwd)/town.facts.json" say town cargo test --release -p worldd --test town_cost --locked -- --ignored --nocapture ;;
esac
