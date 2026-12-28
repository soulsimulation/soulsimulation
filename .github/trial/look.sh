# How long the second look takes in a world of Eden's size.
set -euo pipefail
X=$RUNNER_TEMP/look; mkdir -p "$X"
node v2/tools/import-eden/export/export.ts --template worlds/templates/eden-2026.json --map content/worlds/eden/map.json --out "$X/eden.json" | tail -2
(cd v2 && cargo build --release --locked -p worldd --bin worldd)
W=$PWD/v2/target/release/worldd
"$W" seed --facts "$X/eden.json" --dir "$X/w" --entries content/kinds --souls 0 --at 38,86 | tail -2
up() {
  "$W" serve --dir "$X/w" > "$X/$1.log" 2>&1 & p=$!
  for _ in $(seq 1 300); do grep -q "listening " "$X/$1.log" && break; kill -0 $p || { cat "$X/$1.log"; exit 1; }; sleep 1; done
  sleep 5; kill $p; wait $p || true; echo "== $1"; cut -c1-300 "$X/$1.log" | head -40
}
up first; cp -r content/kinds "$X/kinds"
python3 - "$X/kinds/vehicles/sailboat.json" <<'P'
import json, sys
p = sys.argv[1]; e = json.load(open(p)); gone = list(e["slots"])[-1]; del e["slots"][gone]; json.dump(e, open(p, "w")); print("without the place", gone)
P
time "$W" entries stage --dir "$X/w" --kinds "$X/kinds" | cut -c1-300
test -d "$X/w/entries.next"
mv "$X/w/entries" "$X/w/entries.before"; mv "$X/w/entries.next" "$X/w/entries"
up second; grep "looked again at who uses what goes, in " "$X/second.log"
