#!/usr/bin/env bash
# install.sh launcher (#9982) under a real systemd: plan, apply and undo on a machine with a serving world, a sleeping
# one, a gateway, the agents' relay and the alarm daemon. Run as root on a disposable Linux machine on which
# `install.sh apply` has run (sleep-linux.yml's job `install`), never on one that serves anyone.
#
#   launcher-step.sh <install.sh> <sleeper> <the new supervisor> [<folder with the older supervisor and units>]
#
# The world is the stand-in one (v2/crates/supervisor/examples/sleeper.rs). Without a folder the older units are this
# tree's with one setting taken back, and the older launcher is the one installed.
set -euo pipefail
INSTALL=$(realpath "$1") SLEEPER=$(realpath "$2") NEW=$(realpath "$3") OLD=${4:-}
HERE=$(cd "$(dirname "$0")/.." && pwd)
[ "$(id -u)" = 0 ] || { echo "run as root on a disposable machine" >&2; exit 2; }
LIB=/usr/local/lib/souls DATA=/var/lib/souls ETC=/etc/souls UNITS=/etc/systemd/system
export WORLDS_ROOT=$DATA/worlds
T=$(mktemp -d)
sha=$(printf 'c%.0s' $(seq 40)) rel=$DATA/releases/$sha
name() { printf '%032x-%s1-0' "$1" "$(printf '0%.0s' $(seq 31))"; }
awake=$(name 1) asleep=$(name 2)
fail() { echo "FAIL: $*" >&2; [ ! -f "$T/out" ] || sed 's/^/  | /' "$T/out" >&2; exit 1; }
ok() { echo "ok: $*"; }
until_true() { local k; for k in $(seq 200); do "$@" && return 0; sleep 0.1; done; return 1; }

# --- the machine: older files, a release beside them, and what runs
if [ -n "$OLD" ]; then
  install -m 755 "$OLD/supervisor" "$LIB/supervisor"
  for u in worldd@ souls-gateway@ souls-agents; do install -m 644 "$OLD/$u.service" "$UNITS/$u.service"; done
else
  sed -i 's/^RestartPreventExitStatus=.*/RestartPreventExitStatus=75/' "$UNITS/worldd@.service"
fi
printf '#!/bin/sh\nexec sleep infinity\n' > "$LIB/gatewayd"
systemctl daemon-reload
systemctl restart souls-alarms.service
h=$("$LIB/supervisor" hash "$SLEEPER")
mkdir -p "$WORLDS_ROOT/builds/$h" "$WORLDS_ROOT/worlds/$awake" "$WORLDS_ROOT/worlds/$asleep"
install -m 755 "$SLEEPER" "$WORLDS_ROOT/builds/$h/worldd"
now=$(date +%s)
for k in $(seq 1 200); do echo "$(((now + k * 20) * 1000000))"; done > "$WORLDS_ROOT/worlds/$awake/due"
echo "$(((now + 86400) * 1000000))" > "$WORLDS_ROOT/worlds/$asleep/due"
for w in "$awake" "$asleep"; do "$LIB/supervisor" pin "$w" "$h" > /dev/null; done
echo 'GATEWAYD_ARGS=' > "$ETC/gateway-$awake.env"
chown -R souls:souls "$WORLDS_ROOT"
systemctl start "worldd@$awake" "worldd@$asleep" "souls-gateway@$awake" souls-agents.service
serves() { [ "$(systemctl is-active "worldd@$1")" = active ]; }
sleeps() { [ "$(systemctl is-active "worldd@$1")" = inactive ] && grep -q "^$1 " "$WORLDS_ROOT/directory/alarms/local"; }
until_true serves "$awake" || fail "the serving world does not serve"
until_true sleeps "$asleep" || fail "the sleeping world does not sleep"

field() { printf '{"name":"%s","hash":"%s","bytes":%s}' "$1" "1220$(sha256sum < "$2" | cut -c1-64)" "$(wc -c < "$2")"; }
listing() { # <folder> <name>...
  local d=$1 n sep=
  shift
  printf '{"commit":"%s","version":"0.0.1","artifacts":[\n' "$sha"
  for n in "$@"; do printf '%s' "$sep"; field "$n" "$d/$n"; sep=$',\n'; done
  printf '\n]}\n'
}
FILES=(supervisor worldd@.service souls-gateway@.service souls-agents.service)
release() { # the release's folder as release.sh stages it, the list's hash in $list
  rm -rf "$rel"
  mkdir -p "$rel/launcher"
  listing "$LIB" gatewayd directoryd > "$rel/manifest.json"
  install -m 755 "$NEW" "$rel/launcher/supervisor"
  for u in "${FILES[@]:1}"; do install -m 644 "$HERE/units/$u" "$rel/launcher/$u"; done
  relist
}
relist() { listing "$rel/launcher" "${FILES[@]}" > "$rel/launcher/files.json"; list=1220$(sha256sum < "$rel/launcher/files.json" | cut -c1-64); }

# The step as the workflow runs it: through `remote`, with a stand-in for ssh that runs the command here.
printf '#!/bin/sh\nshift\nexec bash -c "$1"\n' > "$T/ssh" && chmod 755 "$T/ssh"
step() {
  INSTALL_TARGET=here INSTALL_SSH="$T/ssh" bash "$INSTALL" remote launcher "$@" > "$T/out" 2>&1
  local s=$?
  ! grep -qF -e "$awake" -e "$asleep" "$T/out" || fail "the output names a world"
  return $s
}
# Every file and its bytes, mode and owner, but what the worlds and the relay themselves write
files() {
  find "$LIB" "$ETC" "$UNITS" "$DATA" \( -path "$WORLDS_ROOT" -o -path "$ETC/launcher-before" -o -path "$DATA/releases" -o -path "$DATA/cost" \) -prune -o \( -type f -o -type l \) -print0 |
    sort -z | xargs -0 stat -c '%n %a %U:%G' > "$T/s"
  find "$LIB" "$ETC" "$UNITS" -path "$ETC/launcher-before" -prune -o -type f -print0 | sort -z | xargs -0 sha256sum >> "$T/s"
  cat "$T/s"
}
SERVICES=("worldd@$awake" "souls-gateway@$awake" souls-agents souls-alarms)
pids() { local u; for u in "${SERVICES[@]}"; do echo "$(systemctl is-active "$u") $(systemctl show -p MainPID,NRestarts --value "$u" | tr '\n' ' ')"; done; }
same() { # <what> <files before> <pids before>
  files > "$T/files.now"
  pids > "$T/pids.now"
  cmp -s "$2" "$T/files.now" || fail "$1: files changed: $(diff "$2" "$T/files.now" | head -20)"
  cmp -s "$3" "$T/pids.now" || fail "$1: a service changed its process: $(cat "$3" "$T/pids.now")"
}
sleep 2
[ "$(pids | grep -c '^active ')" = 4 ] || fail "not all four services run: $(pids)"
laid=$(stat -c %Y "$LIB/supervisor")
release
files > "$T/files.0"
pids > "$T/pids.0"

# --- plan
step plan "$sha" || fail "plan refused"
cat "$T/out"
grep -qF "$list" "$T/out" || fail "plan does not give the list's hash"
grep -qx "would replace $LIB/supervisor" "$T/out" || fail "plan does not name the launcher"
grep -qx "would start, stop or restart: nothing" "$T/out" || fail "plan does not say that nothing restarts"
grep -q "^running now: 1 worlds, 1 gateways, 1 relay, 1 alarm daemon" "$T/out" || fail "plan miscounts what runs"
same "plan" "$T/files.0" "$T/pids.0"
ok "plan names the files by hash and changes nothing"

# --- refusals change nothing
! step apply "$sha" "1220$(printf '0%.0s' $(seq 64))" || fail "a list of another hash was laid"
grep -q 'not the one named' "$T/out" || fail "the refusal does not say why"
same "another list" "$T/files.0" "$T/pids.0"
echo '# later' >> "$rel/launcher/worldd@.service"
! step apply "$sha" "$list" || fail "a staged file that is not the list's was laid"
same "a changed file" "$T/files.0" "$T/pids.0"
release
ok "another list and a changed file are refused"

# --- a unit systemd refuses: everything goes back
sed -i '/^ExecStart=/d' "$rel/launcher/souls-gateway@.service" # a service without one is refused at its load
relist
! step apply "$sha" "$list" || fail "a unit that systemd refuses was left in place"
grep -q 'what stood there is back' "$T/out" || fail "the refusal does not say that all is back"
same "a refused unit" "$T/files.0" "$T/pids.0"
[ "$(systemctl show -p LoadState --value "souls-gateway@$awake")" = loaded ] || fail "systemd still holds the refused unit"
release
ok "a unit systemd refuses puts everything back"

# --- killed half way: a second apply refuses, undo puts back
mkdir -p "$T/bin"
# (at the reload, or, where no unit changes, as systemd is asked for the units)
printf '#!/bin/sh\ncase "$*" in daemon-reload | *LoadState*) kill -KILL $PPID ;; esac\nexec %s "$@"\n' "$(command -v systemctl)" > "$T/bin/systemctl"
chmod 755 "$T/bin/systemctl"
! PATH="$T/bin:$PATH" step apply "$sha" "$list" || fail "the killed apply ended well"
! cmp -s "$LIB/supervisor" "$rel/launcher/supervisor" && fail "the kill came before anything was laid"
! step apply "$sha" "$list" || fail "an apply went over an unfinished one"
grep -q 'did not finish: launcher undo first' "$T/out" || fail "the refusal does not say what to do"
step undo || fail "undo after a killed apply"
same "undo after a killed apply" "$T/files.0" "$T/pids.0"
ok "an apply killed half way is undone"

# --- apply
step apply "$sha" "$list" || fail "apply refused"
cat "$T/out"
pids > "$T/pids.1"
cmp -s "$T/pids.0" "$T/pids.1" || fail "a service changed its process: $(cat "$T/pids.0" "$T/pids.1")"
for n in "${FILES[@]}"; do
  at=$UNITS/$n
  [ "$n" != supervisor ] || at=$LIB/$n
  cmp -s "$rel/launcher/$n" "$at" || fail "$n is not the release's"
done
files > "$T/files.1"
{ diff "$T/files.0" "$T/files.1" || true; } | sed -n 's/^> [0-9a-f]\{64\}  //p' | sort > "$T/laid"
while read -r f; do case $f in "$LIB/supervisor" | "$UNITS/worldd@.service" | "$UNITS/souls-gateway@.service" | "$UNITS/souls-agents.service") ;; *) fail "apply changed $f" ;; esac; done < "$T/laid"
[ "$(diff "$T/files.0" "$T/files.1" | grep -c '^>')" = "$(grep -c . "$T/laid")" ] || fail "apply changed a mode or an owner"
[ "$(stat -c '%a %U' "$ETC/launcher-before")" = "700 root" ] || fail "what stood there is not root's alone"
systemctl show -p NeedDaemonReload --value "worldd@$awake" | grep -qx no || fail "systemd has not read the units"
step_which() { bash "$INSTALL" launcher which > "$T/out" 2>&1 || fail "which"; }
step_which
grep -qx "launcher: commit $sha" "$T/out" && grep -q 'alarm daemon runs another one' "$T/out" || fail "which does not give the commit and the older daemon"
ok "apply lays only: $(tr '\n' ' ' < "$T/laid"), and every service keeps its process"
# `which` goes by the list the step laid it by: not by a later release that stages the same launcher, nor by no release
later=$DATA/releases/$(printf 'd%.0s' $(seq 40))
cp -R "$rel" "$later" && sed -i 's/"commit":"c*"/"commit":"'"${later##*/}"'"/' "$later/launcher/files.json" && touch "$later/launcher/files.json"
mv "$rel" "$T/rel"
step_which
grep -qx "launcher: commit $sha" "$T/out" || fail "which names the release that staged the same launcher later"
rm -rf "$later"
step_which
grep -qx "launcher: commit $sha" "$T/out" || fail "which does not name the commit once its release's folder is gone"
mv "$T/rel" "$rel"
ok "which names the commit it was laid from"
step apply "$sha" "$list" || fail "a second apply refused"
grep -q 'nothing to change' "$T/out" || fail "a second apply changed something"
same "a second apply" "$T/files.1" "$T/pids.0"
ok "a second apply changes nothing"

# --- the new files at work: a world restarts, the sleeping one is woken through the daemon that still runs
readies() { grep -c ' ready' "$WORLDS_ROOT/health/$1.log" || true; }
again() { [ "$(readies "$1")" -gt "$2" ] && serves "$1"; }
restarts() {
  local r
  r=$(readies "$awake")
  systemctl kill -s KILL "worldd@$awake"
  until_true again "$awake" "$r" || fail "$1: a killed world does not come back: $(systemctl status "worldd@$awake" --no-pager | tail -20)"
}
wakes() {
  local r
  until_true sleeps "$asleep" || fail "$1: the sleeping world does not sleep"
  r=$(readies "$asleep")
  "$LIB/supervisor" wake "$asleep" || fail "$1: the daemon did not take the call"
  until_true again "$asleep" "$r" || [ "$(readies "$asleep")" -gt "$r" ] || fail "$1: the sleeping world was not woken"
  until_true sleeps "$asleep" || fail "$1: the woken world does not sleep again"
}
restarts "new files"
wakes "new files"
ok "with the new files a killed world comes back, and the daemon that still runs wakes a sleeping one"

# --- undo: first one whose word to systemd fails, once; the next tells it, though the units are back already
pids > "$T/pids.2"
printf '#!/bin/sh\nif [ "$*" = daemon-reload ] && mkdir %s 2> /dev/null; then exit 1; fi\nexec %s "$@"\n' "$T/failed" "$(command -v systemctl)" > "$T/bin/systemctl"
! PATH="$T/bin:$PATH" step undo || fail "an undo that systemd was not told of ended well"
[ -d "$T/failed" ] || fail "the undo did not tell systemd"
grep -q 'then launcher undo again' "$T/out" || fail "the failed undo does not say what to do"
[ "$(systemctl show -p NeedDaemonReload --value "worldd@$awake")" = yes ] || fail "the failed undo left no unit that systemd has not read"
step undo || fail "undo refused"
[ "$(systemctl show -p NeedDaemonReload --value "worldd@$awake")" = no ] || fail "after the second undo systemd still has the step's units"
cat "$T/out"
same "undo" "$T/files.0" "$T/pids.2"
[ ! -e "$ETC/launcher-before" ] || fail "undo leaves its folder"
step_which
grep -qx "launcher: laid $laid" "$T/out" && grep -q 'alarm daemon runs this one' "$T/out" || fail "which does not give the date it was first laid ($laid)"
restarts "undone"
wakes "undone"
ok "undo puts every file back, and worlds restart and wake as before"
step undo && grep -q 'nothing to undo' "$T/out" || fail "a second undo"

# --- another hand laid it since: undo refuses
step apply "$sha" "$list" || fail "the third apply refused"
echo '# by hand' >> "$UNITS/souls-agents.service"
files > "$T/files.3"
pids > "$T/pids.3"
! step undo || fail "undo went over a file laid since"
same "undo after another hand" "$T/files.3" "$T/pids.3"
sed -i '$d' "$UNITS/souls-agents.service"
step undo || fail "the last undo"
ok "undo does not go over what another hand laid"

# --- the full install refuses a machine with worlds, unless it is told
if [ -n "${BUNDLE:-}" ]; then
  pids > "$T/pids.4"
  ! bash "$BUNDLE/install.sh" apply --from "$BUNDLE" > "$T/out" 2>&1 || fail "a full install went over a machine with worlds"
  grep -q -- '--machine-has-worlds' "$T/out" || fail "the refusal does not name the option"
  same "a refused full install" "$T/files.0" "$T/pids.4"
  bash "$BUNDLE/install.sh" plan --from "$BUNDLE" > "$T/out" 2>&1 && grep -q 'apply will refuse' "$T/out" || fail "its plan does not say so"
  bash "$BUNDLE/install.sh" apply --from "$BUNDLE" --machine-has-worlds > "$T/out" 2>&1 || fail "told of the worlds it still refuses"
  ok "a full install refuses a machine with worlds unless it is told so"
fi

systemctl stop "worldd@$awake" "worldd@$asleep" "souls-gateway@$awake" souls-agents.service
systemctl reset-failed "worldd@$awake" "worldd@$asleep" 2> /dev/null || true
rm -rf "$rel" "$WORLDS_ROOT/worlds/$awake" "$WORLDS_ROOT/worlds/$asleep" "$WORLDS_ROOT/builds/$h" "$ETC/gateway-$awake.env" "$T"
echo "launcher-step: all passed"
