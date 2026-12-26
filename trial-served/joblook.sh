set -euo pipefail
T() { echo "m1: $1 $(date +%T)"; }
root=$PWD; export BRAIN_MODE=fake CARGO_INCREMENTAL=0 SIM_ASSETS_CACHE=$HOME/souls-farm/data/assets GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=gc.auto GIT_CONFIG_VALUE_0=0
O=$FARM_DATA/$FARM_LANE; mkdir -p "$O"; export TMPDIR=/tmp/m1-l18s-$$; mkdir -p "$TMPDIR"
W=$root/.local/l18s; mkdir -p "$W/w"; cp "$IN"/*.mjs "$W/"
T packages; pnpm install --frozen-lockfile --store-dir "$HOME/souls-farm/data/pnpm-store" --reporter=append-only > "$O/pnpm.log" 2>&1 || { tail -20 "$O/pnpm.log"; exit 1; }
T media; node tools/assets/pull.mjs --set runtime --quiet > "$O/pull.log" 2>&1 || tail -5 "$O/pull.log"
T engine; node v2/tools/dev/engine-build.mjs --env > "$O/engine.env" 2> "$O/engine.log" || { tail -40 "$O/engine.log"; exit 1; }; export $(cat "$O/engine.env"); cat "$O/engine.env" | cut -c1-20
[ "${BUILD_ONLY:-}" = 1 ] && { T built; exit 0; }
[ -f "$O/eden.json" ] || node v2/tools/import-eden/export/export.ts --map content/worlds/eden/map.json --out "$O/eden.json" 2>&1 | tail -3
[ -f "$O/bombay.json" ] || node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-bombay-beach.json --map content/worlds/mars/map.json --out "$O/bombay.json" 2>&1 | tail -3
chmod +x "$IN/frontdoor.cjs"; export ENGINE=$W/none CADDY=$IN/frontdoor.cjs; bad=0
for w in $WORLDS; do export FACTS=$O/$w.json; T "run $w"; N=look$(date +%H%M%S); node "$W/look.mjs" "$N" 2>&1 | cut -c1-900 | tee "$O/look-$w.txt" || true; grep -Eq "the look .*ticks|LOOK round" "$O/look-$w.txt" || { echo "NOT MEASURED: $w"; bad=1; }
L=$W/w/$N/logs/worldd.log; grep -n "edit-check\|panicked" "$L" | tail -12 | cut -c1-400 || true; cp "$L" "$O/worldd-$w.log" || true; done
T done; exit $bad
