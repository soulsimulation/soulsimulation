#!/usr/bin/env bash
# TRIAL, never merged (#10182): the film's parts, each a job of its own: tools | page | engine | wasm | film <scene>.
set -uo pipefail
export BRAIN_MODE=fake HUSKY=0
KEEP="$FARM_DATA/$FARM_LANE"; mkdir -p "$KEEP"
T=v2/target
case "$1" in
tools)
  for t in caddy ffmpeg wasm-bindgen node pnpm rustup cargo jq; do printf '%s: ' "$t"; command -v "$t" > /dev/null && echo yes || echo no; done
  node -v; pnpm -v; rustup target list --installed; df -h . | tail -1; ls "$KEEP" ;;
page)
  pnpm install --frozen-lockfile > "$KEEP/install.log" 2>&1 || { tail -30 "$KEEP/install.log"; exit 1; }
  { pnpm assets:pull --quiet --set web,runtime && pnpm --filter web build && pnpm build:viewer; } > "$KEEP/page.log" 2>&1 || { tail -40 "$KEEP/page.log"; exit 1; }
  ls apps/web/dist | head -3 ;;
engine)
  cd v2 && cargo build --release --locked -q -p worldd -p gatewayd -p directoryd -p testworld && cargo build --release --locked -q -p assets --bin assets-check && cargo build --release --locked -q -p directoryd --bin register-world && ls target/release | head -20 ;;
film)
  export V2_BIN="$PWD/$T/release" SOULS_REPLICA_PKG="$PWD/$T/wasm-load/pkg"
  node .github/trial/film/line.mjs "${@:2}"; c=$?
  cp .local/film-"$2"/*.mp4 "$KEEP"/ 2>/dev/null; ls -la "$KEEP"; exit $c ;;
esac
