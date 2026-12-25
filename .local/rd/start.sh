#!/usr/bin/env bash
# start.sh <kept world.tgz>: that world started by each build, twice in a row, three times over, each on a fresh copy.
set -uo pipefail
O=${RUNNER_TEMP:?}/k
rows() { node - "$1" <<'N'
const fs = require('fs'), z = require('zlib'), w = process.argv[2], at = w + '/history/bundles';
const size = (f) => { try { return z.inflateRawSync(fs.readFileSync(f), { maxOutputLength: 144 * 1048576 }).length; } catch (e) { return e.code || e.name; } };
let files = 0, over = [], named = [], lost = [];
for (const d of fs.existsSync(at) ? fs.readdirSync(at) : []) {
  for (const f of fs.readdirSync(`${at}/${d}`)) if (!f.startsWith('index')) { files++; if (typeof size(`${at}/${d}/${f}`) !== 'number') over.push(f.slice(0, 24)); }
  let t = ''; try { t = fs.readFileSync(`${at}/${d}/index`, 'latin1'); } catch { continue; }
  for (const m of t.matchAll(/bundles\/(\d+)\/(\d{20})(-[0-9a-f]{64})?/g)) { named.push(m[0]); if (typeof size(`${w}/history/${m[0]}`) !== 'number') lost.push(m[0].slice(0, 40)); }
}
console.log(`   history: ${files} minutes there, too large ${over.length} ${over}, named ${named.length}, named and not readable ${lost.length} ${lost}`);
let h = {}; try { h = JSON.parse(fs.readFileSync(w + '/health.json')); } catch {}
const s = (v) => JSON.stringify(v ?? null).slice(0, 200);
console.log(`   health: saver ${s(h.archive)} export ${s(h.history_export)}`);
N
}
one() { # <build> <copy> <start>
  local A=$O/$2 W L p t0
  W=$(find "$A" -maxdepth 4 -type d -path '*/worlds/*-*-*' | head -1); L=$O/$2.$3.log; mkdir -p "$O/s"; t0=$(date +%s%N)
  "bin/$1/worldd" serve --dir "$W" --socket "$O/s/$2.sock" --store "folder:$(find "$A" -maxdepth 3 -type d -name store | head -1)" > "$L" 2>&1 & p=$!
  for _ in $(seq 900); do grep -q "listening " "$L" && break; kill -0 $p 2> /dev/null || break; sleep 0.1; done
  local up=$(( ($(date +%s%N) - t0) / 1000000 )); local at=$(awk '/VmHWM/{print int($2/1024)}' /proc/$p/status 2> /dev/null)
  sleep 40
  echo "START $2 $3: listening after $up ms (most $at MB by then), most $(awk '/VmHWM/{print int($2/1024)}' /proc/$p/status 2> /dev/null) MB after 40 s more, $(kill -0 $p 2> /dev/null && echo alive || echo ENDED)"
  rows "$W"; grep -aE "public history|too large|goes on without|refus|panick|stopped" "$L" | sed -E 's/[0-9a-f]{32}-[0-9a-f]{32}-[0-9]+/<world>/g' | cut -c1-260 | sort | uniq -c | head -5
  kill -TERM $p 2> /dev/null; wait $p; echo "   ended $?"
}
mkdir -p "$O"
for r in 1 2 3; do for b in base head; do
  mkdir -p "$O/$b-$r"; tar xzf "$1" -C "$O/$b-$r"; [ "$r$b" != 1base ] || (cd "$O/$b-$r" && find . -maxdepth 4 | sed -E 's/[0-9a-f]{32}-[0-9a-f]{32}-[0-9]+/<world>/g' | head -30 | cut -c1-90; rows "$(find . -maxdepth 4 -type d -path '*/worlds/*-*-*' | head -1)")
  for s in 1 2; do one $b $b-$r $s; done
done; done
