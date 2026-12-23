#!/usr/bin/env bash
# #9579, a served world past the end of a busy hour with its objects in a folder: two worlds side by side under the same
# scripted Souls, one by main's folder store and one by this branch's. Trial only.
#   served.sh <bin of main> <bin of the branch>
set -uo pipefail
R=$(git rev-parse --show-toplevel) T=$(mktemp -d /tmp/fs.XXXX) SOULS=40
K=$R/content/kinds F=$R/worlds/templates/pond-village/facts.json
AT=$(node -e 'const [x, z] = JSON.parse(require("fs").readFileSync(process.argv[1])); console.log(`${x / 1000},${z / 1000}`)' "$R/worlds/templates/pond-village/entry.json")
now=$(date -u +%s) next=$(( (now / 3600 + 1) * 3600 ))
echo "now $(date -u +%T), the hour ends in $((next - now)) s"
[ $((next - now)) -ge 480 ] || { echo "too late in this hour for enough events: the next one is used"; next=$((next + 3600)); }
until_hour=$((next - now - 900)); [ "$until_hour" -le 0 ] || sleep "$until_hour"
node "$R/v2/tools/driver/loads.mjs" "mix-$SOULS-even-gene42" --agents $SOULS --seconds $((next - $(date -u +%s) + 150)) --seed 1 --out "$T/schedule.txt" > /dev/null
head -1 "$T/schedule.txt" | cut -c1-200
serve() { # <name> <bin>
  env WORLDD_STORE="folder:$T/$1/store" "$2/worldd" serve --dir "$T/$1/w" --socket "$T/$1/s" --machine machine-a >> "$T/$1/world.log" 2>&1 &
  echo $! > "$T/$1/pid"
  for _ in $(seq 240); do grep -q '^listening' "$T/$1/world.log" && return; sleep 0.5; done
  echo "$1 did not start"; tail -5 "$T/$1/world.log"
}
archive() { node -e 'const a = JSON.parse(require("fs").readFileSync(process.argv[1])).archive; console.log(JSON.stringify(a))' "$T/$1/w/health.json"; }
events() { (cd "$T/$1/store" && find . -path '*history/everyone/events*' -type f | sort | sed 's|.*/history/|history/|'); }
for at in "main $1" "branch $2"; do
  set -- $at
  mkdir -p "$T/$1/d"
  "$2/worldd" seed --facts "$F" --souls $SOULS --at "$AT" --entries "$K" --dir "$T/$1/w" > "$T/$1/seed.log" 2>&1 || { tail -3 "$T/$1/seed.log"; exit 1; }
  serve "$1" "$2"
  "$2/gatewayd" --listen 127.0.0.1:0 --world "$T/$1/s" --tokens "$T/$1/w/tokens" --build 1220 --entries "$T/$1/w/entries" > "$T/$1/gw.log" 2>&1 &
  echo $! > "$T/$1/gwpid"
  for _ in $(seq 60); do grep -q '^listening' "$T/$1/gw.log" && break; sleep 1; done
  A=$(sed -n 's/^listening //p' "$T/$1/gw.log" | head -1)
  "$2/driver" --schedule "$T/schedule.txt" --dir "$T/$1/d" --tokens "$T/$1/w/souls.tokens" --remote "ws://$A" --speech --reconnect > "$T/$1/driver.out" 2>&1 &
  echo $! > "$T/$1/dpid"
  echo "$1: serving since $(date -u +%T)"
done
while [ "$(date -u +%s)" -lt $((next - 20)) ]; do sleep 10; done
for w in main branch; do echo "$w before the hour's end $(date -u +%T): $(archive $w)"; events $w; done
while [ "$(date -u +%s)" -lt $((next + 120)) ]; do sleep 5; done
for w in main branch; do
  echo "$w after the hour's end $(date -u +%T): $(archive $w)"; events $w
  grep -iE "archiver stopped|archive is behind" "$T/$w/world.log" | cut -c1-300 | head -3
done
MAIN=$(archive main) BRANCH=$(archive branch)
for w in main branch; do wait "$(cat "$T/$w/dpid")"; echo "$w driver: $(grep -E '^Acts' "$T/$w/driver.out" | head -1 | cut -c1-240)"; done
B=$2
for w in main branch; do kill -TERM "$(cat "$T/$w/gwpid")"; kill -TERM "$(cat "$T/$w/pid")"; wait "$(cat "$T/$w/pid")"; done
echo "started again, the branch's program on its own folder:"
: > "$T/branch/world.log"
serve branch "$B"; sleep 45
echo "branch, started again $(date -u +%T): $(archive branch)"; events branch
grep -iE "archiver stopped|archive is behind" "$T/branch/world.log" | cut -c1-300 | head -3
kill -TERM "$(cat "$T/branch/pid")"; wait "$(cat "$T/branch/pid")"
H=$(events branch | grep -cE "events/[0-9]+/[0-9]{2}$"); D=$(events branch | grep -cE "events/[0-9]+/\.object$")
[[ $MAIN == *stopped* ]] && echo "control: the archiver on main's folder store has stopped, as #9579 says" || { echo "FAIL: main's archiver did not stop: $MAIN"; exit 1; }
[[ $BRANCH == *current* ]] && [[ $(archive branch) == *current* ]] && [ "$H" -ge 1 ] && [ "$D" -ge 1 ] && echo "PASS: current before and after a restart, and a day and $H of its hours are in the folder" || { echo "FAIL: hours $H, days inside $D, $BRANCH"; exit 1; }
