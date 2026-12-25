#!/bin/bash
# TRIAL, never merged: R5's scene on this version, three times (seeds of the part), on this machine alone.
set -eo pipefail
seed=${PART##*-}; R=$RUNNER_TEMP/scene; mkdir -p "$R/bin"
npm install -g pnpm@10.27.0 >/dev/null 2>&1; pnpm install --frozen-lockfile --ignore-scripts --reporter=append-only 2>&1 | tail -1
curl -sSfL "https://github.com/caddyserver/caddy/releases/download/v2.10.0/caddy_2.10.0_linux_amd64.tar.gz" -o "$R/caddy_2.10.0_linux_amd64.tar.gz"
curl -sSfL "https://github.com/caddyserver/caddy/releases/download/v2.10.0/caddy_2.10.0_checksums.txt" -o "$R/sums.txt"
(cd "$R" && grep " caddy_2.10.0_linux_amd64.tar.gz$" sums.txt | sha512sum -c -) && tar -xzf "$R/caddy_2.10.0_linux_amd64.tar.gz" -C "$R/bin" caddy
export CADDY=$R/bin/caddy
python3 .github/trial/patch.py
cd v2; export CARGO_PROFILE_RELEASE_DEBUG=line-tables-only
T() { echo "== $1 $(date -u +%T) load $(cut -d' ' -f1 /proc/loadavg)"; }
T build
cargo build --release -p worldd -p gatewayd -p directoryd -p testworld 2>&1 | grep -v "Compiling\|Download" | tail -40
cargo build --release -p assets --bin assets-check 2>&1 | tail -1
v=$(sed -n '/^name = "wasm-bindgen"$/{n;s/^version = "\(.*\)"$/\1/p;}' Cargo.lock)
cargo install wasm-bindgen-cli --version "$v" --locked --root target/tools --quiet
cargo build -p replica --release --target wasm32-unknown-unknown 2>&1 | tail -1
target/tools/bin/wasm-bindgen --target web --out-dir target/wasm-load/pkg target/wasm32-unknown-unknown/release/replica.wasm
mkdir -p "$R/web"; echo '<!doctype html><title>none</title>' > "$R/web/index.html"
export V2_BIN=$PWD/target/release V2_REPLICA_PKG=$PWD/target/wasm-load/pkg SOULS_REPLICA_PKG=$PWD/target/wasm-load/pkg V2_WEB=$R/web TMPDIR=/tmp
cd ..
echo "PROGRAM $(git log -1 --format=%h) worldd $(sha256sum v2/target/release/worldd | cut -c1-16) client $(node -p 'require("./v2/client/release.json").version') cpus $(nproc)"
bad=0
for k in 1 2 3; do
  T "seed $seed$k"
  timeout 900 node .github/trial/scene.mjs "$R/$k" "$seed$k" "${FILTER:-240}" 2>&1 | cut -c1-1800 || {
    bad=1; echo "RED scene $k"; tail -n 5 "$R/$k"/w/run.log "$R/$k"/w/logs/*.log 2>/dev/null | cut -c1-400 || true; }
  log=$R/$k/worldd.log; [ -f "$log" ] || log=$R/$k/w/logs/worldd.log
  { grep -a "TRIAL\|stalled\|ticking again\|sunk" "$log" || echo "no slow tick said"; } | cut -c1-6000 | awk 'NR <= 160' || true
done
T done; exit $bad
