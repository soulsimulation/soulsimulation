#!/usr/bin/env bash
# town-day.sh <commit of the release that serves> <step>     as root on the machine that serves; for one world, by its public name.
# The server's three steps before and after a town goes into a running world, each with its check and its way back:
#   check        reads only: programs, build, form of the ground, limit, memory, copies off the machine, the page's old picture
#   room         its memory limit to 3 GB (TO), at once and for good (55-memory.conf beside its place.conf)    back: room-back
#   blocks       its ground into blocks: one restart                                                          back: one-piece
#   views        its page draws the world itself, no longer the old published picture; no restart             back: views-back
#   state        what stands now
# It calls only the release's own programs (<release>/bin/deploy), never the installed ones of the same name. It holds the
# release's lock from first to last, so it never runs beside a release. Every step looks whether any OTHER world started again.
set -euo pipefail
no() { echo "town-day: STOP: $*" >&2; exit 1; }
say() { echo "town-day: $*"; }
D=${SOULS_DATA:-/var/lib/souls} E=/etc/souls SLUG=${TOWN_SLUG:-mars-college-2027} TO=${TO:-3G} SHA=${1:-} WHAT=${2:-}
PAGE=${TOWN_PAGE:-https://soul.game/w/$SLUG/} BIND=${SOULS_CUTOVER_BINDING:-$E/cutover-binding.json} FENCE=${TOWN_FENCE:-/srv/sim-worlds/production/tools/world-launcher/cutover.mjs}
[[ "$SHA" =~ ^[0-9a-f]{40}$ ]] && [[ "$WHAT" =~ ^(check|room|room-back|blocks|one-piece|views|views-back|state)$ ]] || { sed -n 2,12p "$0"; exit 2; }
[ "$(id -u)" = 0 ] || no "run as root"
[[ "$TO" =~ ^[2-6]G$ ]] || no "TO is 2G to 6G"
REL=$D/releases/$SHA DEPLOY=$D/releases/$SHA/bin/deploy H=$D/town-day/$SLUG
[ -x "$DEPLOY" ] || no "no $DEPLOY: is this the commit of the release that serves?"
exec 9> "$D/worlds/release.lock"; flock -n 9 || no "a release is running (worlds/release.lock)"
W=$(node -e 'const w=JSON.parse(require("fs").readFileSync(process.argv[1],"utf8")).worlds[process.argv[2]];process.stdout.write(w?.instance??"")' "$E/placement-data/authority.json" "$SLUG")
[[ "$W" =~ ^[0-9a-f]{32}-[0-9a-f]{32}-[0-9]+$ ]] || no "no world $SLUG in the owners' map"
U=worldd@$W.service DROP=/etc/systemd/system/worldd@$W.service.d F=$D/worlds/worlds/$W
[ -d "$F" ] && [ -d "$DROP" ] || no "$SLUG is not placed on this machine"
install -d -m 700 "$H"
# The store's settings, as the release's own script reads them for deploy; never printed. Without them the pin would be read from a folder.
if [ -f "$E/directory.env" ]; then set -a; . "$E/directory.env"; set +a; fi
if [ -r "$E/secrets.env" ]; then
  while IFS='=' read -r k v; do
    k=${k#export }
    case $k in DIRECTORY_STORE_* | AWS_ACCESS_KEY_ID | AWS_SECRET_ACCESS_KEY | AWS_DEFAULT_REGION) v=${v%\"} v=${v#\"} v=${v%\'} v=${v#\'}; export "$k=$v" ;; esac
  done < "$E/secrets.env"
fi
export WORLDS_ROOT=$D/worlds
cg() { echo "/sys/fs/cgroup$(systemctl show "$U" -p ControlGroup --value)"; }
limit() { local m; m=$(cat "$(cg)/memory.max"); [ "$m" = max ] && echo 999999 || echo $((m / 1048576)); }
held() { awk '$1=="anon"||$1=="shmem"{n+=$2}END{print int(n/1048576)}' "$(cg)/memory.stat"; }
most() { echo $(($(cat "$(cg)/memory.peak" 2> /dev/null || echo 0) / 1048576)); }
unit() { echo "its unit $(systemctl show "$U" -p ActiveState --value), new starts $(systemctl show "$U" -p NRestarts --value), up since $(systemctl show "$U" -p ActiveEnterTimestamp --value)"; }
memory() { echo "memory: limit $(limit) MB, holds $(held) MB, most since its start $(most) MB"; }
others() {
  systemctl list-units --all --plain --no-legend 'worldd@*' 'souls-*' | awk '{print $1}' | grep '\.service$' | sort -u | while read -r u; do
    [ "$u" != "$U" ] && [ "$(systemctl show "$u" -p Type --value)" != oneshot ] || continue
    echo "$u $(systemctl show "$u" -p MainPID -p NRestarts -p ActiveState | tr '\n' ' ')"
  done
}
alone() { local now; now=$(others); if [ "$now" = "$BEFORE" ]; then say "every other unit as before: $(echo "$now" | wc -l | tr -d ' ') units, same processes"; else say "OTHER UNITS DIFFER (this step does not touch them; look at the named ones):"; diff <(echo "$BEFORE") <(echo "$now") || true; fi; }
# What the world says of its copies off the machine and of its ground; its file is large and written every two seconds.
health() {
  node -e 'const fs=require("fs"),t=fs.readFileSync(process.argv[1],"utf8");let j=null;try{j=JSON.parse(t)}catch{}
    const bad=/^(stopped|degraded|fenced|claim-taken|off)$/;let n=0;const o=[];
    for(const k of ["stream","stream_backup","shipping","backup","archive","tiles","disk"]){const v=j?.[k]?.state??(new RegExp("\""+k+"\":\\{\"state\":\"([^\"]*)").exec(t)?.[1]);if(v&&bad.test(v)&&k!=="tiles"&&!(k==="backup"&&v==="off"&&process.env.TOWN_NO_BUCKET==="1"))n++;o.push(k+" "+(v??"-")+(j?.[k]?.behind_s?" ("+j[k].behind_s+" s behind)":""))}
    console.log("health: "+o.join(", "));process.exit(n?1:0)' "$F/health.json"
}
page() { curl -sS -m 25 -H 'accept: text/html' -H 'cache-control: no-cache' "$PAGE" | grep -oE '"v2Views":(true|false)' | head -1 | cut -d: -f2 || true; }
static() { node -e 'const b=JSON.parse(require("fs").readFileSync(process.argv[1],"utf8")),w=(Array.isArray(b.worlds)?b.worlds:[b]).find(x=>x.canonicalSlug===process.argv[2]);process.stdout.write(!w?"unbound":w.staticDir??"none")' "$BIND" "$SLUG"; }
built() {
  local pin want; pin=$("$DEPLOY" pinned "$W") || no "its pin does not read"
  want=$(node -e 'process.stdout.write(JSON.parse(require("fs").readFileSync(process.argv[1],"utf8")).artifacts.find(a=>a.name==="worldd")?.hash??"")' "$REL/manifest.json")
  [ -n "$want" ] && [ "$pin" = "$want" ] || no "$SLUG runs build ${pin:0:16}, this release's is ${want:0:16}: the wrong commit, or the release left it behind"
  say "it runs this release's build ${pin:0:16}"
}
form() { "$DEPLOY" tiles "$W" | sed 's/^/     /'; }
inblocks() { "$DEPLOY" tiles "$W" | head -1 | grep -q 'in blocks'; }
# <the static folder, or empty to take it out>: that one line of that one world; the file replaced whole, its owner and rights kept
bind() {
  node --input-type=module -e 'import fs from "node:fs";const [,file,slug,dir,fence]=process.argv;const b=JSON.parse(fs.readFileSync(file,"utf8")),w=(Array.isArray(b.worlds)?b.worlds:[b]).find(x=>x.canonicalSlug===slug);
    if(!w)throw Error("not bound");if(dir)w.staticDir=dir;else delete w.staticDir;
    if(fs.existsSync(fence)){const {cutoverFence}=await import(fence);cutoverFence({binding:structuredClone(b)});console.log("town-day: the launcher\x27s own check takes the new file")}else console.log("town-day: the launcher\x27s check was not found; the launcher keeps its last good file if this one is bad");
    const s=fs.statSync(file),t=file+".town.new";fs.writeFileSync(t,JSON.stringify(b,null,2)+"\n",{mode:s.mode&0o777});fs.chmodSync(t,s.mode&0o777);fs.chownSync(t,s.uid,s.gid);fs.renameSync(t,file)' "$BIND" "$SLUG" "$1" "$FENCE"
}
shows() { local want=$1 v='' n; for n in $(seq 30); do v=$(page); [ "$v" = "$want" ] && { say "the public page says v2Views $v"; return 0; }; sleep 3; done; no "the public page still says v2Views ${v:-nothing} after 90 s"; }
BEFORE=$(others)

case $WHAT in
  check | state)
    ls -l --time-style=long-iso "$DEPLOY" /usr/local/lib/souls/deploy 2> /dev/null | awk '{print "     "$6" "$7"  "$8}'
    built; form; say "$(unit)"; say "$(memory)"; health || say "LOOK: a copy off the machine does not go on; don't begin blocks"
    say "machine: $(free -m | awk '/^Mem/{print $7" MB free for use of "$2}'), disk $(df -h --output=avail "$F" | tail -1 | tr -d ' ') free, its folder $(du -sh "$F" | cut -f1)"
    say "limit files: $(systemctl show "$U" -p DropInPaths --value | tr ' ' '\n' | xargs -rn1 basename | tr '\n' ' ')"
    say "old picture folder in the binding: $(static); the public page says v2Views $(page)"; say "nothing was changed" ;;
  room)
    built; now=$(limit) want=$(($(numfmt --from=iec "$TO") / 1048576))
    [ "$now" -le "$want" ] || no "its limit is $now MB already, more than $want"
    [ "$(free -m | awk '/^Mem/{print $7}')" -gt $((want + 1024)) ] || no "the machine has less than $((want + 1024)) MB free for use"
    [ -f "$H/room" ] || echo "$now" > "$H/room"
    systemctl set-property --runtime "$U" "MemoryMax=$TO"
    printf '# Written by town-day.sh: a town goes into this world while it runs.\n[Service]\nMemoryMax=%s\n' "$TO" > "$DROP/55-memory.conf"; chmod 644 "$DROP/55-memory.conf"
    systemctl daemon-reload; [ "$(limit)" = "$want" ] || no "the kernel holds it to $(limit) MB, not $want"
    say "limit: $now MB before, $(limit) MB now"; say "$(unit)"; alone ;;
  room-back)
    [ -f "$H/room" ] || no "this script raised nothing"
    was=$(cat "$H/room"); [ $(($(held) * 5 / 4)) -lt "$was" ] || no "it holds $(held) MB now: too much for $was MB. Leave it, or ask again after its next start"
    rm -f "/run/systemd/system.control/$U.d/50-MemoryMax.conf" "$DROP/55-memory.conf"; systemctl daemon-reload
    [ "$(limit)" = "$was" ] || no "the kernel holds it to $(limit) MB, not $was"
    rm -f "$H/room"; say "limit back: $(limit) MB"; say "$(unit)"; alone ;;
  blocks)
    built; ! inblocks || { form; no "its ground is in blocks already: nothing to do"; }
    [ "$(limit)" -ge 3072 ] || no "its limit is $(limit) MB: do room first"
    health || no "a copy off the machine does not go on: mend that first"
    say "$(memory)"; "$DEPLOY" tiles "$W" --into-blocks || { form; say "$(unit)"; alone; no "it says why above; nothing else was done"; }
    form; inblocks || no "it doesn't say blocks"; say "$(unit)"; say "$(memory)"; health || true; alone
    say "NOW: an export as its creator, and same.py against the one before" ;;
  one-piece)
    built; inblocks || { form; no "its ground is in one piece: nothing to do"; }
    "$DEPLOY" tiles "$W" --into-one-piece || { form; say "$(unit)"; alone; no "it says why above (too large: take the town out first)"; }
    form; say "$(unit)"; say "$(memory)"; alone ;;
  views)
    dir=$(static); [ "$dir" != unbound ] || no "$SLUG is not in $BIND"
    [ "$dir" != none ] || no "it has no old picture folder in the binding: nothing to do; the page says v2Views $(page)"
    echo "$dir" > "$H/views"; cp -p "$BIND" "$H/cutover-binding.before.json"
    bind ''; shows false; say "the old files stay in their folder ($(ls "$dir" 2> /dev/null | wc -l | tr -d ' ') files)"; say "$(unit)"; alone ;;
  views-back)
    [ -s "$H/views" ] || no "this script switched nothing off"
    [ "$(static)" = none ] || no "the binding names a folder already: $(static)"
    bind "$(cat "$H/views")"; shows true; rm -f "$H/views"; say "$(unit)"; alone ;;
esac
say "$WHAT: done $(date -u +%H:%M:%SZ)"
