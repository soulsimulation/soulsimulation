#!/bin/bash
# Trial only: the land of a larger template laid into a running world, with where each long tick's time goes.
set -euo pipefail
root=$PWD; export BRAIN_MODE=fake CARGO_INCREMENTAL=0
T=${CARGO_TARGET_DIR:-$root/v2/target}
(cd v2 && cargo build --release --locked -p worldd -p gatewayd -p directoryd -p testworld && cargo build --release --locked -p assets --bin assets-check && cargo build --release --locked -p directoryd --bin register-world) 2>&1 | tail -30
b=$(sed -n '/^name = "wasm-bindgen"$/{n;s/version = "\(.*\)"/\1/p;}' v2/Cargo.lock)
[ -x "$T/tools/bin/wasm-bindgen" ] || (cd v2 && cargo install wasm-bindgen-cli --locked --root "$T/tools" --quiet --version "$b")
(cd v2 && rustup target add wasm32-unknown-unknown && cargo build -p replica --release --target wasm32-unknown-unknown --locked --features vectors) 2>&1 | tail -3
"$T/tools/bin/wasm-bindgen" --target web --out-dir "$T/wasm-load/pkg" "$T/wasm32-unknown-unknown/release/replica.wasm"
rm -rf .local/n6/engine; mkdir -p .local/n6/engine/bin .local/n6/w; for p in worldd gatewayd directoryd testworld assets-check register-world; do cp "$T/release/$p" .local/n6/engine/bin/; done; cp -r "$T/wasm-load/pkg" .local/n6/engine/pkg
export V2_BIN=$root/.local/n6/engine/bin V2_REPLICA_PKG=$root/.local/n6/engine/pkg
pnpm install --frozen-lockfile 2>&1 | tail -3
K=$root/.local/kept; mkdir -p "$K"
if [ ! -s "$K/ext.json" ]; then
  for t in mars-two mars-bombay-beach; do node v2/tools/import-eden/export/export.ts --template worlds/templates/$t.json --map content/worlds/mars/map.json --out .local/import-eden/$t.facts.json | cut -c1-300; done
  node v2/tools/import-eden/export/about.ts --template worlds/templates/mars-bombay-beach.json --world dev --out .local/n6/w/about.json | cut -c1-300
  node .local/n6/export-of.mjs .local/import-eden/mars-two.facts.json old | cut -c1-300
  node .local/n6/export-of.mjs .local/import-eden/mars-bombay-beach.facts.json new | cut -c1-300
  node tools/worlds/extend/extend.mjs make --name bombay-beach --from .local/n6/w/old.world.json --to .local/n6/w/new.world.json --about .local/n6/w/about.json --without eden:cafe_terrace/eden:chair --without eden:ground_paint/eden:floor --out .local/n6/w/ext.json | cut -c1-1500
  cp .local/n6/w/ext.json .local/import-eden/mars-two.facts.json "$K/"
else mkdir -p .local/import-eden; cp "$K/ext.json" .local/n6/w/; cp "$K/mars-two.facts.json" .local/import-eden/; fi
for r in ${RUNS:-1 2}; do
  rm -rf ".local/n6/w/land$r"; node .local/n6/land.mjs "land$r" 2>&1 | cut -c1-900 || true
  echo "== laps of run $r"; grep -h "LAPS\|ground-whole\|panicked" ".local/n6/w/land$r/logs/worldd.log" | cut -c1-1500 || true
done
