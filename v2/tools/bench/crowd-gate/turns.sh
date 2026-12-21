set -euo pipefail
# TRIAL ONLY: the 50-Soul gathering, main and this branch in turn on one machine
root=$(git rev-parse --show-toplevel); cd "$root"
git fetch -q --depth 1 origin 57b9e546b734b7babaffdebe75e21be65f2bef2e
git worktree add -q --detach .local/main FETCH_HEAD
python3 v2/tools/bench/crowd-gate/time.py v2/crates/worldd/tests/acts/crowd_gate.rs
python3 v2/tools/bench/crowd-gate/time.py .local/main/v2/crates/worldd/tests/acts/crowd_gate.rs
bin() { (cd "$1/v2" && CARGO_TARGET_DIR="$root/v2/target/turn-$2" cargo test -p worldd --release --test acts --no-run --message-format=json 2>/dev/null | node -e 'const l=require("fs").readFileSync(0,"utf8").split("\n").filter(x=>x.startsWith("{")).map(JSON.parse).filter(x=>x.executable&&x.target.name==="acts");console.log(l.at(-1).executable)'); }
A=$(bin .local/main main); B=$(bin . here); echo "$A $B"; lscpu | grep "Model name"
export EDEN_FACTS="$root/.local/import-eden/eden-2026.facts.json" CROWD_GATE_SCENES=gather-50 CROWD_GATE_SEEDS=1
for k in 0 1 2; do for w in main here; do
  [ $w = main ] && t=$A || t=$B
  mkdir -p "$root/.local/crowd-gate/$w-$k"
  (cd "$root/v2/crates/worldd" && CROWD_GATE_SEED_FROM=$k CROWD_GATE_OUT="$root/.local/crowd-gate/$w-$k" "$t" crowd_gate::crowd_gate --ignored --nocapture --exact 2>&1 | grep -E "^TURN|digest|built|panicked" | sed "s/^/== $w $k /") || true
done; done
