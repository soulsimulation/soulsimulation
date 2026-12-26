# The page's run on a hosted machine: $IN holds the files sent along, $IN/out what comes back.
set -e
T() { echo "step: $1 $(date +%T)"; }
OUT=$IN/out; mkdir -p "$OUT"; D=$FARM_DATA/$FARM_LANE
export TMPDIR=/tmp/page-$$; mkdir -p "$TMPDIR"
mkdir -p $D/assets
export BRAIN_MODE=fake SIM_ASSETS_CACHE=$D/assets GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=gc.auto GIT_CONFIG_VALUE_0=0
q() { "$@" > "$IN/step.log" 2>&1 || { tail -30 "$IN/step.log"; echo "step: FAILED: $*"; exit 1; }; }
T packages; q pnpm install --frozen-lockfile --store-dir "$D/pnpm-store" --reporter=append-only
q pnpm --filter @souls/web exec playwright install --with-deps chromium
T media; q node tools/assets/pull.mjs --set web,runtime --quiet
T engine; node v2/tools/dev/engine-build.mjs --env > "$IN/engine.env" 2> "$IN/step.log" || { tail -40 "$IN/step.log"; exit 1; }; export $(cat "$IN/engine.env")
T patch; python3 "$IN/patch.py"
T page; q pnpm build
T engine-page; W=$PWD/v2/web; [ -d "$W/node_modules" ] || q npm ci --prefix "$W" --no-audit --no-fund
(cd "$W" && V2_PAGE_INPUTS=$W/node_modules/.page-build/inputs.json q npx vite build --logLevel warn && node "$W/../tools/dev/page-reuse.mjs" record "$W/dist" "$V2_REPLICA_PKG")
T client; [ -d "$D/soul" ] || q git clone -q https://github.com/soulsimulation/soul "$D/soul"
(cd "$D/soul" && q git fetch -q origin && q git checkout -q -f --detach "$SOUL" && q npm ci --no-audit --no-fund && q node tools/kit.mjs fetch)
# the client release the page serves, by the checkout's own pin (pin.mjs checks its hash): no gh is needed
PV=$(node -p 'JSON.parse(require("fs").readFileSync("v2/client/release.json","utf8")).version'); ls .local/soul-releases/soul-client-$PV-*.tar > /dev/null 2>&1 || {
  q curl -fsSL --retry 2 -o "$D/soul-client-$PV.tar" "https://github.com/soulsimulation/soul/releases/download/v$PV/soul-client-$PV.tar"; export SOUL_RELEASE_FROM=$D/soul-client-$PV.tar; }
export SOUL_CLIENT_SRC=$D/soul/src PAGE_LINE=$IN/line.mjs
T templates; (cd v2 && CARGO_PROFILE_RELEASE_DEBUG=0 q cargo build --release --locked -p templates --target-dir "$D/templates"); export TEMPLATES=$D/templates/release/templates
T bodies; node -e "import(\"./tools/playtest/lib/preset-media.mjs\").then((m) => m.presetMedia(console.log))" || true; if node v2/tools/import-body/presets.ts --out "$IN/bodies" > "$IN/bodies.log" 2>&1; then export BODIES=$IN/bodies; else tail -5 "$IN/bodies.log"; echo "step: no body catalogue: Wren wears none"; fi
mkdir -p tools/look-proof "$IN/w"; cp "$IN/link.mjs" tools/look-proof/link.mjs; T run; node --max-old-space-size=4000 tools/look-proof/link.mjs "$OUT" "$IN/w"
T done
