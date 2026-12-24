# TRIAL, never merged (#10183): a copy of a world on a Mac of ordinary size, a walk, two pictures of its page. Installs no program.
O=$FARM_DATA/$FARM_LANE; mkdir -p "$O"; T0=$(date +%s); at() { echo "== $(( $(date +%s) - T0 )) s: $*"; }
for p in caddy node pnpm rustup cargo cc; do command -v $p > /dev/null && echo "$p: there" || echo "$p: MISSING"; done
command -v caddy > /dev/null || { echo "no caddy: nothing started"; exit 3; }
at packages; pnpm install --frozen-lockfile > "$O/pnpm.log" 2>&1 || { tail -5 "$O/pnpm.log"; exit 1; }
node tools/entry/prove.mjs content/kinds/kitchen/kettle.json | cut -c1-300
pnpm assets:pull > "$O/assets.log" 2>&1 || tail -5 "$O/assets.log"
at "the copy, engine built here"; v2/tools/dev/run.sh --copy pond-village --page --port 7840 > "$O/run.log" 2>&1 & RUN=$!
trap 'kill $RUN 2> /dev/null; wait $RUN 2> /dev/null' EXIT
while kill -0 $RUN 2> /dev/null && ! grep -q '^end ' "$O/run.log"; do sleep 1; done
grep -q '^end ' "$O/run.log" || { tail -20 "$O/run.log"; exit 1; }
at "ready"; S=$(sed -n 's|^soul  *\(/[^ ]*\)/soul look.*|\1/soul|p' "$O/run.log"); A=$(sed -n 's|^page  *\(http[^ ]*\).*|\1|p' "$O/run.log")
"$S" act life:join --wait | tail -1 | cut -c1-160; w=$(date +%s); "$S" act bank-bench --wait | tail -1 | cut -c1-160; at "walked for $(( $(date +%s) - w )) s"
node trial/pictures.mjs "$A" "$O"; at end
