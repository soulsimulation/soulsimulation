#!/bin/bash
# unit.sh <bin> <facts> : the repo's worldd@.service, unchanged but for its paths, serving the large world: under its own 2 GB, killed once, and under less than its start needs.
set -uo pipefail
B=$(realpath "$1") F=$(realpath "$2") ROOT=$(mktemp -d /tmp/uXXX); export WORLDS_ROOT=$ROOT SOULS_LIB=$ROOT/lib XDG_RUNTIME_DIR=/run/user/$(id -u)
U=$HOME/.config/systemd/user; mkdir -p "$U/worldd@.service.d" "$SOULS_LIB" "$WORLDS_ROOT/worlds" "$ROOT/store"
u() { systemctl --user "$@" 2>&1 | sed "s/${N:-none}/<world>/g"; return "${PIPESTATUS[0]}"; }
install -m 755 "$B/supervisor" "$SOULS_LIB/supervisor"; install -m 644 v2/tools/ops/units/worldd@.service "$U/"
"$B/worldd" seed --facts "$F" --dir "$ROOT/seed" --souls 0 --entries content/kinds > "$ROOT/seed.log" 2>&1 || { tail -5 "$ROOT/seed.log"; exit 1; }
N=$(sed -n 's/.*"name": *"\([0-9a-f-]*\)".*/\1/p' "$ROOT/seed/world.json"); echo "a world of $(du -sm "$ROOT/seed" | cut -f1) MB"; mv "$ROOT/seed" "$WORLDS_ROOT/worlds/$N"; W=worldd@$N.service
H=$("$SOULS_LIB/supervisor" hash "$B/worldd"); mkdir -p "$WORLDS_ROOT/builds/$H"; install -m 755 "$B/worldd" "$WORLDS_ROOT/builds/$H/worldd"; "$SOULS_LIB/supervisor" pin "$N" "$H"
limit() { cat > "$U/worldd@.service.d/t.conf" <<C
[Service]
Environment=WORLDS_ROOT=$WORLDS_ROOT WORLDD_STORE=folder:$ROOT/store WORLDD_SOCKET=$ROOT/w.sock
EnvironmentFile=
ExecStart=
ExecStart=$SOULS_LIB/supervisor launch %i
ExecStartPost=
ExecStartPost=-$SOULS_LIB/supervisor ready %i
ExecStopPost=
ExecStopPost=-$SOULS_LIB/supervisor exited %i
${1:+MemoryMax=$1}
C
u daemon-reload; }
serves() { [ "$(prop ActiveState)" = active ] || { echo "x: not serving"; journalctl --user -u "$W" --no-pager -o cat | grep -a 'worldd serve:\|launch:' | tail -3; exit 1; }; }
prop() { u show -p "$1" --value "$W"; }
mb() { echo $(($1 / 1048576)); }
rec() { sed "s/$N/<world>/g" "$WORLDS_ROOT/health/$N.log" | awk 'NR == 1 {t = $1} {$1 = sprintf("+%.1fs", ($1 - t) / 1000); print "   " $0}'; }
say() { echo "== $*"; }
up() { local t0=$(date +%s%N); u start "$W"; echo "start answered $? after $(( ($(date +%s%N) - t0) / 1000000 )) ms: $(prop ActiveState) $(prop SubState) $(prop Result)"; }
now() { local p=$(prop MainPID); echo "$(prop ActiveState), limit $(prop MemoryMax), most of all $(mb "$(prop MemoryPeak)") MB, most of the process $(($(sed -n 's/VmHWM:[^0-9]*\([0-9]*\).*/\1/p' /proc/$p/status) / 1024)) MB, anonymous now $(($(sed -n 's/RssAnon:[^0-9]*\([0-9]*\).*/\1/p' /proc/$p/status) / 1024)) MB, starts so far $(prop NRestarts)"; }
trap 'u stop "$W"; u reset-failed "$W" 2> /dev/null; rm -rf "$U/worldd@.service.d" "$U/worldd@.service"; journalctl --user -u "$W" --no-pager -o cat 2> /dev/null | sed "s/$N/<world>/g" | grep -v "body slot not" | tail -80 > unit-journal.txt' EXIT
say "the unit as it is (2G)"; limit; up; sleep 60; serves; now; HWM=$(($(sed -n 's/VmHWM:[^0-9]*\([0-9]*\).*/\1/p' /proc/$(prop MainPID)/status) / 1024)) REST=$(($(sed -n 's/RssAnon:[^0-9]*\([0-9]*\).*/\1/p' /proc/$(prop MainPID)/status) / 1024))
say "a second start of the same world"; u restart "$W"; sleep 60; serves; now; HWM=$(($(sed -n 's/VmHWM:[^0-9]*\([0-9]*\).*/\1/p' /proc/$(prop MainPID)/status) / 1024))
say "killed for memory once while it runs (its limit put under what it holds, and back)"; P=$(prop MainPID); u set-property --runtime "$W" MemoryMax=$((REST * 3 / 4))M; for _ in $(seq 100); do [ "$(prop MainPID)" = "$P" ] || break; sleep 0.1; done; u set-property --runtime "$W" MemoryMax=2G; T=$(date +%s%N); for _ in $(seq 600); do [ "$(prop ActiveState)" = active ] && [ "$(prop MainPID)" != "$P" ] && break; sleep 0.1; done; echo "serves again $(( ($(date +%s%N) - T) / 1000000 )) ms after the limit was back"; now; rec
u stop "$W"; sudo true; rm -rf "$XDG_RUNTIME_DIR/systemd/user.control/$W.d"; L=$((HWM * 6 / 10)); say "a limit of $L MB, where its start needs $HWM MB"; "$SOULS_LIB/supervisor" unhold "$N"; limit "${L}M"; T=$(date +%s); up
for _ in $(seq 400); do [ "$(prop ExecMainStatus)" = 76 ] && [ "$(prop ActiveState)" = failed ] && break; sleep 0.5; done; echo "after $(($(date +%s) - T)) s: $(prop ActiveState), exit $(prop ExecMainStatus)"; rec
A=$(grep -c ' start' "$WORLDS_ROOT/health/$N.log"); sleep 45; echo "45 s later: $(($(grep -c ' start' "$WORLDS_ROOT/health/$N.log") - A)) more starts; $("$SOULS_LIB/supervisor" health "$N" | sed "s/$N/<world>/g" | cut -c1-400)"
say "back under 2G, let go by hand"; limit; u reset-failed "$W"; "$SOULS_LIB/supervisor" unhold "$N"; up; sleep 30; now
