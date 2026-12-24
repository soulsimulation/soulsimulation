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

PATH=$(bash .github/scripts/install-caddy.sh):$PATH
# Waits until no program of the copy is left, up to 30 s, and says how long that took.
gone() { local t=$(date +%s%N); for i in $(seq 300); do [ -e "$1" ] || { echo "folder gone after $(( ($(date +%s%N) - t) / 1000000 )) ms"; return 0; }; sleep 0.1; done; return 1; }
at "1. the page's own commands, then Ctrl-C to the whole group as a terminal sends it"
sed -n '/^### A first copy without a build/,/^### What a creator does/p' docs/development.md | sed -n '/^```sh/,/^```/p' | grep -v '^```' > "$RUNNER_TEMP/first.sh"
setsid env --default-signal=INT bash "$RUNNER_TEMP/first.sh" > "$L/kit.log" 2>&1 & RUN=$!
up kit 'end ' || bad "no copy from the kit"; D=$(folder kit); "$D/soul" act life:join --wait > /dev/null; walk "$D/soul"
ls -d "$D"; G=$(ps -o pgid= -p "$(pgrep -f 'tools/dev/run.sh --copy' | head -1)" | tr -d ' '); echo "group $G"; kill -INT -- "-$G"; gone "$D" || bad "folder left 30 s after Ctrl-C"
sleep 1; pgrep -fa 'worldd|gatewayd|directoryd|caddy run' && bad "a program is left" || echo "no program left"
at "2. a world that stays: its folder copied while stopped, and gone back to"
export V2_BIN="$PWD/.local/kit/bin/linux-x64" V2_REPLICA_PKG="$PWD/.local/kit/lib"; M=$RUNNER_TEMP/my-world
world() { v2/tools/dev/run.sh --dir "$M" --facts worlds/templates/pond-village/facts.json --port 7700 > "$L/$1.log" 2>&1 & RUN=$!; up "$1" 'world ' && sleep 3; }
at_now() { curl -fsS "$(sed -n 's|^world  *\(http[^ ]*\).*|\1|p' "$L/$1.log")v1/bootstrap" | cut -c1-300; echo; }
world s1 && at_now s1 || bad s1; stop; cp -a "$M" "$M.before"; echo "copied $(du -sh "$M.before" | cut -f1)"
world s2 && at_now s2 || bad s2; stop; mv "$M" "$M.after"; cp -a "$M.before" "$M"
world s3 && at_now s3 || { bad s3; tail -5 "$L/s3.log"; }; stop
at "3. a feature of two commits, taken with the range the page names"
O=$RUNNER_TEMP/official; git clone -q https://github.com/soulsimulation/soulsimulation.git "$O"
for f in a b; do git clone -q "$O" "$RUNNER_TEMP/$f"; git -C "$RUNNER_TEMP/$f" remote rename origin official; git -C "$RUNNER_TEMP/$f" config user.name nobody; git -C "$RUNNER_TEMP/$f" config user.email nobody@example.invalid; git -C "$RUNNER_TEMP/$f" switch -q -c our-core "$(git -C "$O" rev-parse HEAD~5)"; done
cd "$RUNNER_TEMP/a"; git switch -q -c feature; for n in 1 2; do echo "$n" > "feature-$n.txt"; git add .; git commit -qm "feature, part $n"; done
cd "$RUNNER_TEMP/b"; git fetch -q "$RUNNER_TEMP/a" feature; git cherry-pick official/main..FETCH_HEAD > /dev/null || bad "cherry-pick"; git log --format=%s -3
git fetch -q official; git merge -q --no-edit official/main || bad merge; echo "official commits missing: $(git rev-list --count HEAD..official/main); own commits kept: $(git log --format=%s official/main..HEAD | grep -c 'feature, part')"
cd "$W"
at "4. the client's test named.test.mjs with the kit"
git clone -q --depth 1 https://github.com/soulsimulation/soul.git "$RUNNER_TEMP/soul"; cd "$RUNNER_TEMP/soul"; npm ci --ignore-scripts > /dev/null 2>&1; npm run kit 2>&1 | tail -1; mkdir -p "$RUNNER_TEMP/r/h"
env HOME="$RUNNER_TEMP/r/h" SOULS_HOME="$RUNNER_TEMP/r/h/.souls" node tools/test.mjs src/creator/named.test.mjs > "$L/named1.log" 2>&1 || bad "named.test.mjs fails with the kit"; grep -E '^(✖|not ok|(ℹ|#) (tests|pass|fail|skipped))' "$L/named1.log"
at end; exit $BAD
