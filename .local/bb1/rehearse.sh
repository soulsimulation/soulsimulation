#!/bin/bash
# Trial, never merged: bring-in.sh rehearsed on a made-up machine laid by the repository's own install, with real units, their
# real memory limits and two other worlds of the same (made-up) owner and one of a stranger beside it. Every id here is made up.
#   bash .local/bb1/rehearse.sh <programs> <page with assets/bodies/bodies.json> <facts folder>
set -uo pipefail
T=$PWD BIN=$1 PAGE=$2 FACTS=$3; t0=$SECONDS bad=0
D=/var/lib/souls L=/usr/local/lib/souls E=/etc/souls DIR=http://127.0.0.1:7310 SHA=$(git rev-parse HEAD~0)
say() { echo "STEP +$((SECONDS - t0))s $*"; }
yes() { echo "YES  $*"; }
nay() { echo "NO   $*"; bad=$((bad + 1)); }
expect() { local want=$1 what=$2; shift 2; "$@" > /tmp/out 2>&1; local s=$?; sed 's/^/     /' /tmp/out | cut -c1-600; if { [ "$want" = ok ] && [ $s = 0 ]; } || { [ "$want" = no ] && [ $s != 0 ]; }; then yes "$what (exit $s)"; else nay "$what (exit $s)"; fi; }
refuses() { local why=$1 what=$2; shift 2; "$@" > /tmp/out 2>&1; local s=$?; sed 's/^/     /' /tmp/out | cut -c1-600; if [ $s != 0 ] && grep -qE "$why" /tmp/out; then yes "refused: $what"; else nay "$what: not refused for its reason (exit $s)"; fi; }
MORE=(); bring() { sudo env PATH="$PATH" bash "$T/.local/bb1/bring-in.sh" "$FACTS" --owner-of alpha --same-as beta --port 8101 ${MORE[@]+"${MORE[@]}"} "$@"; }

say "the machine, as the repository's install lays it"
sudo ln -sf "$(command -v node)" /usr/bin/node; sudo ln -sf "$(command -v node)" /usr/local/bin/node; sudo mkdir -p /etc/caddy
node v2/client/pin.mjs served --out /tmp/client > /dev/null || nay "no served client"
bash v2/tools/ops/install.sh bundle "$T/.local/install" "$BIN" "$PAGE" "" /tmp/client | tail -1
sudo env PATH="$PATH" bash .local/install/install.sh apply --from "$T/.local/install" > /tmp/apply 2>&1; say "install: exit $?, $(grep -c '^did' /tmp/apply) changes"; tail -2 /tmp/apply
if [ "${BB1_PART:-}" = old ]; then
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

say "three worlds there before: alpha and beta (Ada's), gamma (Bea's)"
port=7501
for n in alpha beta gamma; do
  o=$OWNER; [ $n != gamma ] || o=$STRANGER
  node -e 'const f=require("fs"),j=JSON.parse(f.readFileSync(process.argv[1]));f.writeFileSync(process.argv[2],JSON.stringify({world:"made-up-"+process.argv[3],...j}))' worlds/templates/empty/facts.json "/tmp/$n.json" "$n"
  "$BIN/worldd" seed --facts "/tmp/$n.json" --souls 0 --at 0,0 --entries content/kinds --dir "/tmp/$n" --creator "${o/:/-}" > "/tmp/$n.log" 2>&1 || nay "seed $n: $(tail -2 "/tmp/$n.log")"
  i=$(sed -n 's/.*"name": *"\([0-9a-f-]*\)".*/\1/p' "/tmp/$n/world.json")
  sudo env WORLDS_ROOT=$D/worlds $L/supervisor pin "$i" "$BUILD"; sudo env PATH="$PATH" bash $L/ops/place-world.sh "/tmp/$n" --port $port --build "$BUILD" > /dev/null
  sudo touch "$D/worlds/worlds/$i/tokens"; sudo chown -R souls:souls "$D/worlds"; sudo systemctl daemon-reload; sudo systemctl start "worldd@$i" "souls-gateway@$i" || sudo journalctl -n 8 --no-pager -o cat -u "worldd@$i"
  sudo env DIRECTORYD_WORLD_STORE=$D/worlds/directory $L/register-world $n --instance "$i" --creator "$o" --authority $E/placement-data/authority.json > /dev/null
  for _ in $(seq 60); do sudo test -f "$D/worlds/worlds/$i/views/world.json" && break; sleep 1; done
  s=$(sudo sed -n 's/.*"stream": *"\([^"]*\)".*/\1/p' "$D/worlds/worlds/$i/views/world.json")
  sudo -u souls node --input-type=module -e 'const {updateWorldRoute}=await import(process.argv[1]);const [,,f,w,i,p,s]=process.argv;await updateWorldRoute(f,w,{canonical:true,gateway:`http://127.0.0.1:${p}`,stream:`/s/w/${i}/${s}`,history:`/s/w/${i}/history/`})' "$L/ops/proxy/route-config.mjs" "$D/routes/worlds.json" $n "$i" $port "$s" || nay "route $n"
  port=$((port + 1))
done
sudo chown -R souls:souls "$D/worlds"; sudo systemctl restart souls-directory; sleep 4; sudo systemctl start souls-routes.service
curl -sS $DIR/v1/worlds | node -p 'const w=JSON.parse(require("fs").readFileSync(0)).worlds;"listed: "+w.map(x=>x.name).join(" ")'; echo "slugs: $(ls /var/lib/souls-routes/slugs | tr '\n' ' ')"
sudo systemctl --no-pager --failed | head -5
# a real machine's map has its rows in the order the worlds came and its keys in another order: so has this one from here on
sudo node -e 'const f=require("fs"),p=process.argv[1],m=JSON.parse(f.readFileSync(p,"utf8"));m.worlds=Object.fromEntries(Object.entries(m.worlds).reverse().map(([k,r])=>[k,Object.fromEntries(Object.entries(r).reverse())]));f.writeFileSync(p,JSON.stringify(m));console.log("the map: "+Object.keys(m.worlds).join(" "))' $E/placement-data/authority.json

mask() { sed -E 's/[0-9a-f]{32}/<id>/g'; }
mem() { local g=/sys/fs/cgroup$(systemctl show "worldd@$W" -p ControlGroup --value); echo "MEMORY $1: now $(($(cat "$g/memory.current") / 1048576)) MB, anon $(awk '$1=="anon"{print int($2/1048576)}' "$g/memory.stat") MB, most $(awk '{if($2>m)m=$2;if($3>a)a=$3}END{print m" MB, anon most "a" MB"}' /tmp/mem), limit $(($(cat "$g/memory.max") / 1048576)) MB, kills $(sed -n 's/^oom_kill //p' "$g/memory.events")"; }
# what stands on the machine, without what running worlds write
stands() {
  sudo sh -c "ls -A $E $E/placement-data $E/placement-data/status /etc/systemd/system /etc/systemd/system/multi-user.target.wants $D/worlds $D/worlds/worlds $D/views/w; ls -d /etc/systemd/system/worldd@*; sha256sum $E/placement-data/authority.json $D/routes/worlds.json $E/*.env; stat -c '%U:%G %a %n' $E/placement-data/authority.json $D/routes/worlds.json; ls /var/lib/souls-routes/slugs"
  curl -sS $DIR/v1/worlds | sha256sum
}
units() { for u in $(systemctl list-units --all --plain --no-legend 'worldd@*' 'souls-*.service' | awk '{print $1}' | grep -v routes); do [ "$(systemctl show "$u" -p Type --value)" != oneshot ] || continue; echo "$u $(systemctl show "$u" -p MainPID -p NRestarts -p ActiveEnterTimestampMonotonic | tr '\n' ' ')"; done | sort; }
stands > /tmp/stands0; units > /tmp/units0
as_before() { stands > /tmp/stands1; units > /tmp/units1; if diff /tmp/stands0 /tmp/stands1 && diff /tmp/units0 /tmp/units1; then yes "$1: the machine stands as before, no other unit started again"; else nay "$1: something differs"; fi; }

say "WHAT IT REFUSES"
refuses "different owners" "owners differ" sudo env PATH="$PATH" bash .local/bb1/bring-in.sh "$FACTS" --owner-of alpha --same-as gamma --port 8101 check
refuses "New world gives out" "a port that New world gives out" sudo env PATH="$PATH" bash .local/bb1/bring-in.sh "$FACTS" --owner-of alpha --same-as beta --port 7600 check
refuses "is taken" "a port in use" sudo env PATH="$PATH" bash .local/bb1/bring-in.sh "$FACTS" --owner-of alpha --same-as beta --port 7310 check
sudo flock -x "$D/worlds/release.lock" sleep 6 & sleep 1
refuses "a release is running" "a release is running" bring check
wait %2 2> /dev/null; sleep 6
refuses "step 1 is not done" "step 3 before step 1" bring 3
expect ok "check" bring check
if [ $bad != 0 ]; then say "$bad THINGS ARE NOT AS THEY SHOULD BE: ended here"; sudo journalctl --no-pager -n 60 -u souls-host -u souls-directory -u 'worldd@*' -o cat | sed -E 's/[0-9a-f]{32}/<id>/g' | cut -c1-240; for n in alpha beta gamma; do echo "$n: $(sudo sh -c "ls -l $D/worlds/worlds/*/tokens" | wc -l) tokens files"; done; exit 1; fi
as_before "after the refusals and the check"

if [ "${BB1_PART:-}" = after4 ]; then
  MORE=(--memory 4G); A="sudo env PATH=$PATH node $L/ops/archive-world.mjs"
  how() { echo "     its unit: $(systemctl is-active "worldd@$W"), its gateway: $(systemctl is-active "souls-gateway@$W"); listed: $(curl -sS $DIR/v1/worlds | grep -c bombay-beach); its route: $(sudo node -p 'JSON.parse(require("fs").readFileSync(process.argv[1])).worlds["bombay-beach"]?"yes":"none"' $D/routes/worlds.json); slug: $([ -e /var/lib/souls-routes/slugs/bombay-beach ] && echo yes || echo none); $(bring state | tail -1)"; units | grep -v "$W" > /tmp/units1; diff /tmp/units0 /tmp/units1 && yes "$1, no other unit started again" || nay "other units differ"; }
  away() { $A archive bombay-beach > /tmp/out 2>&1; local n; n=$(grep -oE -- '--souls [0-9]+' /tmp/out | tail -1 | cut -d' ' -f2); expect ok "$1: archive --souls ${n:-?}" $A archive bombay-beach --confirm bombay-beach --souls "${n:-0}"; }
  say "STEP 4 DONE, STEP 5 NOT: taken away"
  for k in 1 2 3 4; do expect ok "step $k" bring $k; done; W=$(sudo cat $D/bring-in/bombay-beach/name); how "after step 4"
  expect ok "back says how" bring back; grep -q "do step 5 first" /tmp/out && yes "back says that step 5 comes first" || nay "back does not say that step 5 comes first"
  refuses "archive-address-missing" "archive while it has no route" $A archive bombay-beach; how "still there after the refusal"
  say "STEP 5, THEN TAKEN AWAY, AND ON FROM THERE"
  expect ok "step 5" bring 5; how "after step 5"; away "after step 5"; how "archived after step 5"
  expect ok "restore" $A restore bombay-beach; how "restored after step 5"; expect ok "step 6" bring 6
  away "after step 6"; how "archived after step 6"; expect ok "restore" $A restore bombay-beach; how "restored after step 6"
  kill $launcher 2> /dev/null; say "$([ $bad = 0 ] && echo "ALL AS IT SHOULD BE" || echo "$bad THINGS ARE NOT AS THEY SHOULD BE")"; exit $((bad > 0))
fi

if [ "${BB1_PART:-}" = old ]; then
  MORE=(--memory 4G); A="sudo env PATH=$PATH node $L/ops/archive-world.mjs" R=$D/releases/$SHA
  how() { echo "     its unit: $(systemctl is-active "worldd@$W"), its gateway: $(systemctl is-active "souls-gateway@$W"); listed: $(curl -sS $DIR/v1/worlds | grep -c bombay-beach); $(sudo du -s "$D/worlds/worlds/$W" | cut -f1) KB in its folder"; }
  others() { units | grep -v "$W" > /tmp/units1; diff /tmp/units0 /tmp/units1 > /dev/null && yes "$1: no other unit started again" || { nay "$1: other units differ"; diff /tmp/units0 /tmp/units1 | head; }; }
  say "THE WORLD IS PUT IN, with the old programs beside 0.199's scripts"
  for k in 1 2 3 4 5 6; do expect ok "step $k" bring $k; done; W=$(sudo cat $D/bring-in/bombay-beach/name); how "in"
  say "THE TOOL AS IT IS"
  refuses "archive-command-refused" "the tool alone, with the old supervisor" $A archive bombay-beach; expect ok "list" $A list
  say "THE NEWER SUPERVISOR, as a release stages it"
  AR=(sudo env PATH="$PATH" node "$T/.local/bb1/archive.mjs" "$R")
  sudo mkdir -p "$R/launcher"; sudo install -m 755 "$BIN/supervisor" "$R/launcher/supervisor"
  printf '{"commit":"%s","version":"0.199.0","artifacts":[\n{"name":"supervisor","hash":"%s","bytes":1}\n]}\n' "$SHA" "1220$(printf 0%.0s $(seq 64))" | sudo tee "$R/launcher/files.json" > /dev/null
  refuses "not the one its release names" "a supervisor its release does not name" "${AR[@]}"
  printf '{"commit":"%s","version":"0.199.0","artifacts":[\n{"name":"supervisor","hash":"1220%s","bytes":1}\n]}\n' "$SHA" "$(sha256sum "$BIN/supervisor" | cut -c1-64)" | sudo tee "$R/launcher/files.json" > /dev/null
  refuses "archive-confirmation" "looking alone" "${AR[@]}"; n=$(grep -oE -- '--souls [0-9]+' /tmp/out | tail -1 | cut -d' ' -f2); echo "     the number: ${n:-none}"; how "after looking"
  refuses "archive-souls-changed" "a wrong number of Souls" "${AR[@]}" --souls 7
  sudo flock -x "$D/worlds/release.lock" sleep 8 & sleep 1; refuses "archive-release-running" "while a release runs" "${AR[@]}" --souls "${n:-0}"; sleep 8
  how "after the refusals"; others "after the refusals"
  for round in 1 2; do
    say "ARCHIVED, round $round"; expect ok "archive" "${AR[@]}" --souls "${n:-0}"; how "archived"; others "archived"
    systemctl show "worldd@$W" "souls-gateway@$W" -p Id -p ActiveState -p UnitFileState | paste -sd' ' - | mask; sudo journalctl --no-pager -o cat -n 12 -u souls-place | mask | cut -c1-300
    sudo node -e 'const k=JSON.parse(require("fs").readFileSync(process.argv[1]));console.log("     the receipt:",Object.keys(k).join(" "),"| data:",k.data?Object.keys(k.data).join(" "):"none, "+k.unmeasured)' "$E/placement-data/archived/$W"
    refuses "archive-already" "archive once more" "${AR[@]}"
    [ $round = 1 ] || break
    say "A COPY OF ITS FOLDER, then RESTORED with the tool alone"
    sudo sh -c "cd $D/worlds/worlds && tar -cf - $W" | sha256sum | cut -c1-16
    expect ok "restore" $A restore bombay-beach; how "restored"; others "restored"
  done
  expect ok "list" $A list; sudo systemctl --no-pager --failed --plain --no-legend | mask | head -5
  kill $launcher 2> /dev/null; say "$([ $bad = 0 ] && echo "ALL AS IT SHOULD BE" || echo "$bad THINGS ARE NOT AS THEY SHOULD BE")"; exit $((bad > 0))
fi

for n in 1 2 3; do
  say "STOPPED AFTER STEP $n, THEN BACK"
  for k in $(seq 1 $n); do expect ok "step $k" bring $k; done
  expect ok "back" bring back
  as_before "stopped after step $n and taken back"
done
say "STEP 3 FAILS HALFWAY (its data stands, its unit settings do not), THEN BACK"
expect ok "step 1" bring 1; expect ok "step 2" bring 2
W=$(sudo cat $D/bring-in/bombay-beach/name); sudo mkdir "$E/gateway-$W.env"
refuses "already placed: unit configuration" "step 3 stops halfway" bring 3
echo "     its folder stands: $(sudo test -d "$D/worlds/worlds/$W" && echo yes || echo no); its unit runs: $(systemctl is-active "worldd@$W")"
refuses "step 3 is not done" "step 4 is refused then" bring 4
sudo rmdir "$E/gateway-$W.env"; expect ok "back from halfway" bring back; as_before "failed halfway and taken back"
say "STEP 3 FAILS HALFWAY, THEN GOES ON"
expect ok "step 1" bring 1; expect ok "step 2" bring 2; sudo mkdir "$E/gateway-$W.env"; refuses "already placed: unit configuration" "step 3 stops halfway" bring 3; sudo rmdir "$E/gateway-$W.env"

expect ok "step 3 goes on from there" bring 3; expect ok "back" bring back
say "FIRST STARTS IN A ROW: twice at 2 GB, three times at 4 GB, the memory looked at five times a second"
( while sleep 0.2; do [ -f /tmp/w ] || continue; g=/sys/fs/cgroup$(systemctl show "worldd@$(cat /tmp/w)" -p ControlGroup --value); [ -f "$g/memory.current" ] && echo "$(date +%s.%N | cut -c1-14) $(($(cat "$g/memory.current") / 1048576)) $(awk '$1=="anon"{print int($2/1048576)}' "$g/memory.stat")" >> /tmp/mem; done 2> /dev/null ) & sampler=$!
for m in 2G 2G 4G 4G 4G; do
  MORE=(--memory $m); bring 1 > /tmp/out 2>&1 && bring 2 >> /tmp/out 2>&1 || nay "steps 1 and 2: $(tail -2 /tmp/out)"
  W=$(sudo cat $D/bring-in/bombay-beach/name); : > /tmp/mem; echo "$W" > /tmp/w
  bring 3 > /tmp/out 2>&1; s=$?; sleep 15; mem "first start at $m, step 3 exit $s, $(grep -oE 'first start took [0-9]+ s' /tmp/out)"; [ $s = 0 ] || { [ $m = 2G ] && echo "     at 2 GB it did not come up"; } || nay "first start at $m: $(tail -2 /tmp/out)"
  bring state | tail -1; bring back > /tmp/out 2>&1 || nay "back: $(tail -2 /tmp/out)"; rm -f /tmp/w
done
as_before "five first starts, each taken back, the limit with it"
say "ALL OF IT, at 4 GB"
expect ok "step 1" bring 1; expect ok "step 2" bring 2; W=$(sudo cat $D/bring-in/bombay-beach/name); : > /tmp/mem; echo "$W" > /tmp/w
expect ok "step 3" bring 3
expect ok "all" bring all
expect ok "all, once more: nothing to do" bring all
sleep 30; mem "first start and 30 s"
units | grep -v "$W" > /tmp/units1; diff /tmp/units0 /tmp/units1 && yes "the world is in, and no other unit started again" || nay "other units differ"
echo "     GET /w/bombay-beach/v1/bootstrap at the origin: $(curl -s -o /tmp/boot -w '%{http_code}' http://127.0.0.1:7320/w/bombay-beach/v1/bootstrap) $(head -c 300 /tmp/boot | sed -E 's/[0-9a-f]{32}[:-][0-9]+/<id>/g')"

say "THE OWNER'S LINE: who writes it"
line() { sudo grep -c '^# souls-creator/1 ' "$D/worlds/worlds/$W/tokens"; }
own() { sudo grep -qx "# souls-creator/1 0 $OWNER" "$D/worlds/worlds/$W/tokens" && echo "it names the owner of alpha" || echo "it names nobody or somebody else"; }
echo "     before anybody joins: $(line) line(s)"; for t in 60; do sleep $t; echo "     $t s later: $(line)"; done
echo "     the owner opens the list of their worlds (POST /v1/worlds/mine): $(curl -sS -m 20 -H 'content-type: application/json' -H 'authorization: Bearer test:Ada' -d '{}' $DIR/v1/worlds/mine | head -c 200 | sed -E 's/[0-9a-f]{32}(:[0-9]+)?/<id>/g'); lines: $(line)"
sec=$(openssl rand -hex 32); hash=$(printf %s "$sec" | sha256sum | cut -c1-64)
code=$(post /v1/pair/request "{\"secret_hash\":\"$hash\",\"device\":\"a laptop\",\"label\":\"an agent\",\"new\":true,\"scope\":\"soul\",\"world\":\"bombay-beach\"}" | tee /tmp/asked | node -p 'JSON.parse(require("fs").readFileSync(0)).code')
post /v1/pair/approve "{\"code\":\"$code\",\"confirm\":true,\"test_person\":\"Bea\"}" | head -c 200 | sed -E 's/[0-9a-f]{32}(:[0-9]+)?/<id>/g'; echo
[ "$code" != undefined ] || sed -E 's/[0-9a-f]{32,}/<id>/g' /tmp/asked; sleep 7
echo "     a stranger's Soul approved: $(line) line(s)"
post /v1/pair/poll "{\"secret\":\"$sec\"}" | sed -E 's/"token":"[^"]*"/"token":"<not shown>"/; s/[0-9a-f]{32,}/<id>/g' | head -c 120; echo; sleep 2
echo "     and handed its place there: $(line) line(s); $(own)"
[ "$(line)" = 1 ] && yes "the first Soul that joins has the directory write the owner's line" || nay "no owner line after a Soul joined"

say "A RESTART OF THE WORLD'S UNIT"
: > /tmp/mem; sudo systemctl restart "worldd@$W"; for _ in $(seq 60); do [ "$(systemctl is-active "worldd@$W")" = active ] && break; sleep 0.5; done; sleep 30; mem "after its restart and 30 s"
units | grep -v "$W" > /tmp/units1; diff /tmp/units0 /tmp/units1 && yes "no other unit started again" || nay "other units differ"

say "FOUR MORE RESTARTS IN A ROW"
for n in 1 2 3 4; do : > /tmp/mem; t=$SECONDS; sudo systemctl restart "worldd@$W"; for _ in $(seq 120); do [ "$(systemctl is-active "worldd@$W")" = active ] && break; sleep 0.5; done; t=$((SECONDS - t)); sleep 15; mem "restart $n, up after $t s"; done

say "THE LIMIT STAYS: the next release's install, and a release that lists the world"
is4() { [ "$(systemctl show "worldd@$W" -p MemoryMax --value)" = 4294967296 ] && yes "$1: 4 GB" || nay "$1: $(systemctl show "worldd@$W" -p MemoryMax --value)"; bring state | tail -1; }
sudo env PATH="$PATH" bash .local/install/install.sh apply --from "$T/.local/install" > /tmp/apply 2>&1; echo "     install again: exit $?, $(grep -c '^did' /tmp/apply) changes"; sudo systemctl daemon-reload; is4 "after the install ran again"
sudo systemctl daemon-reexec; sleep 2; is4 "after the service manager read everything anew, as at a machine's start"
node -e 'const f=require("fs"),c=JSON.parse(f.readFileSync("v2/tools/ops/units/world-limits.json","utf8"));c.worlds["bombay-beach"]={memory_max:"4G"};f.writeFileSync("/tmp/limits.json",JSON.stringify(c))'
sudo env PATH="$PATH" node v2/tools/ops/world-limits.mjs apply --config /tmp/limits.json | mask; sudo systemctl daemon-reload; is4 "with the line of a later release"
sudo env PATH="$PATH" node v2/tools/ops/world-limits.mjs apply --config v2/tools/ops/units/world-limits.json | mask; sudo systemctl daemon-reload; is4 "and without it again"

say "TAKEN AWAY WITH THE ARCHIVE COMMAND, AND BACK"
expect ok "bring-in back says how, once it is listed" bring back
A="sudo env PATH=$PATH node $L/ops/archive-world.mjs"
expect no "archive only looks" $A archive bombay-beach
souls=$(grep -oE -- '--souls [0-9]+' /tmp/out | tail -1 | cut -d' ' -f2); expect ok "archive --souls ${souls:-?}" $A archive bombay-beach --confirm bombay-beach --souls "${souls:-0}"
echo "     its unit: $(systemctl is-active "worldd@$W"); listed: $(curl -sS $DIR/v1/worlds | grep -c bombay-beach)"
units | grep -v "$W" > /tmp/units1; diff /tmp/units0 /tmp/units1 && yes "archived, and no other unit started again" || nay "other units differ"
expect ok "restore" $A restore bombay-beach; is4 "restored"
echo "     its unit: $(systemctl is-active "worldd@$W"); listed: $(curl -sS $DIR/v1/worlds | grep -c bombay-beach)"
kill $sampler $launcher 2> /dev/null
if [ $bad != 0 ]; then sudo journalctl --no-pager -n 60 -u souls-host -u souls-directory -u souls-routes -u "worldd@$W" -o cat | sed -E 's/[0-9a-f]{32}/<id>/g' | cut -c1-240; fi
say "$([ $bad = 0 ] && echo "ALL AS IT SHOULD BE" || echo "$bad THINGS ARE NOT AS THEY SHOULD BE")"; exit $((bad > 0))
