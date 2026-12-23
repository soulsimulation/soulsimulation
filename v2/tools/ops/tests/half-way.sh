#!/usr/bin/env bash
# A release that stops half way, on this machine alone: three throwaway worlds on the earlier release, the real
# `release.sh move` with the new build's real worldd, gatewayd, deploy and gateway-upgrade, no systemd and no directory.
# World a is the canary. World b's rehearsal fails (its world.json is away). World c's new build dies when it serves.
#   move 1: a moves, b keeps its build, c is taken back and the move stops there; the gateways are the earlier ones.
#   c mended, move 2: only c moves; it stops for b, still before the gateways. Move 3, nothing changed: the same stop.
#   Souls act on a and c, on the new build, through the EARLIER gateway.
#   b's unit disabled, move 4: it ends without b; the gateways are the new ones. Souls act on b, on the earlier build,
#   through the NEW gateway.
#   b mended and enabled, move 5: b moves, and Souls act on all three.
#   All three taken back by `release.sh rollback`, the gateways left. Then c is archived (its fence, its unit stopped)
#   and a world d stands there as a placement on the earlier build leaves one; not by the real placing and archiving
#   programs, which need a directory. Move 6: a, b and d move, c stays as it is.
#   The gateways of a, b and d put back by hand, a taken back, move 7 of the same release: which gateways run is
#   printed, not asked. Its mark for the gateways removed, move 8: they are the new build's.
#
#   half-way.sh <the new build's checkout> <the earlier release's checkout> <a short empty folder>
#
# Each move's output is kept as <folder>/move-<n>.txt. The last line says `half-way: well` or `half-way: NOT well`.
# Needs node and pnpm (the release's own tool for the page's looks is part of the bundle).
set -euo pipefail
[ $# -eq 3 ] || { echo "usage: half-way.sh <new checkout> <earlier checkout> <a short empty folder>" >&2; exit 2; }
new=$(cd "$1" && pwd) old=$(cd "$2" && pwd)
mkdir -p "$3"
D=$(cd "$3" && pwd)
said="new $(git -C "$new" rev-parse HEAD), earlier $(git -C "$old" rev-parse HEAD)"
sha=$(git -C "$new" rev-parse HEAD)
yes=0 no=0 acted=0 status=0
finish() {
  local s=$? f
  touch "$D/down"
  for f in "$D"/units/*.loop "$D"/units/*.pid; do [ -f "$f" ] && kill "$(cat "$f")" 2> /dev/null || true; done
  [ "$s" -eq 0 ] || echo "half-way: NOT well: $said"
}
trap finish EXIT
ask() { # <question> <what was seen> <command...>: yes when the command succeeds
  local q=$1 seen=$2
  shift 2
  if "$@" > /dev/null 2>&1; then echo "ASK yes: $q ($seen)"; yes=$((yes + 1)); else echo "ASK no: $q ($seen)"; no=$((no + 1)); fi
}

unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR CARGO_BUILD_BUILD_DIR
for b in worldd gatewayd; do
  if [ ! -x "$old/v2/target/release/$b" ]; then (cd "$old/v2" && cargo build --release --locked -p "$b" --bin "$b"); fi
done
cd "$new/v2"
cargo build --release --locked -p worldd -p gatewayd -p supervisor -p driver -p testworld --bins
cargo build --release --locked -p ops --bin deploy --bin gateway-upgrade
t=$new/v2/target/release o=$old/v2/target/release
(cd "$new" && pnpm install --frozen-lockfile --filter '@souls/world-compiler...' > "$D/pnpm.txt" 2>&1) || { tail -5 "$D/pnpm.txt"; exit 1; }
mkdir -p "$D"/{data/run,data/worlds/worlds,data/t,etc,lib,units-etc,caddy,units,shim,real,bins,page,pkg,client,seed}
install -m 755 "$t/worldd" "$D/real/worldd"

# The service manager's part: a unit is a loop that starts its program again 100 ms after it ends, but for exit 75.
cat > "$D/shim/systemctl" << 'SH'
#!/usr/bin/env bash
set -u
U=${HALF:?}/units u=none
for a in "$@"; do case $a in worldd@* | souls-gateway@*) u=${a%.service} ;; esac; done
echo "$(date -u +%T) systemctl $*" >> "$U/systemctl.log"
alive() { local p; p=$(cat "$U/$u.pid" 2> /dev/null) && [ -n "$p" ] && kill -0 "$p" 2> /dev/null; }
stop() {
  local l p
  l=$(cat "$U/$u.loop" 2> /dev/null || true) p=$(cat "$U/$u.pid" 2> /dev/null || true)
  [ -z "$l" ] || kill "$l" 2> /dev/null
  if [ -n "$p" ]; then
    kill "$p" 2> /dev/null
    for _ in $(seq 300); do kill -0 "$p" 2> /dev/null || break; sleep 0.1; done
    kill -9 "$p" 2> /dev/null
  fi
  : > "$U/$u.loop"
  : > "$U/$u.pid"
}
start() {
  local l
  l=$(cat "$U/$u.loop" 2> /dev/null || true)
  if [ -n "$l" ] && kill -0 "$l" 2> /dev/null; then return 0; fi
  echo 0 > "$U/$u.restarts"
  : > "$U/$u.pid"
  setsid bash -c '
    U=$1 u=$2 n=0 i=${2#*@}
    while [ ! -f "$HALF/down" ]; do
      case $u in
        worldd@*) env "WORLDD_SOCKET=$HALF/data/run/$i.sock" "$HALF/lib/supervisor" launch "$i" & ;;
        *) args=$(sed -n "s/^GATEWAYD_ARGS=//p" "$HALF/etc/gateway-$i.env"); "$HALF/lib/gatewayd" $args & ;;
      esac
      echo $! > "$U/$u.pid"
      s=0; wait $! || s=$?
      echo "$s" > "$U/$u.status"
      [ "$s" != 75 ] || { : > "$U/$u.loop"; exit 0; }
      n=$((n + 1)); echo $n > "$U/$u.restarts"
      sleep 0.1
    done' _ "$U" "$u" >> "$U/$u.out" 2>&1 < /dev/null &
  echo $! > "$U/$u.loop"
  for _ in $(seq 100); do [ -s "$U/$u.pid" ] && return 0; sleep 0.01; done
}
case $1 in
  daemon-reload) ;;
  is-active) alive ;;
  is-enabled) if [ "$(cat "$U/$u.enabled" 2> /dev/null)" = no ]; then echo disabled; exit 1; fi; echo enabled ;;
  restart) stop; start ;;
  start) start ;;
  stop) stop ;;
  show)
    v=
    case " $* " in *" --value "*) v=1 ;; esac
    for a in "$@"; do
      a=${a#--property=}
      case $a in
        ActiveState) if alive; then x=active; else x=inactive; fi ;;
        ExecMainStatus) if alive; then x=0; else x=$(cat "$U/$u.status" 2> /dev/null || echo 0); fi ;;
        NRestarts) x=$(cat "$U/$u.restarts" 2> /dev/null || echo 0) ;;
        *) continue ;;
      esac
      if [ -n "$v" ]; then echo "$x"; else echo "$a=$x"; fi
    done ;;
  *) exit 1 ;;
esac
SH
chmod 755 "$D/shim/systemctl"
export HALF=$D WORLDS_ROOT=$D/data/worlds PATH=$D/shim:$PATH BRAIN_MODE=fake

# The machine: the earlier release's gateway in place, three worlds seeded and pinned on its worldd.
install -m 755 "$t/supervisor" "$D/lib/supervisor"
install -m 755 "$o/gatewayd" "$D/lib/gatewayd"
was=$("$D/lib/supervisor" hash "$o/worldd")
mkdir -p "$D/data/worlds/builds/$was"
install -m 755 "$o/worldd" "$D/data/worlds/builds/$was/worldd"
"$t/testworld" --out "$D/seed" > /dev/null
facts=$(find "$D/seed" -name '*.facts.json' | head -1)
declare -A W PORT
n=0
place() { # <1>: a world of the earlier release, seeded, pinned and started
  local i=$1 w
  # a world's id is made of this name
  sed "s#\"world\":\"testworld/seed-1\"#\"world\":\"half-way-$i\"#" "$facts" > "$D/seed/$i.json"
  "$o/worldd" seed --facts "$D/seed/$i.json" --dir "$D/seed/$i" --entries "$old/content/kinds" --souls 2 > "$D/seed/$i.txt" 2>&1 \
    || { tail -5 "$D/seed/$i.txt"; exit 1; }
  w=$(sed -n 's/.*"name": *"\([0-9a-f-]*\)".*/\1/p' "$D/seed/$i/world.json")
  W[$i]=$w PORT[$i]=$((7600 + n)) n=$((n + 1))
  mv "$D/seed/$i" "$D/data/worlds/worlds/$w"
  mkdir -p "$D/data/t/$i"
  cp "$D/data/worlds/worlds/$w/tokens" "$D/data/t/$i/tokens"
  "$D/lib/supervisor" pin "$w" "$was" > /dev/null
  echo "GATEWAYD_ARGS=--listen localhost:${PORT[$i]} --world $D/data/run/$w.sock --tokens $D/data/t/$i/tokens --build 1220 --entries $D/data/worlds/worlds/$w/entries" > "$D/etc/gateway-$w.env"
  systemctl start "worldd@$w.service"
  systemctl start "souls-gateway@$w.service"
}
for i in a b c; do place "$i"; done

[ "$(printf '%s\n' "${W[@]}" | sort -u | wc -l)" -eq 3 ] || { echo "three worlds need three ids"; exit 1; }

# The release: real programs, but a worldd that dies when it serves c while the file c-dies says so; stand-ins for what
# a machine without a directory never runs.
cat > "$D/bins/worldd" << SH
#!/bin/sh
# generation-bad:
if [ "\$1" = serve ] && [ -z "\${WORLDD_REHEARSAL:-}" ] && [ "\$(cat "$D/c-dies")" = yes ]; then
  case "\$*" in *"${W[c]}"*) echo "planted: dies when it serves" >&2; exit 1 ;; esac
fi
exec "$D/real/worldd" "\$@"
SH
echo no > "$D/c-dies"
install -m 755 "$t/gatewayd" "$t/deploy" "$t/gateway-upgrade" "$D/bins/"
tools=$(sed -n 's/^TOOLS=(\(.*\))$/\1/p' "$new/v2/tools/ops/release/release.sh")
[ -n "$tools" ] || { echo "release.sh names no tools"; exit 1; }
for b in directoryd $tools; do [ -f "$D/bins/$b" ] || printf '#!/bin/sh\nexit 0\n' > "$D/bins/$b"; done
chmod 755 "$D"/bins/*
echo '<!doctype html>' > "$D/page/index.html"
echo 'export function initSync() {}' > "$D/pkg/replica.js"
printf '\0asm\1\0\0\0' > "$D/pkg/replica_bg.wasm"
echo '{"version": "1.0.0"}' > "$D/client/release.json"
cat > "$D/client/pin.mjs" << 'JS'
import { mkdirSync, writeFileSync } from 'node:fs';
const out = process.argv[process.argv.indexOf('--out') + 1];
mkdirSync(out, { recursive: true });
writeFileSync(`${out}/eden.mjs`, '// client');
writeFileSync(`${out}/soul.mjs`, `import { mkdirSync, writeFileSync } from 'node:fs';
const at = process.env.SOULS_HOME + '/bin/client/1.0.0-0123456789abcdef/src/mcp';
mkdirSync(at, { recursive: true });
writeFileSync(at + '/server.mjs', 'export function mcpService() {}');
`);
writeFileSync(`${out}/soul-client.json`, '{"version": "1.0.0"}');
JS
rs=$new/v2/tools/ops/release/release.sh
export RELEASE_DATA=$D/data RELEASE_LIB=$D/lib RELEASE_ETC=$D/etc RELEASE_UNITS=$D/units-etc RELEASE_CADDY_ETC=$D/caddy
export RELEASE_ROUTES=$D/routes.json RELEASE_SERVICES='' RELEASE_WINDOW_S=10
bash "$rs" bundle "$D/bundle" "$sha" 0.0.1 "$D/bins" "$D/page" "$D/client" "$D/pkg" > "$D/bundle.txt" 2>&1 || { tail -15 "$D/bundle.txt"; exit 1; }
bash "$rs" stage "$D/bundle" > "$D/stage.txt" 2>&1 || { tail -15 "$D/stage.txt"; exit 1; }

now=$("$D/lib/supervisor" hash "$D/bins/worldd")
# worlds by letter, kinds left out
letters() { sed "s/${W[a]}/a/g;s/${W[b]}/b/g;s/${W[c]}/c/g;s/${W[d]:-no-such-world}/d/g;s/eden:[a-z0-9_]*/<kind>/g"; }
program() { sha256sum < "/proc/$(cat "$D/units/$1.pid")/exe" 2> /dev/null || echo none; }
build() { # which build world <1> really runs: the program of its unit's process
  case $(program "worldd@${W[$1]}") in
    "$(sha256sum < "$o/worldd")") echo earlier ;;
    "$(sha256sum < "$t/worldd")") echo new ;;
    *) echo none ;;
  esac
}
gateway() { # which gateway answers for world <1>
  case $(program "souls-gateway@${W[$1]}") in
    "$(sha256sum < "$o/gatewayd")") echo earlier ;;
    "$(sha256sum < "$t/gatewayd")") echo new ;;
    *) echo none ;;
  esac
}
pinned() { # which build world <1>'s pin names: what its next start runs
  case $("$t/deploy" pinned "${W[$1]}" 2> /dev/null) in
    "$was") echo earlier ;;
    "$now") echo new ;;
    *) echo none ;;
  esac
}
stands() { echo "worlds $(build a) $(build b) $(build c); gateways $(gateway a) $(gateway b) $(gateway c); pins $(pinned a) $(pinned b) $(pinned c)"; }
where() { # <when> <the worlds' builds> <the gateways' builds> [the builds their pins name, when others]
  local s
  s=$(stands)
  ask "$1: the worlds run $2, their pins name ${4:-$2}, their gateways are $3" "$s" test "$s" = "worlds $2; gateways $3; pins ${4:-$2}"
}
move() { # <n>: its status in $status, its output in move-<n>.txt with the worlds by letter
  status=0
  bash "$D/data/releases/$sha/release.sh" move "$sha" "${W[a]}" 2>&1 | letters > "$D/move-$1.txt" || status=$?
  echo "--- move $1: exit $status"
  grep -E '^(move:|refused|moved:|Kept|NotDeployed|RolledBack|warn)' "$D/move-$1.txt" | cut -c1-230 || true
}
deployed() { grep -oE '^move: deploy [abcd]' "$D/move-$1.txt" | sed 's/.* //' | tr '\n' ' ' || true; }
acts() { # <when> <world>: two Souls of it say something and one starts a walk, through its gateway
  acted=$((acted + 1))
  local d=$D/acts-$acted r
  mkdir -p "$d"
  printf '# half way\n1000 0 say eden:say\n2000 1 say eden:say\n3000 0 walk eden:walk\n' > "$d/schedule"
  timeout 120 "$t/driver" --schedule "$d/schedule" --dir "$d/run" --tokens "$D/data/worlds/worlds/${W[$2]}/souls.tokens" \
    --remote "localhost:${PORT[$2]}" --speech > "$D/acts-$acted.txt" 2>&1 || true
  r=$(node -e 'const r = JSON.parse(require("fs").readFileSync(process.argv[1], "utf8")); console.log(`done ${r.receipts}, under way ${r.unfinished}, refused ${JSON.stringify(r.refusedBy)}`)' "$d/run/report.json" 2>&1 | grep -E '^(done|Error)' | head -1 || true)
  ask "$1: Souls of $2 say something and start a walk ($(build "$2") world, $(gateway "$2") gateway)" "$r" grep -qxE '(done 3, under way 0|done 2, under way 1), refused \{\}' <<< "$r"
}
up() { for _ in $(seq 300); do [ -S "$D/data/run/${W[$1]}.sock" ] && return 0; sleep 0.1; done; return 1; }
for i in a b c; do up "$i" || echo "world $i did not start"; done
sleep 3
where "before" "earlier earlier earlier" "earlier earlier earlier"
acts "before" a

mv "$D/data/worlds/worlds/${W[b]}/world.json" "$D/b-world.json"
echo yes > "$D/c-dies"
move 1
ask "move 1 stops with a refusal that names c" "exit $status" grep -q '^refused: release.deploy-failed: c ' "$D/move-1.txt"
ask "move 1: b keeps its build, its rehearsal failed" "move-1.txt" grep -q '^move: b keeps its build: its rehearsal failed' "$D/move-1.txt"
ask "move 1: c is taken back by itself" "move-1.txt" grep -q '^RolledBack' "$D/move-1.txt"
where "after move 1" "new earlier earlier" "earlier earlier earlier"
for i in a b c; do acts "after move 1" "$i"; done
systemctl restart "worldd@${W[c]}.service"
sleep 5
where "c, taken back, started again" "new earlier earlier" "earlier earlier earlier"
acts "c, taken back, started again" c

echo no > "$D/c-dies"
move 2
ask "move 2 deploys b and c only" "$(deployed 2)" test "$(deployed 2)" = "b c "
ask "move 2 stops with a refusal that names b" "exit $status" grep -q '^refused: release.deploy-failed: b kept their build' "$D/move-2.txt"
where "after move 2" "new earlier new" "earlier earlier earlier"
for i in a c; do acts "after move 2" "$i"; done

move 3
ask "move 3, nothing changed, is the same stop" "$(deployed 3), exit $status" test "$(deployed 3) $status" = "b  3"
where "after move 3" "new earlier new" "earlier earlier earlier"

# The operator's way on: b's unit disabled, so the release leaves it as it is, running.
echo no > "$D/units/worldd@${W[b]}.enabled"
move 4
ask "move 4 ends without b" "exit $status" test "$status" = 0
where "after move 4" "new earlier new" "new earlier new"
systemctl restart "souls-gateway@${W[b]}.service"
sleep 2
where "b's gateway started again" "new earlier new" "new new new"
for i in a b c; do acts "after move 4" "$i"; done

echo yes > "$D/units/worldd@${W[b]}.enabled"
mv "$D/b-world.json" "$D/data/worlds/worlds/${W[b]}/world.json"
move 5
ask "move 5 moves b alone" "$(deployed 5), exit $status" test "$(deployed 5) $status" = "b  0"
where "after move 5" "new new new" "new new new"
for i in a b c; do acts "after move 5" "$i"; done

# The release taken back, with the earlier release staged beside it for its library, as a machine has it.
before=$D/data/releases/earlier
mkdir -p "$before/reseed"
echo "{\"programs\":[{\"name\":\"worldd\",\"hash\":\"$was\"}]}" > "$before/manifest.json"
cp -R "$old/content/kinds" "$before/reseed/kinds"
status=0
bash "$D/data/releases/$sha/release.sh" rollback "$was" "$now" "${W[a]}" "${W[b]}" "${W[c]}" 2>&1 | letters > "$D/back.txt" || status=$?
echo "--- taken back: exit $status"
grep -E '^(rollback:|refused|rolled back|warn)' "$D/back.txt" | cut -c1-230 || true
ask "the release is taken back" "exit $status" test "$status" = 0
where "taken back" "earlier earlier earlier" "new new new"
for i in a b c; do acts "taken back" "$i"; done

place d
up d || echo "world d did not start"
systemctl stop "worldd@${W[c]}.service"
mkdir -p "$D/etc/placement-data/archived"
echo archived > "$D/etc/placement-data/archived/${W[c]}"
sleep 3
acts "placed after the way back" d
move 6
ask "move 6 moves a, b and d" "$(deployed 6), exit $status" test "$(deployed 6 | tr ' ' '\n' | sort | tr -d '\n') $status" = "abd 0"
where "after move 6" "new new none" "new new new" "new new earlier"
ask "after move 6: d runs the new build and is pinned so" "$(build d) $(pinned d)" test "$(build d) $(pinned d)" = "new new"
for i in a b d; do acts "after move 6" "$i"; done

gateways() { echo "$(gateway a) $(gateway b) $(gateway d)"; }
rel=$D/data/releases/$sha status=0
"$rel/bin/gateway-upgrade" "$o/gatewayd" "${W[a]}" "${W[b]}" "${W[d]}" --lib "$D/lib" 2>&1 | letters > "$D/gateways-back.txt" || status=$?
ask "the gateways of a, b and d are put back" "exit $status, $(gateways)" test "$status $(gateways)" = "0 earlier earlier earlier"
bash "$rel/release.sh" rollback "$was" "$now" "${W[a]}" 2>&1 | letters > "$D/back-a.txt" || true
ask "a alone is taken back" "$(build a) $(build b) $(build d)" test "$(build a) $(build b) $(build d)" = "earlier new new"
move 7
ask "move 7 moves a alone" "$(deployed 7), exit $status" test "$(deployed 7) $status" = "a  0"
echo "FOUND: gateways put back by hand, then the same release moved again: exit $status, a, b and d have $(gateways); it said: $(grep -E '^move: (the gateway already|gateway-upgrade)' "$D/move-7.txt" | cut -c1-80)"
rm -f "$rel/moved/gateway"
move 8
ask "the release's mark for the gateways removed, move 8 puts the new ones on" "exit $status, $(gateways)" test "$status $(gateways)" = "0 new new new"
for i in a b d; do acts "after move 8" "$i"; done
[ "$no" -eq 0 ] || { echo "half-way: $no questions answered no"; exit 1; }
echo "half-way: well: $said; $yes yes"
