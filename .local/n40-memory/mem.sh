#!/usr/bin/env bash
# mem.sh <base folder of a stopped world: w, store> <old bin> <new bin> <old kinds> <new kinds> <out> <times> <way: turn|new>
# As root on a throwaway machine. The repository's own worldd@.service, its 2 GB limit and no swap as they are, serves
# a copy of the world, and the real `deploy` moves it: the earlier release, the new build's first and second start, the
# earlier release after the way back and once more. `new`: only the new build, on a world it made. Each start's memory
# is what sampler.py saw of its group; LIMIT (2G), WAIT (60: seconds a start is watched).
set -uo pipefail
base=$(realpath "$1") OLD=$(realpath "$2") NEW=$(realpath "$3") OK=$(realpath "$4") NK=$(realpath "$5") OUT=$(realpath -m "$6") times=$7 way=$8
here=$(cd "$(dirname "$0")" && pwd) M=/m WAIT=${WAIT:-60} LIMIT=${LIMIT:-2G}
export WORLDS_ROOT=$M/r
mkdir -p "$OUT"
N=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["name"])' "$base/w/world.json")
U=worldd@$N.service D=/etc/systemd/system
install -d "$D/worldd@.service.d" "$D/$U.d" /usr/local/lib/souls
install -m 755 "$NEW/supervisor" /usr/local/lib/souls/supervisor
install -m 644 "$here/worldd@.service" "$D/"
printf '[Service]\nEnvironment=WORLDS_ROOT=%s WORLDD_STORE=folder:%s/store WORLDD_SOCKET=%s/run/%%i.sock BRAIN_MODE=fake\n' "$M/r" "$M" "$M" > "$D/worldd@.service.d/t.conf"
printf '[Service]\nMemoryMax=%s\nEnvironment=WORLD_START_WITHIN_S=600\n' "$LIMIT" > "$D/$U.d/limits.conf"
systemctl daemon-reload
systemctl show "$U" -p MemoryMax -p MemorySwapMax -p MemoryHigh | tr '\n' ' '; echo
python3 "$here/sampler.py" "$OUT" & S=$!
trap 'systemctl stop "$U"; kill $S; journalctl -u "$U" -o short-monotonic --no-pager | sed "s/$N/<world>/g" > "$OUT/journal.txt"' EXIT
show() { systemctl show "$U" -p "$1" --value; }
hold() { python3 - "$OUT/now.json" "$1" "$2" "$3" "$4" "$5" <<'P'
import json, sys
f, label, pid, ready, restarts, code = sys.argv[1:]
all_ = json.load(open(f))
s = all_.get(pid, {})
print("START", json.dumps({"start": label, "ready_s": float(ready), "exit": code, "restarts": int(restarts), **{k: s.get(k) for k in ("must", "must_at_s", "anon", "hwm", "peak", "all", "file", "rest", "max", "oom_kill")}}), flush=True)
killed = {k: v for k, v in all_.items() if v.get("oom_kill")}
if killed: print("KILLED", json.dumps(killed), flush=True)
P
}
# watched <label> <command...>: the command starts the world; its newest start is watched for WAIT s
watched() {
  local label=$1 s=0 pid a b
  shift
  sync; echo 3 > /proc/sys/vm/drop_caches
  "$@" > "$OUT/$label.txt" 2>&1 || s=$?
  a=$(show ExecMainStartTimestampMonotonic) b=$(show ActiveEnterTimestampMonotonic)
  while [ $(($(awk '{print int($1)}' /proc/uptime) - a / 1000000)) -lt "$WAIT" ]; do sleep 1; done
  pid=$(show MainPID)
  hold "$label" "$pid" "$(python3 -c "print(round((${b:-0} - ${a:-0}) / 1e6, 1))")" "$(show NRestarts)" "$s $(show ActiveState)"
  [ "$s" = 0 ] || tail -5 "$OUT/$label.txt" | sed "s/$N/<world>/g" | cut -c1-400
}
moved() { # <label> <deploy's arguments>
  systemd-run --quiet --scope --unit="lbdeploy-$1" -p MemoryAccounting=yes env WORLDS_ROOT="$WORLDS_ROOT" PATH="$PATH" HOME="$HOME" "$NEW/deploy" "${@:2}"
}
there() { "$NEW/worldd" entries stage --dir "$WORLDS_ROOT/worlds/$N" --kinds "$NK" > /dev/null 2>&1 && moved "$1" "$N" "$new" --window-s 10; }
back() { moved "$1" rollback "$N" "$old" --from "$new" --kinds "$OK"; }
new=$(/usr/local/lib/souls/supervisor hash "$NEW/worldd") old=$(/usr/local/lib/souls/supervisor hash "$OLD/worldd")
echo "old $old"; echo "new $new"
echo "world: folder $(du -sm "$base/w" | cut -f1) MB, log $(du -m --apparent-size "$base/w/log" | cut -f1) MB ($(du -m "$base/w/log" | cut -f1) on the disk), $(ls "$base/w" | grep -c '^log.cut$') cut, store $(du -sm "$base/store" 2> /dev/null | cut -f1) MB"
for r in $(seq "$times"); do
  systemctl stop "$U" 2> /dev/null; rm -rf "$M"; mkdir -p "$M/r/worlds" "$M/run" "$M/store"
  cp -a "$base/w" "$M/r/worlds/$N"; [ ! -d "$base/store" ] || cp -a "$base/store/." "$M/store/"
  for d in cache health deploys rehearsals; do mkdir -p "$M/r/$d"; done
  for h in "$old $OLD" "$new $NEW"; do set -- $h; mkdir -p "$M/r/builds/$1"; install -m 755 "$2/worldd" "$M/r/builds/$1/worldd"; done
  systemctl reset-failed "$U" 2> /dev/null
  if [ "$way" = new ]; then
    /usr/local/lib/souls/supervisor pin "$N" "$new" > /dev/null
    watched "$r-new-first" systemctl start "$U"
    watched "$r-new-again" systemctl restart "$U"
    continue
  fi
  /usr/local/lib/souls/supervisor pin "$N" "$old" > /dev/null
  watched "$r-old" systemctl start "$U"
  watched "$r-old-again" systemctl restart "$U"
  watched "$r-new-first" there "$r-there"
  watched "$r-new-again" systemctl restart "$U"
  watched "$r-turned" moved "$r-into" tiles "$N" --into-blocks
  tail -3 "$OUT/$r-turned.txt" | sed "s/$N/<world>/g" | cut -c1-700
  du -sm "$M/r/worlds/$N" "$M/r/worlds/$N/before-blocks" | sed "s/$N/<world>/g"
  watched "$r-turned-again" systemctl restart "$U"
  watched "$r-one-piece" moved "$r-one" tiles "$N" --into-one-piece
  tail -3 "$OUT/$r-one-piece.txt" | sed "s/$N/<world>/g" | cut -c1-500
  watched "$r-old-back" back "$r-back"
  python3 -c 'import json,sys; [print("DEPLOY", k, json.dumps({x: v.get(x) for x in ("must", "peak")})) for k, v in json.load(open(sys.argv[1])).items() if v["group"] != "world"]' "$OUT/now.json"
done
echo ENDED
