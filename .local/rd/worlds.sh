#!/usr/bin/env bash
# worlds.sh: two worlds served by the build before, by this one, by it again, and by the one before again; their public
# history after each. Every stage has a folder of its own; nothing is removed.
set -uo pipefail
O=${RUNNER_TEMP:?}/w N=$PWD/head/v2/target/release B=$PWD/a/old/bin
mkdir -p "$O/keep"
"$N/testworld" --out "$O" > /dev/null
F=$(ls "$O"/*.facts.json | head -1)
"$B/worldd" seed --facts "$F" --dir "$O/placed" --souls 10 --at -40,30 2>&1 | tail -1 | cut -c1-200
ls "$O/placed" | tr '\n' ' '; echo
node head/v2/tools/driver/loads.mjs ladder-10-uneven --seconds "${ACT_S:-150}" --out "$O/schedule.txt" > /dev/null
health() { node -e '
  const h = JSON.parse(require("fs").readFileSync(process.argv[1] + "/health.json", "utf8")), s = (v) => JSON.stringify(v ?? null).slice(0, 260);
  console.log("  health: archive", s(h.archive), "export", s(h.history_export), "kept", s(h.history_kept));' "$1" 2>&1 | cut -c1-700; }
minutes() { (cd "$1/history" 2> /dev/null && find bundles -type f ! -name index | sort | xargs -r sha256sum | awk '{print $2, $1}'); }
serve() { # <bin dir> <world> <stage> <acts: 1 or 0> <seconds>
  local W=$O/$2 L=$O/$2.$3.log T=$O/at-$2-$3 p g="" t0 k c
  mkdir -p "$T"; minutes "$W" > "$T/before"; t0=$(date +%s%N)
  "$1/worldd" serve --dir "$W" --socket "$T/w.sock" --store "folder:$O/store" > "$L" 2>&1 & p=$!
  for _ in $(seq 600); do grep -q "listening " "$L" && break; kill -0 $p 2> /dev/null || break; sleep 0.1; done
  echo "STAGE $2 $3: listening after $(( ($(date +%s%N) - t0) / 1000000 )) ms"
  if [ "$4" = 1 ]; then
    "$B/gatewayd" --listen localhost:0 --world "$T/w.sock" --tokens "$W/tokens" --build 1220 > "$T/g.out" 2> "$T/g.log" & g=$!
    for _ in $(seq 100); do grep -q "^listening " "$T/g.out" && break; sleep 0.1; done
    "$B/driver" --schedule "$O/schedule.txt" --dir "$T/run" --tokens "$W/souls.tokens" --speech --remote "ws://$(sed -n 's/^listening //p' "$T/g.out")" 2>&1 | tail -2 | cut -c1-240
  else sleep "$5"; fi
  health "$W"
  echo "  most memory $(awk '/VmHWM/{print int($2/1024)}' /proc/$p/status 2> /dev/null) MB, alive $(kill -0 $p 2> /dev/null && echo yes || echo NO)"
  [ -z "$g" ] || kill "$g"
  kill -TERM $p; wait $p; echo "  ended $?"
  minutes "$W" > "$T/after"
  # The minutes of before are what they were; the last was open, and may be another copy now.
  echo "  minutes before $(wc -l < "$T/before"), now $(wc -l < "$T/after"), of before not there as they were $(comm -23 "$T/before" "$T/after" | wc -l)"
  comm -23 "$T/before" "$T/after" | cut -c1-60 | head -4
  grep -aE "^archive:|public history|goes on without|refus|panick|stopped|worldd serve:" "$L" | cut -c1-240 | sort | uniq -c | head -12
  # What the folder holds is what the store holds.
  (cd "$W/history" && find bundles history -type f) | sort > "$T/files"
  while read -r k; do c=0; while read -r s; do cmp -s "$s" "$W/history/$k" && c=1; done < <(find "$O/store" -type f -path "*/$k"); [ $c = 1 ] || echo "$k"; done < "$T/files" > "$T/apart"
  echo "  files in the folder $(wc -l < "$T/files"), not as in the store $(wc -l < "$T/apart"), waiting $(grep -avc '^souls/history-pending' "$W/history.pending" 2> /dev/null || true)"
  head -3 "$T/apart"
}
keep() { mkdir -p "$O/keep/$1"; cp -r "$O/$1/header" "$O/$1/log" "$O/$1/checkpoints" "$O/keep/$1/"; [ ! -e "$O/$1/log.cut" ] || cp "$O/$1/log.cut" "$O/keep/$1/"; }
serve "$B" placed 1-before 1 0
serve "$N" placed 2-this 1 0
serve "$N" placed 3-this-again 0 20
serve "$B" placed 4-before-again 0 75
serve "$N" placed 5-this 0 20
keep placed
# A fork of it: still, but for what the world does itself.
"$B/worldd" fork --from "$O/placed/checkpoints" --to "$O/a-fork" --through "$(printf 'ab%.0s' {1..16}):1" 2>&1 | tail -2 | cut -c1-300
if [ -f "$O/a-fork/world.json" ]; then
  serve "$B" a-fork 1-before 0 75
  serve "$N" a-fork 2-this 0 75
  serve "$N" a-fork 3-this-again 0 20
  serve "$B" a-fork 4-before-again 0 20
  serve "$N" a-fork 5-this 0 20
  keep a-fork
fi
tar czf "${GITHUB_WORKSPACE:?}/worlds.tgz" -C "$O/keep" .
ls -la "$GITHUB_WORKSPACE/worlds.tgz"
