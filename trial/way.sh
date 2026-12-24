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

if [ "$(uname)" = Darwin ]; then
  for p in caddy rustup cargo cc; do command -v $p || echo "no $p"; done; command -v caddy > /dev/null || brew install caddy > /dev/null 2>&1; caddy version
  at "MAC: the first copy, engine built here"
  v2/tools/dev/run.sh --copy pond-village --port 7500 > "$L/built.log" 2>&1 & RUN=$!
  if up built 'end '; then D=$(folder built); "$D/soul" act life:join --wait | tail -1 | cut -c1-200; walk "$D/soul"; else bad "no copy on a Mac"; fi; stop
  free; du -sh v2/target .local ~/.rustup ~/.cargo 2>/dev/null
  media; at "MAC: the same, drawn"
  v2/tools/dev/run.sh --copy pond-village --page --port 7600 > "$L/drawn.log" 2>&1 & RUN=$!
  if up drawn 'end '; then "$(folder drawn)/soul" act life:join --wait > /dev/null; drawn drawn; else bad "no drawn copy"; fi; stop
  free; at end; exit $BAD
fi

PATH=$(bash .github/scripts/install-caddy.sh):$PATH
at "1. the page's own commands for a first copy without a build"
sed -n '/^### A first copy without a build/,/^### What a creator does/p' docs/development.md | sed -n '/^```sh/,/^```/p' | grep -v '^```' > "$RUNNER_TEMP/first.sh"; cat "$RUNNER_TEMP/first.sh"
sh "$RUNNER_TEMP/first.sh" > "$L/kit.log" 2>&1 & RUN=$!
if up kit 'end '; then D=$(folder kit); "$D/soul" act life:join --wait | tail -1 | cut -c1-200; walk "$D/soul"; else bad "no copy from the kit"; fi
pkill -TERM -P $RUN; stop; ls -d "$D" 2>/dev/null && bad "folder left"
media; at "the kit's copy, drawn"
sed 's/pond-village$/pond-village --page/' "$RUNNER_TEMP/first.sh" | tail -1 > "$RUNNER_TEMP/page.sh"
sh "$RUNNER_TEMP/page.sh" > "$L/kit-page.log" 2>&1 & RUN=$!
if up kit-page 'end '; then "$(folder kit-page)/soul" act life:join --wait > /dev/null; drawn kit-page; else bad "no drawn copy from the kit"; fi
pkill -TERM -P $RUN; stop

at "2. the client's test named.test.mjs, without the kit and with it"
git clone -q --depth 1 https://github.com/soulsimulation/soul.git "$RUNNER_TEMP/soul"; cd "$RUNNER_TEMP/soul"; npm ci --ignore-scripts > /dev/null 2>&1; mkdir -p "$RUNNER_TEMP/r/h"
env HOME="$RUNNER_TEMP/r/h" SOULS_HOME="$RUNNER_TEMP/r/h/.souls" SOULS_TEST_ROOT="$RUNNER_TEMP/r" node --import=./test/guard.mjs --test src/creator/named.test.mjs > "$L/named0.log" 2>&1; grep -E '^(✖|ℹ (pass|fail))|Cannot find' "$L/named0.log" | cut -c1-260 | sort | uniq -c
npm run kit 2>&1 | tail -1
env HOME="$RUNNER_TEMP/r/h" SOULS_HOME="$RUNNER_TEMP/r/h/.souls" node tools/test.mjs src/creator/named.test.mjs > "$L/named1.log" 2>&1 || bad "named.test.mjs fails with the kit"; grep -E '^(✖|ℹ (pass|fail))' "$L/named1.log"; cd "$W"

at "3. two forks and the official one: three folders here, nothing on GitHub"
t=$(date +%s); git clone -q https://github.com/soulsimulation/soulsimulation.git "$RUNNER_TEMP/official"; echo "whole clone $(( $(date +%s) - t )) s, $(du -sh "$RUNNER_TEMP/official" | cut -f1)"
O=$RUNNER_TEMP/official A=$RUNNER_TEMP/fork-a B=$RUNNER_TEMP/fork-b
for f in "$A" "$B"; do git clone -q "$O" "$f"; git -C "$f" remote rename origin official; git -C "$f" config user.name nobody; git -C "$f" config user.email nobody@example.invalid; done
OLD=$(git -C "$O" log --format=%H -- v2/crates | sed -n 4p); echo "both forks begin at $OLD, $(git -C "$O" rev-list --count "$OLD"..HEAD) commits behind the official core"
for f in "$A" "$B"; do git -C "$f" switch -q -c our-core "$OLD"; done
at "fork A makes a feature: walking twice as fast"
git -C "$A" switch -q -c faster-walk; (cd "$A" && sed -i '/^pub const WALK/,/^};/s/speed: 1_400_000/speed: 2_800_000/' v2/crates/sim/src/gaits/mod.rs && git commit -qam "Souls walk at 2.8 m/s" && git show --stat --oneline HEAD | tail -2)
S=$RUNNER_TEMP/seat; mkdir -p "$S"; soul() { env HOME="$S" SOULS_HOME="$S/.souls" BRAIN_MODE=fake node "$S/soul.mjs" "$@"; }
world() { ( cd "$B" && exec v2/tools/dev/run.sh --dir "$RUNNER_TEMP/my-world" --facts "$B/worlds/templates/pond-village/facts.json" --port 7700 ) > "$L/$1.log" 2>&1 & RUN=$!; up "$1" 'world ' && sleep 3; }
at "fork B's own world, which stays: first start, its first build"
if world b1; then ADDR=$(sed -n "s|^world  *\\(http[^ ]*\\).*|\\1|p" "$L/b1.log"); BASE=${ADDR%/w/*}; curl -fsS "${ADDR}soul.mjs" -o "$S/soul.mjs"
  CODE=$(soul pair "$ADDR" --name Pip | tail -1 | node -p 'JSON.parse(require("fs").readFileSync(0)).code'); curl -fsS -X POST -H 'content-type: application/json' -d "{\"code\":\"$CODE\",\"confirm\":true,\"test_person\":\"Ada\"}" "$BASE/v1/pair/approve" | cut -c1-200; echo
  soul start | tail -1 | cut -c1-200; soul act life:join --wait | tail -1 | cut -c1-200; walk soul; soul act walk:0,0 --wait | tail -1 | cut -c1-120; else bad b1; fi; stop
at "B takes A's feature over"
git -C "$B" fetch -q "$A" faster-walk && git -C "$B" cherry-pick FETCH_HEAD 2>&1 | head -2
if world b2; then soul start | tail -1 | cut -c1-200; walk soul; soul act walk:0,0 --wait | tail -1 | cut -c1-120; else bad b2; fi; stop
at "B catches up with the official core, its own change kept"
git -C "$B" fetch -q official && git -C "$B" merge --no-edit official/main 2>&1 | tail -2; git -C "$B" log --oneline -3; grep -A2 'pub const WALK' "$B/v2/crates/sim/src/gaits/mod.rs"
if world b3; then soul start | tail -1 | cut -c1-200; walk soul; else bad b3; fi; soul quit | tail -1 | cut -c1-120; stop
at "back to the official core: the feature undone"; git -C "$B" log --format=%s -1 --grep 'Souls walk'; git -C "$B" diff --stat official/main | tail -2
free; du -sh "$B" "$RUNNER_TEMP/my-world"; at end; exit $BAD
