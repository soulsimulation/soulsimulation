# TRIAL, never merged: #10183. Nobody is signed in to GitHub anywhere below.
unset CI GITHUB_ACTIONS GH_TOKEN GITHUB_TOKEN
W=$GITHUB_WORKSPACE BAD=0 T0=$(date +%s) L=$RUNNER_TEMP/logs OUT=$RUNNER_TEMP/out; mkdir -p "$L" "$OUT"; cd "$W"
at() { echo "== $(( $(date +%s) - T0 )) s: $*"; }
free() { df -k "$W" | awk 'NR==2{print int($4/1048576)" GB free"}'; }
bad() { echo "BAD: $*"; BAD=1; }
up() { local n=$1; local t=$(date +%s); while kill -0 $RUN 2>/dev/null && ! grep -q "^$2" "$L/$n.log"; do sleep 1; done
  echo "-- $n: $(( $(date +%s) - t )) s"; grep -E '^(ready|world|copy|soul|page|end|run.sh)' "$L/$n.log" | cut -c1-330; grep -q "^$2" "$L/$n.log" || { tail -25 "$L/$n.log" | cut -c1-500; return 1; }; }
stop() { kill $RUN 2>/dev/null; wait $RUN 2>/dev/null; }
folder() { sed -n 's|^soul  *\(/[^ ]*\)/soul look.*|\1|p' "$L/$1.log"; }
walk() { $1 look | cut -c1-200; local t=$(date +%s); $1 act bank-bench > /dev/null; sleep 2; echo "ON THE WAY: $($1 look | grep -oE 'about [0-9]+ s left' | head -1)"; $1 act bank-bench --wait | tail -1 | cut -c1-160; echo "THERE after $(( $(date +%s) - t )) s"; }
drawn() { at "a picture of the page: $1"; local a=$(sed -n 's|^page  *\(http[^ ]*\).*|\1|p' "$L/$1.log"); node trial/shot.mjs "$a?shot&eye=14,9,24&at=0,1,0" "$OUT/$1.png" || bad "no picture of $1"; }
media() { at "the page's packages and media"; local t=$(date +%s); npm install -g pnpm@10 > /dev/null 2>&1; pnpm install --frozen-lockfile > "$L/pnpm.log" 2>&1 || tail -5 "$L/pnpm.log"; pnpm assets:pull > "$L/assets.log" 2>&1 || tail -5 "$L/assets.log"; echo "$(( $(date +%s) - t )) s"; du -sh node_modules 2>/dev/null; }
uname -sm; (getconf _NPROCESSORS_ONLN); free; gh auth token > /dev/null 2>&1 && bad "gh is signed in" || echo "gh: not signed in"

command -v caddy > /dev/null || brew install caddy > /dev/null 2>&1; caddy version
at "the first copy, engine built here"
v2/tools/dev/run.sh --copy pond-village --port 7500 > "$L/built.log" 2>&1 & RUN=$!
if up built 'end '; then D=$(folder built); "$D/soul" act life:join --wait > /dev/null; walk "$D/soul"; else bad "no copy"; fi; stop
at "one line changed: walking at 1.8 m/s"
sed -i '' '/^pub const WALK/,/^};/s/speed: 1_400_000/speed: 1_800_000/' v2/crates/sim/src/gaits/mod.rs; git diff -- v2 | grep '^[-+] '
v2/tools/dev/run.sh --copy pond-village --port 7600 > "$L/changed.log" 2>&1 & RUN=$!
if up changed 'end '; then D=$(folder changed); "$D/soul" act life:join --wait > /dev/null; walk "$D/soul"; else bad "no changed copy"; fi; stop
free; media; at "the changed copy, drawn"
v2/tools/dev/run.sh --copy pond-village --page --port 7700 > "$L/drawn.log" 2>&1 & RUN=$!
if up drawn 'end '; then "$(folder drawn)/soul" act life:join --wait > /dev/null; drawn drawn; else bad "no drawn copy"; fi; stop
at end; exit $BAD
