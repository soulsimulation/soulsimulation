#!/bin/bash
# Trial, never merged: town-day.sh rehearsed on a made-up machine laid by the repository's own install, with real units: a world
# made by 0.197 (its ground in one piece), moved to this build as a release does, the installed programs of 0.158 beside it.
set -uo pipefail
T=$PWD BIN=$1 PAGE=$2; t0=$SECONDS bad=0
D=/var/lib/souls L=/usr/local/lib/souls E=/etc/souls DIR=http://127.0.0.1:7310 SHA=$(git rev-parse HEAD~0)
say() { echo "STEP +$((SECONDS - t0))s $*"; }
yes() { echo "YES  $*"; }
nay() { echo "NO   $*"; bad=$((bad + 1)); }
expect() { local want=$1 what=$2; shift 2; "$@" > /tmp/out 2>&1; local s=$?; sed 's/^/     /' /tmp/out | cut -c1-600; if { [ "$want" = ok ] && [ $s = 0 ]; } || { [ "$want" = no ] && [ $s != 0 ]; }; then yes "$what (exit $s)"; else nay "$what (exit $s)"; fi; }
refuses() { local why=$1 what=$2; shift 2; "$@" > /tmp/out 2>&1; local s=$?; sed 's/^/     /' /tmp/out | cut -c1-600; if [ $s != 0 ] && grep -qE "$why" /tmp/out; then yes "refused: $what"; else nay "$what: not refused for its reason (exit $s)"; fi; }

say "the machine, as the repository's install lays it"
sudo ln -sf "$(command -v node)" /usr/bin/node; sudo ln -sf "$(command -v node)" /usr/local/bin/node; sudo mkdir -p /etc/caddy
node v2/client/pin.mjs served --out /tmp/client > /dev/null || nay "no served client"
bash v2/tools/ops/install.sh bundle "$T/.local/install" "$BIN" "$PAGE" "" /tmp/client | tail -1
sudo env PATH="$PATH" bash .local/install/install.sh apply --from "$T/.local/install" > /tmp/apply 2>&1; say "install: exit $?, $(grep -c '^did' /tmp/apply) changes"; tail -2 /tmp/apply
if true; then
  # the live machine: the programs no release lays are those of 9 December (v0.158 is the nearest tag)
  for p in supervisor deploy register-world import-world; do sudo install -m 755 "$T/bin-old/$p" "$L/$p"; done; sudo install -m 755 "$T/bin-old/templates" "$L/publish-template"
  say "laid over it, from v0.158: supervisor deploy register-world import-world publish-template"
fi
sudo sed -i 's#--public-url https://soul.game#--public-url http://127.0.0.1:7320 --test-sign-in#' $E/directory.args
sudo sed -i "s#^DIRECTORYD_ARGS=.*#& --pairing $D/directory/pairing.sqlite#" $E/directory.args   # by hand on a real machine too: the install leaves it out
BUILD=$(sudo node -p 'JSON.parse(require("fs").readFileSync("/etc/souls/placement.json")).build')
sudo install -d -o souls -g souls "$D/worlds/builds/$BUILD"; sudo install -m 755 "$BIN/worldd" "$D/worlds/builds/$BUILD/worldd"
printf 'WORLDD_STORE=folder:%s\nWORLDD_MACHINE=one\nBRAIN_MODE=fake\n' "$D/worlds/directory" | sudo tee $E/directory.env > /dev/null
sudo touch "$D/worlds/release.lock"   # a real machine has it from its releases
sudo mkdir -p "$D/releases/$SHA/reseed"; sudo cp -R content/kinds "$D/releases/$SHA/reseed/kinds"
printf '{"commit":"%s","version":"0.199.0","artifacts":[\n{"name":"worldd","hash":"%s","bytes":1}\n]}\n' "$SHA" "$BUILD" | sudo tee "$D/releases/$SHA/manifest.json" > /dev/null
# the front door's map, with a stand-in for the launcher's site map
sudo useradd --system simworlds; sudo mkdir -p /srv/sim-worlds; sudo mkdir -p /srv/sim-worlds/production/v2 /srv/sim-worlds/production/tools
sudo cp -R v2/tools /srv/sim-worlds/production/v2/; sudo cp -R tools/world-launcher tools/lib /srv/sim-worlds/production/tools/
sed 's/@@PRODUCTION_PORT@@/7399/' v2/tools/ops/proxy/souls-routes.service | sudo tee /etc/systemd/system/souls-routes.service > /dev/null
node -e 'require("http").createServer((q,r)=>r.end("<urlset></urlset>")).listen(7399,"127.0.0.1")' & launcher=$!
echo '{"schema":"souls/world-routes/1","worlds":{}}' | sudo tee "$D/routes/worlds.json" > /dev/null; sudo chown souls:souls "$D/routes/worlds.json"
sudo systemctl daemon-reload; sudo systemctl start souls-directory souls-origin souls-host; sleep 3
post() { curl -sS -m 20 -H 'content-type: application/json' -d "$2" "$DIR$1"; }
who() { post /v1/account/test-sign-in "{\"name\":\"$1\"}" | node -p 'JSON.parse(require("fs").readFileSync(0)).principal'; }
OWNER=$(who Ada) STRANGER=$(who Bea); [[ $OWNER =~ ^[0-9a-f]{32}:[0-9]+$ ]] || { nay "no made-up owner: $OWNER"; sudo journalctl -n 20 --no-pager -u souls-directory; exit 1; }

mask() { sed -E 's/[0-9a-f]{32}/<id>/g'; }
TOWN=mars-college-2027 REL=$D/releases/$SHA NEW=$BUILD
sudo install -d "$REL/bin"; sudo install -m 755 "$BIN/deploy" "$REL/bin/deploy"
OLD=$("$BIN/supervisor" hash "$T/bin-197/worldd"); sudo install -d -o souls -g souls "$D/worlds/builds/$OLD"; sudo install -m 755 "$T/bin-197/worldd" "$D/worlds/builds/$OLD/worldd"
say "two worlds, as they are on the real machine: made by 0.197 and served by it, then moved by this release's own deploy"
port=7501
for n in alpha $TOWN; do
  t=pond-village; [ $n = $TOWN ] || t=empty
  node -e 'const f=require("fs"),j=JSON.parse(f.readFileSync(process.argv[1]));f.writeFileSync(process.argv[2],JSON.stringify({world:"made-up-"+process.argv[3],...j}))' "at-197/worlds/templates/$t/facts.json" "/tmp/$n.json" "$n"
  "$T/bin-197/worldd" seed --facts "/tmp/$n.json" --souls 0 --at 0,0 --entries at-197/content/kinds --dir "/tmp/$n" --creator "${OWNER/:/-}" > "/tmp/$n.log" 2>&1 || nay "seed $n: $(tail -2 "/tmp/$n.log")"
  i=$(sed -n 's/.*"name": *"\([0-9a-f-]*\)".*/\1/p' "/tmp/$n/world.json")
  sudo env WORLDS_ROOT=$D/worlds $L/supervisor pin "$i" "$OLD"; sudo env PATH="$PATH" bash $L/ops/place-world.sh "/tmp/$n" --port $port --build "$OLD" > /tmp/place 2>&1 || nay "place $n: $(tail -2 /tmp/place)"
  sudo touch "$D/worlds/worlds/$i/tokens"; sudo chown -R souls:souls "$D/worlds"; sudo systemctl daemon-reload; sudo systemctl start "worldd@$i" "souls-gateway@$i" || sudo journalctl -n 8 --no-pager -o cat -u "worldd@$i" | mask
  sudo env DIRECTORYD_WORLD_STORE=$D/worlds/directory $L/register-world $n --instance "$i" --creator "$OWNER" --authority $E/placement-data/authority.json > /dev/null
  for _ in $(seq 60); do sudo test -f "$D/worlds/worlds/$i/views/world.json" && break; sleep 1; done
  s=$(sudo sed -n 's/.*"stream": *"\([^"]*\)".*/\1/p' "$D/worlds/worlds/$i/views/world.json")
  sudo -u souls node --input-type=module -e 'const {updateWorldRoute}=await import(process.argv[1]);const [,,f,w,i,p,s]=process.argv;await updateWorldRoute(f,w,{canonical:true,gateway:`http://127.0.0.1:${p}`,stream:`/s/w/${i}/${s}`,history:`/s/w/${i}/history/`})' "$L/ops/proxy/route-config.mjs" "$D/routes/worlds.json" $n "$i" $port "$s"
  port=$((port + 1)); W=$i
done
sudo chown -R souls:souls "$D/worlds"; sleep 15
as() { sudo env PATH="$PATH" TOWN_PAGE=http://127.0.0.1:7398/ "$@"; }
BUCKET=1; town() { as TOWN_NO_BUCKET=$BUCKET bash "$T/.local/n39/town-day.sh" "$SHA" "$@"; }
refuses "the wrong commit, or the release left it behind" "a world that still runs the build from before" town blocks
sudo -u souls env MALLOC_ARENA_MAX=2 "$D/worlds/builds/$NEW/worldd" entries stage --dir "$D/worlds/worlds/$W" --kinds "$REL/reseed/kinds" 2>&1 | tail -1 | cut -c1-200 | mask
expect ok "the release moves it" sudo env WORLDS_ROOT=$D/worlds "$REL/bin/deploy" "$W" "$NEW" --window-s 10
sudo node "$T/.local/n39/page.mjs" /srv/sim-worlds/production/tools "$D/routes/worlds.json" "$L/client" $TOWN > /tmp/page.log 2>&1 & sleep 3; tail -3 /tmp/page.log
# its things and its ground, as the world's own program reads them from the disk (the deploy compares every field itself)
sums() { sudo sha256sum $E/cutover-binding.json | cut -c1-16; }
say "THE OLD PROGRAMS: what the installed deploy makes of it"
expect no "the installed deploy, of 0.158, does not know tiles" sudo env WORLDS_ROOT=$D/worlds $L/deploy tiles "$W"
say "WHAT IT REFUSES"
refuses "no .*bin/deploy" "a commit that is no release here" as bash "$T/.local/n39/town-day.sh" 1111111111111111111111111111111111111111 check
refuses "do room first" "blocks before room" town blocks
refuses "raised nothing" "room-back before room" town room-back
refuses "switched nothing off" "views-back before views" town views-back
sudo flock -x "$D/worlds/release.lock" sleep 6 & sleep 1; refuses "a release is running" "beside a release" town check; sleep 6
say "CHECK"; expect ok "check" town check; b0=$(sums)
say "ROOM, back, and again"
expect ok "room" town room; expect ok "room once more" town room
[ "$(systemctl show "worldd@$W" -p MemoryMax --value)" = 3221225472 ] && yes "3 GB in the unit" || nay "$(systemctl show "worldd@$W" -p MemoryMax --value)"
expect ok "room-back" town room-back; [ "$(systemctl show "worldd@$W" -p MemoryMax --value)" = 2147483648 ] && yes "2 GB again" || nay "$(systemctl show "worldd@$W" -p MemoryMax --value)"
expect ok "room" town room; sudo systemctl daemon-reexec; sleep 2; sudo rm -rf "/run/systemd/system.control/worldd@$W.service.d"; sudo systemctl daemon-reload
[ "$(systemctl show "worldd@$W" -p MemoryMax --value)" = 3221225472 ] && yes "3 GB from the file alone, as after a machine's start" || nay "$(systemctl show "worldd@$W" -p MemoryMax --value)"
say "BLOCKS"
BUCKET=''; refuses "does not go on" "blocks where the world has no bucket" town blocks; BUCKET=1   # this machine has none; from here on it says so
expect ok "blocks" town blocks; [ "$(sudo sh -c "ls $D/worlds/worlds/$W" | grep -c before-blocks)" = 1 ] && yes "the copy before-blocks lies in its folder" || nay "no copy"
refuses "in blocks already" "blocks once more" town blocks; expect ok "state" town state
expect ok "one-piece, the way back" town one-piece; refuses "in one piece" "one-piece once more" town one-piece
refuses "tiles.copy-there" "blocks again with the first copy still there" town blocks
expect ok "the copy taken away" sudo env WORLDS_ROOT=$D/worlds "$REL/bin/deploy" tiles "$W" --remove-copy
expect ok "blocks again" town blocks
say "VIEWS, back, and again"
expect ok "views" town views; sudo grep -c staticDir $E/cutover-binding.json | sed 's/^/     folders left in the binding: /'; sudo stat -c '     %U:%G %a' $E/cutover-binding.json
refuses "nothing to do" "views once more" town views
expect ok "views-back" town views-back; [ "$(sums)" = "$b0" ] && yes "the binding is to the letter as before" || { nay "the binding differs"; sudo diff "$D/town-day/$TOWN/cutover-binding.before.json" $E/cutover-binding.json; }
expect ok "views" town views; tail -3 /tmp/page.log; expect ok "state" town state
if [ $bad != 0 ]; then sudo journalctl --no-pager -n 60 -u "worldd@$W" -o cat | mask | cut -c1-240; fi
kill $launcher 2> /dev/null; say "$([ $bad = 0 ] && echo "ALL AS IT SHOULD BE" || echo "$bad THINGS ARE NOT AS THEY SHOULD BE")"; exit $((bad > 0))
