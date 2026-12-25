#!/usr/bin/env bash
# TRIAL, never merged (#4932): the outing on a hosted machine, from the repository's root. CLIENT and ROUNDS from outside.
set -euo pipefail
T() { echo "== $1 $(date +%T)"; }; export BRAIN_MODE=fake HUSKY=0 OUT="$PWD/.local/out/outing"; mkdir -p "$PWD/.local/out"
T engine; cd v2
cargo build --release --locked -p worldd -p gatewayd -p directoryd -p testworld 2>&1 | tail -3
cargo build --release --locked -p assets --bin assets-check 2>&1 | tail -1; cargo build --release --locked -p directoryd --bin register-world 2>&1 | tail -1
bindgen=$(sed -n '/^name = "wasm-bindgen"$/{n;s/^version = "\(.*\)"$/\1/p;}' Cargo.lock)
cargo install wasm-bindgen-cli --version "$bindgen" --locked --root target/tools --quiet
cargo build -p replica --release --target wasm32-unknown-unknown --locked --features vectors 2>&1 | tail -1
target/tools/bin/wasm-bindgen --target web --out-dir target/wasm-load/pkg target/wasm32-unknown-unknown/release/replica.wasm
cd ..; export V2_BIN="$PWD/v2/target/release" V2_REPLICA_PKG="$PWD/v2/target/wasm-load/pkg"; export SOULS_REPLICA_PKG=$V2_REPLICA_PKG
T outing; c=0; node --max-old-space-size=4000 .github/trial/outing.mjs || c=$?
rm -rf "$OUT"/homes/*/.souls/*.sock 2>/dev/null || true; find "$OUT" -type s -delete || true; T done; exit $c
