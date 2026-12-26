#!/usr/bin/env bash
# Trial, never merged. Brings ONE world in on this machine for the account that owns two worlds named here, as Eden came
# in: worldd seed, supervisor pin, place-world.sh, register-world, the route. It offers no template, restarts no other
# unit and never prints an account id (it says only that the two owners are the same).
#
#   bash bring-in.sh <folder: facts.json, entry.json, made.json> --owner-of <world> --same-as <world> --port <n> [--memory 4G] <what>
#     check     reads everything the steps need and changes nothing
#     1 .. 6    one step, only after the one before it:
#               1 seed      the world's folder, in <data>/bring-in/<slug>, with the installed worldd
#               2 pin       its build, in the directory's store
#               3 place     place-world.sh --start: its folder, its two units; waits until it serves. With --memory its own
#                           limit stands before its first start (55-memory.conf beside its place.conf, on disk; world-limits.mjs
#                           writes and removes only its limits.conf, which comes after it and so wins once a release lists it)
#               4 list      register-world: its name and its row; then lineage, zone and port into its row of the owners' map
#               5 route     its row in the routes table, then souls-routes.service: /w/<slug>/
#               6 look      changes nothing: what stands, and that no other unit started again
#     all       check, then 1 to 6, stopping at the first that fails
#     back      after 1, 2 or 3: its units stopped, its files set aside (nothing deleted). After 4: prints the archive command (which needs step 5)
#     state     the steps done and the memory limit in force
# Run again, a step that is done says so and changes nothing. Root.
set -euo pipefail

SLUG=${BRING_SLUG:-bombay-beach} LABEL=${BRING_LABEL:-Bombay Beach}
D=/var/lib/souls L=/usr/local/lib/souls E=/etc/souls
OPS=$L/ops MAP=$E/placement-data/authority.json ROUTES=$D/routes/worlds.json
say() { echo "bring-in: $*"; }
no() { echo "bring-in: refused: $*" >&2; exit 1; }
# no account id, no world's full name in what this prints
mask() { sed -E -e "s/${OWNER:-@none@}/<the owner>/g" -e "s/${OWNER_DASH:-@none@}/<the owner>/g" -e 's/([0-9a-f]{6})[0-9a-f]{26}-[0-9a-f]{32}-[0-9]+/\1<world>/g' -e 's/[0-9a-f]{32}[:-][0-9]+/<id>/g'; }

SRC=${1:-}; shift || true
OWNER_OF='' SAME_AS='' PORT='' WHAT='' MEMORY=''
while [ $# -gt 0 ]; do
  case $1 in
    --owner-of) OWNER_OF=$2; shift 2 ;;
    --same-as) SAME_AS=$2; shift 2 ;;
    --port) PORT=$2; shift 2 ;;
    --memory) MEMORY=$2; shift 2 ;;
    check | all | back | state | [1-6]) WHAT=$1; shift ;;
    *) no "unknown argument $1" ;;
  esac
done
[ -n "$WHAT" ] && [ -f "$SRC/facts.json" ] && [ -f "$SRC/entry.json" ] && [ -f "$SRC/made.json" ] || { sed -n 2,22p "$0"; exit 2; }
[ "$(id -u)" = 0 ] || no "run as root"
[[ "$SLUG" =~ ^[a-z0-9][a-z0-9-]{0,39}$ ]] || no "not a world's name: $SLUG"
H=$D/bring-in/$SLUG
[ -z "$MEMORY" ] || [[ "$MEMORY" =~ ^[2-8]G$ ]] || no "--memory 2G to 8G"

# Never beside a release, a rollback or a reseed: they hold this lock from first to last.
exec 9> "$D/worlds/release.lock"
flock -n 9 || no "a release is running (worlds/release.lock)"

conf() { node -e 'const v=JSON.parse(require("fs").readFileSync(process.argv[1],"utf8"))[process.argv[2]];process.stdout.write(v===undefined?"":String(v))' "$E/placement.json" "$1"; }
instance_of() { node -e 'const w=JSON.parse(require("fs").readFileSync(process.argv[1],"utf8")).worlds[process.argv[2]];process.stdout.write(w?.instance??"")' "$MAP" "$1"; }
# A world's owner as the directory last wrote it for its gateway, read only.
owner_of() {
  local i; i=$(instance_of "$1")
  [ -n "$i" ] || no "no world $1 in the owners' map"
  [ "$(grep -c '^# souls-creator/1 ' "$D/worlds/worlds/$i/tokens")" = 1 ] || no "$1 has not exactly one owner line"
  sed -nE 's/^# souls-creator\/1 [0-9]+ ([0-9a-f]{32}:[0-9]+)$/\1/p' "$D/worlds/worlds/$i/tokens"
}
settings() { local f; for f in "$E/directory.env" "$E/secrets.env"; do [ ! -f "$f" ] || printf '%s\n' --env-file "$f"; done; }
# The store's settings, as reseed-world.sh and the units read them; never printed.
store_env() {
  if [ -f "$E/directory.env" ]; then set -a; . "$E/directory.env"; set +a; fi
  if [ -r "$E/secrets.env" ]; then
    while IFS='=' read -r k v; do
      k=${k#export }
      case $k in DIRECTORY_STORE_* | AWS_ACCESS_KEY_ID | AWS_SECRET_ACCESS_KEY | AWS_DEFAULT_REGION)
        v=${v%\"} v=${v#\"} v=${v%\'} v=${v#\'}; export "$k=$v" ;; esac
    done < "$E/secrets.env"
  fi
  export WORLDS_ROOT=$D/worlds
}
as_souls() { runuser -u souls -- "$@"; }
done_() { [ -f "$H/done.$1" ]; }
mark() { date -u +%Y-%m-%dT%H:%M:%SZ > "$H/done.$1"; say "step $1 done"; }
name() { sed -n 's/.*"name": *"\([0-9a-f-]*\)".*/\1/p' "$1/world.json"; }
W=''; if [ -f "$H/name" ]; then W=$(cat "$H/name"); fi
# The limit in force: what the unit has, what the kernel holds it to while it runs, and the files it comes from.
limit() {
  local g; g=/sys/fs/cgroup$(systemctl show "worldd@$W" -p ControlGroup --value)/memory.max
  echo "$(($(systemctl show "worldd@$W" -p MemoryMax --value) / 1048576)) MB (the kernel's: $([ -f "$g" ] && echo "$(($(cat "$g") / 1048576)) MB" || echo 'not running')), from $(systemctl show "worldd@$W" -p DropInPaths --value | tr ' ' '\n' | xargs -rn1 basename | tr '\n' ' ')"
}
# Every other unit of the worlds, with its process and how often it started again.
others() {
  systemctl list-units --all --plain --no-legend 'worldd@*' 'souls-*' | awk '{print $1}' | sort -u | while read -r u; do
    case $u in *.service) ;; *) continue ;; esac
    if [ -n "$W" ] && [[ $u == *"@$W.service" ]]; then continue; fi
    [ "$(systemctl show "$u" -p Type --value)" != oneshot ] || continue   # jobs that run and end (the routes, the cost, the watcher's look)
    echo "$u $(systemctl show "$u" -p MainPID -p NRestarts -p ActiveState | tr '\n' ' ')"
  done
}
same() {
  local now; now=$(others)
  if [ "$now" = "$(cat "$H/others")" ]; then say "every other unit as before: $(wc -l < "$H/others" | tr -d ' ') units, same processes, no new start"
  else say "OTHER UNITS DIFFER from before step 1:"; diff <(cat "$H/others") <(echo "$now") | mask; [ "${1:-}" = tell ] || no "stopped: look at them first"; fi
}
row() { node -e 'const f=require("fs"),w=JSON.parse(f.readFileSync(process.argv[1],"utf8")).worlds;console.log(process.argv[3]+": "+JSON.stringify(w[process.argv[2]]??null)+" ("+Object.keys(w).length+" worlds in it)")' "$1" "$SLUG" "$2" | mask; }

for w in "$OWNER_OF" "$SAME_AS"; do [ -n "$w" ] || no "--owner-of and --same-as name two worlds of the owner's"; done
[ "$OWNER_OF" != "$SAME_AS" ] || no "name two different worlds"
OWNER=$(owner_of "$OWNER_OF"); OTHER=$(owner_of "$SAME_AS")
[[ "$OWNER" =~ ^[0-9a-f]{32}:[0-9]+$ ]] || no "$OWNER_OF's owner does not read"
[ "$OWNER" = "$OTHER" ] || no "$OWNER_OF and $SAME_AS have different owners"
OWNER_DASH=${OWNER/:/-}
BUILD=$(conf build)
free_port() {
  [[ "$PORT" =~ ^[0-9]+$ ]] && [ "$PORT" -ge 1024 ] && [ "$PORT" -le 65535 ] || no "--port <n>"
  if [ "$PORT" -ge "$(conf portFirst)" ] && [ "$PORT" -le "$(conf portLast)" ]; then no "port $PORT is one New world gives out ($(conf portFirst) to $(conf portLast))"; fi
  ! ss -Hltn "sport = :$PORT" | grep -q . || no "port $PORT is taken"
  ! grep -lE -- "--listen [^ ]*:$PORT( |$)" "$E"/gateway-*.env 2> /dev/null | grep -q . || no "a gateway's settings name port $PORT"
}

# The most the world's unit ever held, from the kernel (systemctl's MemoryPeak is missing on older ones); 0 = not known.
peak() { local g; g=/sys/fs/cgroup$(systemctl show "worldd@$W" -p ControlGroup --value)/memory.peak; echo $(($(cat "$g" 2> /dev/null || echo 0) / 1048576)); }
check() {
  local rel n a max LIMIT=${MEMORY:-2G}
  # everything the later steps call, before the first of them
  for a in node curl flock ss runuser systemd-run sha256sum; do command -v "$a" > /dev/null || no "no program $a"; done
  for a in "$L/worldd" "$L/supervisor" "$L/deploy" "$L/register-world"; do [ -x "$a" ] || no "no $a"; done
  for a in place-world.sh place-created-world.mjs archive-world.mjs proxy/route-config.mjs; do [ -f "$OPS/$a" ] || no "no $OPS/$a"; done
  [ "$(systemctl show souls-routes.service -p LoadState --value)" = loaded ] || no "no souls-routes.service"
  id souls > /dev/null 2>&1 || no "no account souls"
  node --input-type=module -e 'const [,,a,b]=process.argv,x=await import(a),y=await import(b);process.exit([x.ready,x.atomic,y.updateWorldRoute].every((f)=>typeof f==="function")?0:1)' _ "$OPS/place-created-world.mjs" "$OPS/proxy/route-config.mjs" || no "the installed programs lack a function a later step calls"
  say "owner: $OWNER_OF and $SAME_AS have the same one"
  [ "1220$(sha256sum "$L/worldd" | cut -c1-64)" = "$BUILD" ] || no "the installed worldd is not the build new worlds get"
  [ -x "$D/worlds/builds/$BUILD/worldd" ] || no "no builds/${BUILD:0:12}…/worldd"
  rel=$(grep -l "\"worldd\",\"hash\":\"$BUILD\"" "$D"/releases/*/manifest.json | tail -1); rel=$(dirname "${rel:-/none/x}")
  [ -d "$rel/reseed/kinds" ] || no "the release of build ${BUILD:0:12}… carries no kinds"
  KINDS=$rel/reseed/kinds; n=$(find "$KINDS" -name '*.json' | wc -l | tr -d ' ')
  BODIES=$L/web/assets/bodies/bodies.json; [ -f "$BODIES" ] || no "no $BODIES"
  [ "$(sha256sum "$SRC/facts.json" | cut -c1-64)" = "$(node -p 'JSON.parse(require("fs").readFileSync(process.argv[1],"utf8")).sha256' "$SRC/made.json")" ] || no "facts.json is not the file made.json names"
  ! grep -qE '"/(Users|home|private|tmp|root|data)/' "$SRC/facts.json" || no "facts.json names a folder of the machine it was made on"
  AT=$(node -p 'JSON.parse(require("fs").readFileSync(process.argv[1],"utf8")).map((mm)=>(mm+Math.sign(mm)/2)/1000).join()' "$SRC/entry.json")
  say "build ${BUILD:0:12}…, $n library entries, $(stat -c %s "$SRC/facts.json") bytes of facts, people arrive at $AT m"
  if [ -z "$W" ]; then
    [ -z "$(instance_of "$SLUG")" ] || no "$SLUG is in the owners' map"
    node -e 'process.exit(JSON.parse(require("fs").readFileSync(process.argv[1],"utf8")).worlds[process.argv[2]]?1:0)' "$ROUTES" "$SLUG" || no "$SLUG is in the routes table"
    curl -fsS -m 10 "$(conf directory)/v1/worlds" | node -e 'let s="";process.stdin.on("data",(d)=>s+=d).on("end",()=>{const w=JSON.parse(s).worlds;console.log(`bring-in: the directory lists ${w.length} worlds, none ${process.argv[1]} or "${process.argv[2]}"`);process.exit(w.some((x)=>x.name===process.argv[1]||x.label===process.argv[2])?1:0)})' "$SLUG" "$LABEL" || no "the directory lists $SLUG already, or does not answer"
  fi
  done_ 3 || free_port
  a=$(awk '$1=="anon"{print int($2/1048576)}' /sys/fs/cgroup/souls.slice/memory.stat 2> /dev/null || echo 0); max=$(cat /sys/fs/cgroup/souls.slice/memory.max 2> /dev/null || echo max)
  [ "$max" = max ] || max=$((max / 1048576))
  say "memory: the worlds hold ${a:-0} MB of $max; machine $(free -m | awk '/^Mem/{print $7" MB free for use of "$2}'); disk $(df -h --output=avail "$D" | tail -1 | tr -d ' ') free"
  if [ "$max" != max ] && [ $((a * 5 / 4 + 1280 + ${LIMIT%G} * 1024)) -gt "$max" ]; then no "too little room for one more world by the directory's own rule"; fi
  say "its memory limit will be $LIMIT$([ -n "$MEMORY" ] || echo ', every world'"'"'s own')"
  say "New world would $([ "$(conf sleep)" = true ] && echo 'let it sleep when quiet: so does this' || echo 'not let it sleep: nor does this')"
  say "check: nothing was changed"
}

step() {
  local n=$1 k seeded
  for k in $(seq 1 $((n - 1))); do done_ "$k" || no "step $k is not done"; done
  if [ "$n" != 6 ] && done_ "$n"; then say "step $n was done $(cat "$H/done.$n")"; return 0; fi
  [ "$n" = 6 ] || check > "/run/bring-in-$SLUG.check" || { cat "/run/bring-in-$SLUG.check"; no "the check fails"; }
  case $n in
    1)
      install -d -o souls -g souls -m 750 "$D/bring-in" "$H"
      others > "$H/others"
      rm -rf "$H/seed.try" "$H/in"
      # copies its account can read: the facts are the operator's file, the entries the release's
      install -d -o souls -g souls -m 750 "$H/in"
      cp "$SRC/facts.json" "$H/in/facts.json"; cp "$BODIES" "$H/in/bodies.json"; cp -R "$KINDS" "$H/in/kinds"
      # The same facts seed the same name, and the store keeps the log of a name that ran once (a second one refuses to
      # start: restart-gap). So after a world of these facts ran here and was taken back, the next gets a name of its own.
      n=$(find "$D/bring-in" -maxdepth 3 -path "*/$SLUG.aside-*/steps/started" | wc -l | tr -d ' ')
      if [ "$n" != 0 ]; then
        node -e 'const f=require("fs"),[p,w]=process.argv.slice(1);f.writeFileSync(p,JSON.stringify({world:w,...JSON.parse(f.readFileSync(p,"utf8"))}))' "$H/in/facts.json" "$SLUG-$((n + 1))"
        say "one of these facts ran here before ($n taken back): this one gets a name of its own"
      fi
      chown -R souls:souls "$H/in"
      # as the account that will serve it, in 2 GB of its own, so that a too large one hurts nobody
      systemd-run --quiet --wait --pipe --collect --uid=souls --gid=souls -p MemoryMax=2G -p MemorySwapMax=0 -p WorkingDirectory="$H" -- \
        bash -c '"$@" > seed.log 2>&1; s=$?; echo "bring-in: the seed held at most $(($(cat "/sys/fs/cgroup$(cut -d: -f3 /proc/self/cgroup)/memory.peak" 2> /dev/null || echo 0) / 1048576)) MB"; exit $s' _ \
        "$D/worlds/builds/$BUILD/worldd" seed --facts "$H/in/facts.json" --dir "$H/seed.try" --entries "$H/in/kinds" --souls 0 --at "$AT" --bodies "$H/in/bodies.json" --creator "$OWNER_DASH" || { tail -3 "$H/seed.log" | mask; no "the seed failed"; }
      seeded=$(name "$H/seed.try"); [[ "$seeded" =~ ^[0-9a-f]{32}-[0-9a-f]{32}-[0-9]+$ ]] || no "the seed has no name"
      [ ! -e "$D/worlds/worlds/$seeded" ] || no "a world of this name stands on this machine"
      mv "$H/seed.try" "$H/seed"; echo "$seeded" > "$H/name"; W=$seeded
      say "seeded ${W:0:6}…, $(du -sh "$H/seed" | cut -f1)"; mark 1 ;;
    2)
      (store_env; as_souls "$L/supervisor" pin "$W" "$BUILD") 2>&1 | mask   # as the account that reads it: a file of root's there stops the world
      [ "$(store_env; "$L/deploy" pinned "$W")" = "$BUILD" ] || no "the pin did not take"
      mark 2 ;;
    3)
      k=(); [ "$(conf sleep)" != true ] || k+=(--sleep)
      [ ! -e "$D/worlds/worlds/$W" ] || k+=(--resume)   # a step stopped halfway: what stands is compared and kept
      if [ ! -e "$E/gateway-$W.env" ]; then date -u +%FT%TZ > "$H/started"; fi
      k2=/etc/systemd/system/worldd@$W.service.d
      if [ -n "$MEMORY" ]; then
        mkdir -p "$k2"; printf '# Written by bring-in.sh --memory: the first start of a large world needs more than the 2G every world has.\n[Service]\nMemoryMax=%s\n' "$MEMORY" > "$k2/55-memory.conf"; chmod 644 "$k2/55-memory.conf"
      fi
      bash "$OPS/place-world.sh" "$H/seed" --port "$PORT" --build "$BUILD" ${k[@]+"${k[@]}"} --start 2>&1 | mask
      node --input-type=module -e '
        const [,,ops,conf,world,port]=process.argv, {ready}=await import(ops); const c=JSON.parse((await import("node:fs")).readFileSync(conf,"utf8")); const t=Date.now();
        await ready(c,world,Number(port)); console.log(`bring-in: it serves (${((Date.now()-t)/1000).toFixed(1)} s waited)`);' _ "$OPS/place-created-world.mjs" "$E/placement.json" "$D/worlds/worlds/$W" "$PORT" || no "it does not serve within 60 s"
      [ -z "$MEMORY" ] || [ "$(systemctl show "worldd@$W" -p MemoryMax --value)" = $((${MEMORY%G} * 1073741824)) ] || no "its limit is not $MEMORY: $(limit)"
      say "its limit: $(limit)"
      say "its first start took $((($(systemctl show "worldd@$W" -p ActiveEnterTimestampMonotonic --value) - $(systemctl show "worldd@$W" -p ExecMainStartTimestampMonotonic --value)) / 1000000)) s (its unit allows $(systemctl show "worldd@$W" -p TimeoutStartUSec --value)), starts again $(systemctl show "worldd@$W" -p NRestarts --value), memory at most $(peak) MB"
      # Its units' settings beside those of the owner's other world: the same option names, or it says which differ.
      o=$(instance_of "$OWNER_OF"); opts() { { grep -oE -- '--[a-z-]+' "$E/gateway-$1.env"; ls "/etc/systemd/system/worldd@$1.service.d" 2> /dev/null; } | sort -u; }
      if k=$(diff <(opts "$o") <(opts "$W")); then say "its settings have the same options as $OWNER_OF's"; else say "options that differ from $OWNER_OF's (< only there, > only here): $(echo "$k" | grep '^[<>]' | tr '\n' ' ')"; fi
      echo "$PORT" > "$H/port"; mark 3 ;;
    4)
      [ -f "$H/authority.json.before" ] || cp -p "$MAP" "$H/authority.json.before"
      row "$MAP" "owners' map before"
      mapfile -t k < <(settings)
      DIRECTORYD_WORLD_STORE=$D/worlds/directory "$L/register-world" "$SLUG" --instance "$W" --creator "$OWNER" --label "$LABEL" "${k[@]}" --authority "$MAP" 2>&1 | mask
      # with a folder for a store, what root just wrote there belongs to the directory's account
      [ ! -d "$D/worlds/directory" ] || find "$D/worlds/directory" -user root -newer "$H/done.3" -exec chown souls:souls {} +
      [ "$(instance_of "$SLUG")" = "$W" ] || no "register-world did not write the owners' map"
      row "$MAP" "owners' map after register-world"
      # Archive asks for lineage, zone and port, which a create writes and register-world does not. The same writer as a create's.
      node --input-type=module -e '
        import {readFileSync} from "node:fs"; const [ops,path,slug,id,port]=process.argv.slice(2); const {atomic}=await import(ops);
        process.setegid("souls"); const m=JSON.parse(readFileSync(path,"utf8")), r=m.worlds[slug], [lineage,scope,n]=id.split("-");
        if(r?.instance!==id) throw Error("not this world"); m.worlds[slug]={instance:id,creator:r.creator,lineage,zone:`${scope}:${n}`,port:Number(port)}; await atomic(path,m);' _ "$OPS/place-created-world.mjs" "$MAP" "$SLUG" "$W" "$(cat "$H/port")"
      row "$MAP" "owners' map after"
      # By value, not by order: register-world writes the map sorted, whatever order it had (26 Dec: a false alarm on it).
      node -e '
        const f=require("fs"),[a,b,s]=process.argv.slice(1),read=(p)=>JSON.parse(f.readFileSync(p,"utf8")),
          flat=(v)=>JSON.stringify(v,(k,o)=>o&&typeof o==="object"&&!Array.isArray(o)?Object.fromEntries(Object.entries(o).sort(([p],[q])=>p<q?-1:1)):o),
          x=read(a),y=read(b),names=[...new Set([...Object.keys(x.worlds),...Object.keys(y.worlds)])].filter((n)=>n!==s),
          other=names.filter((n)=>flat(x.worlds[n]??null)!==flat(y.worlds[n]??null)),rest=(m)=>{const{worlds,aliases,...r}=m;return flat([r,aliases??{}])};
        if(other.length||rest(x)!==rest(y)){console.error("bring-in: changed besides this world: "+(other.join(", ")||"something outside the rows"));process.exit(1)}
        console.log(`bring-in: every other row of it is as before (${names.length} compared by value)`)' "$H/authority.json.before" "$MAP" "$SLUG"
      say "the file: $(stat -c '%U:%G %a' "$MAP"), before $(stat -c '%U:%G %a' "$H/authority.json.before")"
      curl -fsS -m 10 "$(conf directory)/v1/worlds" | node -e 'let s="";process.stdin.on("data",(d)=>s+=d).on("end",()=>{const r=JSON.parse(s).worlds.find((x)=>x.name===process.argv[1]);console.log("bring-in: the directory lists: "+JSON.stringify(r));process.exit(r?0:1)})' "$SLUG" | mask
      mark 4 ;;
    5)
      [ -f "$H/routes.json.before" ] || cp -p "$ROUTES" "$H/routes.json.before"
      row "$ROUTES" "routes before"
      as_souls node --input-type=module -e '
        import {readFileSync} from "node:fs"; const [mod,file,slug,id,port,world]=process.argv.slice(1); const {updateWorldRoute}=await import(mod);
        const {stream}=JSON.parse(readFileSync(`${world}/views/world.json`,"utf8")); if(!/^views\/(?:[A-Za-z0-9._-]+\/)+$/.test(stream)) throw Error("its stream has no path");
        await updateWorldRoute(file,slug,{canonical:true,gateway:`http://127.0.0.1:${port}`,stream:`/s/w/${id}/${stream}`,history:`/s/w/${id}/history/`},{begin:false});' "$OPS/proxy/route-config.mjs" "$ROUTES" "$SLUG" "$W" "$(cat "$H/port")" "$D/worlds/worlds/$W"
      row "$ROUTES" "routes after"
      systemctl start souls-routes.service
      [ -f "/var/lib/souls-routes/slugs/$SLUG" ] || no "souls-routes.service made no slugs/$SLUG"
      mark 5 ;;
    6)
      systemctl show "worldd@$W" "souls-gateway@$W" -p Id -p ActiveState -p NRestarts -p MemoryCurrent -p MemoryPeak -p MemoryMax | mask | paste -sd ' ' -
      say "its limit: $(limit)"
      say "its owner line, written by the directory: $(grep -c '^# souls-creator/1 ' "$D/worlds/worlds/$W/tokens" || true) (0: God Mode for its owner begins with the first Soul that joins, or the directory's next start)"
      same tell; return 0 ;;
  esac
  same
}

back() {
  local to f
  if done_ 4 || [ -n "$(instance_of "$SLUG")" ]; then
    # archive refuses a world without a route (archive-address-missing), so between 4 and 5 the way out is on, then back
    done_ 5 || say "it is listed and has no route yet: do step 5 first, archive refuses it until then"
    say "it is listed: take it away with"; echo "  node $OPS/archive-world.mjs archive $SLUG"; echo "  (then the line that prints, and to have it back: node $OPS/archive-world.mjs restore $SLUG)"
    return 0
  fi
  [ -d "$H" ] || { say "nothing to take back"; return 0; }
  to=$D/bring-in/$SLUG.aside-$(date -u +%Y%m%dT%H%M%SZ); mkdir -p "$to"
  if [ -n "$W" ]; then
    systemctl stop "souls-gateway@$W" "worldd@$W" 2> /dev/null || true
    for f in "/etc/systemd/system/worldd@$W.service.d" "/etc/systemd/system/multi-user.target.wants/worldd@$W.service" "/etc/systemd/system/multi-user.target.wants/souls-gateway@$W.service" "$E/gateway-$W.env" "$D/views/w/$W" "$D/worlds/worlds/$W"; do
      if [ -e "$f" ] || [ -L "$f" ]; then mv "$f" "$to/$(echo "$f" | tr / _)"; fi
    done
    systemctl daemon-reload; systemctl reset-failed "worldd@$W" "souls-gateway@$W" 2> /dev/null || true
  fi
  if [ -f "$H/others" ]; then same tell; fi
  mv "$H" "$to/steps"
  say "taken back; its files are in $(basename "$to"), nothing deleted. $([ ! -e "$to/steps/started" ] && echo "Its build's record stays in the store: no world reads it" || echo "It ran: its build's record and its log stay in the store; no world reads them, and the next seed gets another name")"
}

case $WHAT in
  check) check ;;
  state) for k in 1 2 3 4 5; do echo "step $k: $(cat "$H/done.$k" 2> /dev/null || echo 'not done')"; done; [ -z "$W" ] || ! done_ 3 || echo "memory limit: $(limit)" ;;
  back) back ;;
  all) check; for k in 1 2 3 4 5 6; do say "== step $k"; step "$k"; done ;;
  *) step "$WHAT" ;;
esac
