judge() {
  local t="cargo test --release -p sim --lib --locked --" out="${RUNNER_TEMP:-target}" f p bad=0
  for p in 0 1; do
    for f in 0 60 120 180; do
      PARKED=$p FROM=$f YARDS=$((f + 60)) timeout 2700 $t it_says_no_way --nocapture > "$out/y$p-$f.txt" 2>&1 &
    done
    wait
    for f in 0 60 120 180; do
      sed "s/^/PARKED=$p /" "$out/y$p-$f.txt"
      grep -q "^test result: ok. 1 passed" "$out/y$p-$f.txt" || bad=1
    done
  done
  return $bad
}
case "$1" in
  compile)
    say sim-check cargo check -p sim --all-targets --locked
    say arch node tools/arch/check.mjs
    say clippy cargo clippy -p sim -p worldd --all-targets --locked --keep-going -- -D warnings ;;
  way)
    say sim-driven cargo test --release -p sim --lib --locked -- courses::driven no_area --skip it_says_no_way --nocapture
    say judge judge ;;
  ride)
    say sim-lib cargo test -p sim --lib --locked --no-fail-fast -- courses::driven unstick --skip it_says_no_way
    say worldd-lib cargo test -p worldd --lib --locked --no-fail-fast -- driven --nocapture
    say edit-served cargo test -p worldd --test edit_served --locked --no-fail-fast -- i4932 --nocapture --test-threads=2
    say worldd-driven cargo test -p worldd --test driven --locked --no-fail-fast -- --nocapture --test-threads=4 ;;
  town)
    cp ../.github/trial/town_cost.rs crates/worldd/tests/town_cost.rs
    gunzip -c ../.github/trial/town.facts.json.gz > "${RUNNER_TEMP:-target}/town.facts.json"
    TOWN_FACTS="$(cd "${RUNNER_TEMP:-target}" && pwd)/town.facts.json" say town cargo test --release -p worldd --test town_cost --locked -- --ignored --nocapture ;;
esac
