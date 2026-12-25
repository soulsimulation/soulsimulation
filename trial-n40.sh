# A page left open, with released clients playing, while its world is turned.
set -uo pipefail
new=$PWD; old=$RUNNER_TEMP/old; keep=$new/v2/target/older-one
git worktree add -q --detach "$old" v0.197 || exit 1
export CARGO_INCREMENTAL=0
mkdir -p "$keep"
[ -x "$keep/worldd" ] || { (cd "$old/v2" && CARGO_TARGET_DIR=$RUNNER_TEMP/old-target cargo build --release --locked -p worldd --bin worldd) && cp "$RUNNER_TEMP/old-target/release/worldd" "$keep/" && rm -rf "$RUNNER_TEMP/old-target"; } || exit 1
rustup target add wasm32-unknown-unknown
(cd v2 && cargo build --release --locked -p worldd -p gatewayd -p directoryd -p testworld && cargo build --release --locked -p assets --bin assets-check && cargo build --release --locked -p directoryd --bin register-world &&
  cargo install wasm-bindgen-cli --locked --root target/tools --quiet --version "$(sed -n '/^name = "wasm-bindgen"$/{n;s/^version = "\(.*\)"$/\1/p;}' Cargo.lock)" &&
  cargo build -p replica --release --target wasm32-unknown-unknown --locked --features vectors &&
  target/tools/bin/wasm-bindgen --target web --out-dir target/wasm-load/pkg target/wasm32-unknown-unknown/release/replica.wasm) || exit 1
sha256sum "$keep/worldd" v2/target/release/worldd
npm install -g pnpm@10 --silent && pnpm install --frozen-lockfile --silent && timeout 840 pnpm assets:pull --quiet --set web,runtime && pnpm --filter web build > "$RUNNER_TEMP/kept/web.log" 2>&1 && pnpm build:viewer > "$RUNNER_TEMP/kept/viewer.log" 2>&1 || { tail -30 "$RUNNER_TEMP"/kept/*.log; exit 1; }
export V2_REPLICA_PKG=$new/v2/target/wasm-load/pkg SOULS_REPLICA_PKG=$new/v2/target/wasm-load/pkg
npm ci --prefix v2/web --no-audit --no-fund --silent && (cd v2/web && npx vite build --logLevel warn) || exit 1
export PLAYWRIGHT_BROWSERS_PATH=$RUNNER_TEMP/pw-browsers
pnpm --filter @souls/web exec playwright install --with-deps --only-shell chromium > "$RUNNER_TEMP/kept/pw.log" 2>&1 || { tail -20 "$RUNNER_TEMP/kept/pw.log"; exit 1; }
PATH="$(bash .github/scripts/install-caddy.sh):$PATH"; export PATH
# The world is seeded by the older program from its own entries.
rm -rf content/kinds && cp -R "$old/content/kinds" content/kinds
failed=0
for run in small:released small:own large:own; do
  size=${run%:*}; lib=${run#*:}; name=$size-$lib
  timeout 1500 node page-over.mjs "$size" "$new" "$keep/worldd" "$old" /tmp/po-$name "$lib" 2>&1 | tee "$RUNNER_TEMP/kept/page-$name.txt"; [ "${PIPESTATUS[0]}" = 0 ] || failed=1
  mkdir -p "$RUNNER_TEMP/kept/$name"; cp /tmp/po-$name/*.png "$RUNNER_TEMP/kept/$name/" 2>/dev/null; cp -r /tmp/po-$name/s/world/logs "$RUNNER_TEMP/kept/$name/logs" 2>/dev/null
done
exit $failed
