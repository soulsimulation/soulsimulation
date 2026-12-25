# TRIAL, never merged (#9142): what the film's world needs, on a Mac that has node, pnpm, cargo and the browser. Installs no program.
set -e; O=$FARM_DATA/$FARM_LANE; mkdir -p "$O"; T0=$(date +%s); at() { echo "SETUP $(( $(date +%s) - T0 )) s: $*"; }
export SIM_ASSETS_CACHE=$O/assets SOULS_REPLICA_PKG=$O/${1:-engine}/lib
[ -x "$O/${1:-engine}/bin/worldd" ] && [ -f "$O/${1:-engine}/lib/replica.js" ] || { echo "no engine: build it first"; exit 1; }
pnpm install --frozen-lockfile > "$O/install.log" 2>&1 || { tail -20 "$O/install.log"; exit 1; }; at packages
node tools/assets/pull.mjs --quiet --set web,runtime; at media
pnpm --filter web build > "$O/web.log" 2>&1 || { tail -20 "$O/web.log"; exit 1; }; at page
pnpm build:viewer > "$O/viewer.log" 2>&1 || { tail -20 "$O/viewer.log"; exit 1; }; at people
npm ci --prefix v2/web --no-audit --no-fund > "$O/v2web.log" 2>&1 && (cd v2/web && V2_REPLICA_PKG=$SOULS_REPLICA_PKG npx vite build --logLevel warn) || { tail -20 "$O/v2web.log"; exit 1; }; at "the engine's page"
node -e 'const { chromium } = require(require.resolve("@playwright/test", { paths: ["apps/web"] })); const { existsSync } = require("fs"); const p = chromium.executablePath(); console.log("BROWSER", p.split("/").slice(-6).join("/"), existsSync(p))'
