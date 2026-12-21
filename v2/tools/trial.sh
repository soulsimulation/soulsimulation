#!/bin/bash
# TRIAL BRANCH ONLY, never merged (#9213). In v2/: the closed-container tests on main's code and the branch's
# (worldd-slots); what a Soul's whole sync of Eden costs on each, on one runner (facts-worldd-0).
main=$(git merge-base HEAD origin/main 2>/dev/null || git rev-parse HEAD~2)
export CARGO_TERM_COLOR=never
old() { cp crates/worldd/src/closed.rs "$RUNNER_TEMP/closed.new"; cp crates/worldd/src/syncs.rs "$RUNNER_TEMP/syncs.new"
  git show "$main:v2/crates/worldd/src/closed.rs" > crates/worldd/src/closed.rs
  sed -i 's/self.withhold.made(tree, self.asker, h)/self.withhold.made(self.asker, h).cloned()/' crates/worldd/src/syncs.rs; }
new() { cp "$RUNNER_TEMP/closed.new" crates/worldd/src/closed.rs; cp "$RUNNER_TEMP/syncs.new" crates/worldd/src/syncs.rs; touch crates/worldd/src/*.rs; }
if [ "$1" = worldd-slots ]; then
  run() { cargo test -p worldd --locked --lib -- closed:: syncs:: 2>&1 | grep -E "^test |panicked|test result|^error" -A4 | tail -60
    cargo test -p worldd --locked --test edit_served -- i9213 i8861 --nocapture 2>&1 | grep -vE "Compiling|Download" | tail -90 | cut -c1-400; }
  old; echo "##### main's code"; run; new; echo "##### the branch"; run
  cargo test -p worldd --locked --test subscription 2>&1 | grep -E "^test |panicked|test result" | tail -80
  exit 0
fi
O="$RUNNER_TEMP/eden.json"
(cd .. && node v2/tools/import-eden/export/export.ts --template worlds/templates/eden-2026.json --map content/worlds/eden/map.json --out "$O") | tail -2
bin() { cargo test -p worldd --locked --release --lib --no-run 2>&1 | grep -o 'target/release/deps/worldd-[0-9a-f]*' | tail -1; }
b=$(bin); cp "$b" "$RUNNER_TEMP/branch" || exit 1
old; m=$(bin); cp "$m" "$RUNNER_TEMP/main" || exit 1
cmp "$RUNNER_TEMP/main" "$RUNNER_TEMP/branch" && exit 1
for i in 1 2 3; do for w in main branch; do echo "##### $w $i"; EDEN_FACTS=$O "$RUNNER_TEMP/$w" i9213_eden --ignored --nocapture 2>&1 | grep -E "nodes|round|panick" | cut -c1-300; done; done
