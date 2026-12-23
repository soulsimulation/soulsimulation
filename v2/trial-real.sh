#!/bin/bash
# TRIAL, never merged: #9486 on a copy of a world whose stream the program of 0.196 refused. Run from v2/.
# trial-real.sh <folder to copy> [<a 0.196 worldd to read the result>]
set -u
from=$1; reader=${2:-}
cargo build --release --locked -p worldd 2>&1 | tail -3
B=${CARGO_TARGET_DIR:-target}/release/worldd
[ -x "$B" ] || { echo "no worldd at $B"; exit 1; }
D=$(mktemp -d /dev/shm/u-9486-XXXXXX)
trap 'rm -rf "$D"' EXIT
cp -a "$from/world" "$D/world"
rm -f "$D/world/ctl.lock" "$D/world/health.json"
echo "== before: $(ls "$D/world" | tr '\n' ' ')"
echo "== pointer before: $(head -c 300 "$D/world/views/world.json" 2>/dev/null)"
serve() { # <program> <tag> <seconds>
  timeout -s TERM "$3" "$1" serve --dir "$D/world" --socket "$D/w.sock" > "$D/$2.log" 2>&1
  echo "== $2: ended $?; lines $(wc -l < "$D/$2.log")"
  grep -n "public stream\|stream-anew\|set aside\|anew\|listening\|panicked\|error" "$D/$2.log" | cut -c1-400 | head -40
  echo "== $2 record: $(tr '\n' ' ' < "$D/world/stream-anew" 2>/dev/null)"
  echo "== $2 health: $(grep -o '"stream":{[^}]*}' "$D/world/health.json" 2>/dev/null) $(grep -o '"stream_anew":{[^}]*}' "$D/world/health.json" 2>/dev/null)"
  echo "== $2 pointer: $(head -c 300 "$D/world/views/world.json" 2>/dev/null)"
  echo "== $2 beside: $(ls -d "$D"/world/stream-backup* | tr '\n' ' ')"
}
serve "$B" first 420
for a in "$D"/world/stream-backup.aside-*; do [ -d "$a" ] && { echo "== kept $a:"; cat "$a/set-aside.txt" 2>/dev/null | head -5; find "$a" -type f | wc -l; }; done
serve "$B" second 240
if [ -n "$reader" ]; then serve "$reader" reader-0196 240; fi
echo "== done"
