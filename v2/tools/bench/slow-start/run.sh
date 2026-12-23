#!/bin/bash
# #8398's measurements, run inside a farm job: run.sh <arm> <what>; the checkout is the build under test.
set -uo pipefail
ARM=$1 WHAT=$2 M=$(cd "$(dirname "$0")" && pwd) REPO=$PWD
export RUSTC_WRAPPER=${RUSTC_WRAPPER:-}
OUT=$(mktemp -d "${TMPDIR:-/tmp}/s8398.XXXXXX") || exit 1
gcc -O2 -shared -fPIC -o "$OUT/slowdisk.so" "$M/slowdisk.c" -ldl -lm -lpthread || exit 1
cd v2
echo "== $ARM $(git rev-parse HEAD) $(date -Is) load $(cut -d' ' -f1-3 /proc/loadavg)"
case $WHAT in
  table|kill)
    cargo build -q -p worldd -p templates || exit 1
    B=$CARGO_TARGET_DIR/debug
    timeout 3000 python3 -I "$M/starts.py" "$B/worldd" "$B/templates" "$OUT/slowdisk.so" "$REPO" "$OUT" "$WHAT" "$ARM" ;;
  suites) # suites <arm> suites <copies> <repeat>
    N=$3 REP=$4
    BIN=$(cargo test -p worldd --test edit_served --no-run --message-format=json 2>/dev/null | python3 -Ic '
import json,sys
for l in sys.stdin:
    try: d=json.loads(l)
    except ValueError: continue
    if d.get("executable") and d.get("target",{}).get("name")=="edit_served": print(d["executable"])' | tail -1)
    [ -x "$BIN" ] || { echo "no test binary"; exit 1; }
    cd crates/worldd
    L=${FARM_DATA:-$OUT}/s-8398/$ARM-$REP; mkdir -p "$L"
    pids=() temps=()
    for i in $(seq 1 "$N"); do
      T=$(mktemp -d /tmp/s8.XXXX) || exit 1; temps+=("$T")
      SD_SYNC_MS=${SYNC_MS:-1400} SD_RENAME_MS=${RENAME_MS:-700} SD_TAIL=$REP-$i SD_SIGMA=${SIGMA:-1.3} SD_START_UNTIL=1 \
        LD_PRELOAD=$OUT/slowdisk.so TMPDIR=$T timeout 3300 "$BIN" --test-threads=${THREADS:-8} > "$L/$i.log" 2>&1 & pids+=($!)
    done
    for s in $(seq 1 300); do
      sleep 60; echo "$(date +%T) load $(cut -d' ' -f1-3 /proc/loadavg)"
      alive=0; for p in "${pids[@]}"; do kill -0 "$p" 2>/dev/null && alive=1; done; [ $alive = 0 ] && break
    done
    for i in $(seq 1 "$N"); do
      wait "${pids[$((i-1))]}"; echo "suite $i exit $? $(grep -a '^test result' "$L/$i.log")"
      echo "   ok $(grep -ac '\.\.\. ok$' "$L/$i.log") failed $(grep -ac '\.\.\. FAILED$' "$L/$i.log") no-listening $(grep -ac 'no line "listening' "$L/$i.log")"
    done
    for t in "${temps[@]}"; do rm -rf "${t:?}"; done
    grep -ah '\.\.\. FAILED$' "$L"/*.log | sort | uniq -c
    grep -ah -A1 'panicked at' "$L"/*.log | grep -av 'panicked at\|^--' | cut -c1-160 | sort | uniq -c | sort -rn | head -20 ;;
esac
echo "== end $(date -Is) load $(cut -d' ' -f1-3 /proc/loadavg)"
rm -rf "$OUT"
