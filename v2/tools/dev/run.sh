#!/usr/bin/env bash
# One command for a local world of the new engine (V3, #4039): N2's test world served by `worldd`, its gateway
# (`gatewayd`), the directory with the dev sign-in (`directoryd --test-sign-in`), the viewers' origin
# (`tools/origin/origin.mjs`) and the page (`v2/web`, built from this checkout), behind the front door's own routing
# (`tools/ops/proxy/soul-game.caddy`, its addresses replaced), all on loopback. No model runs: the engine has no mind.
#
#   v2/tools/dev/run.sh [--port <n>] [--dir <folder>] [--host <name>] [--facts <file>] [--stock <file>] [--client <folder>]
#   v2/tools/dev/run.sh --copy <template or export file> [--page] [--with-soul] [--at <x,z>] [--port <n>] [--client <folder>]
#   v2/tools/dev/run.sh --copy <template or export file> --dir <folder> [...]   a copy that stays; from then on:
#   v2/tools/dev/run.sh --dir <folder> [--page] [--with-soul]
#   v2/tools/dev/run.sh --dir <folder> --back [<number>]   the world as it was before another engine ran it
#   each with --plan: says what it would download and build, with sizes, and does nothing
#
# It prints `ready <url>` and runs until it is stopped (Ctrl-C or SIGTERM), which stops everything it started.
# SIGUSR1, once it is ready, restarts the world server alone on the same folder and socket (the gateway reconnects; a
# survey's page stays open): it prints `restarted worldd`, or `restart-failed <why>` and ends as a program that ends. A copy
# whose programs were replaced while it runs is left running as it is: `restart-refused <why>`.
#
#   --port  the page's port (default 7400); the directory, the gateway and the origin take the next three.
#   --dir   everything the run writes (default <repo>/.local/v2-dev): the world's folder, the accounts, the logs
#           (`logs/`). A folder that already holds a world serves it again; a new folder seeds a new world. With --copy,
#           and for a folder made so, see "a copy that stays" below.
#   --host  the page's host (default 127.0.0.1). The dev sign-in is for loopback only: with any other host the
#           directory refuses to start and so does this command, before anything listens.
#   --client a local served client build (the output of the Soul repository's served/build.mjs --out). A copy of it is
#            served, made as the world starts: build it anew, then start again.
#           The standalone world defaults to the pinned client. A front door of its own serves its own client.
#   --facts a world's facts (`v2/tools/import-eden/export/export.ts --template <file>`) to seed instead of N2's test
#           world, with every entry in content/kinds. Read only when the folder holds no world yet.
#   --bodies the world's body catalogue (`souls/bodies/1`, a placed world's bodies.json) to seed it with. Read only when
#           the folder holds no world yet.
#   --stock the world's stock (`content/worlds/<world>/stock.json`, #4837) to seed it with, as a release seeds Eden:
#           what its containers hold and the title and first page each book carries. Read only when the folder holds no
#           world yet.
#   --copy  a throwaway copy of a template's world (`worlds/templates/<template>/facts.json`, such as pond-village) on
#           the engine built from this checkout, to try a change with a Soul (#9623; docs/development.md, "Try an
#           engine change"). It lives in a new folder of the system's temporary folder. No Souls client starts with
#           it: the first `<folder>/soul look` pairs one test Soul and starts its client, the first `<folder>/god map` the
#           creator's, both for this copy alone; --with-soul starts the test Soul's at the start. The copy is gone when this command ends, however it ends (copy.mjs). Its world is named `<template>-copy-<build>` and every
#           answer carries `X-Souls-Copy`. Its programs get none of the shell's environment. No --facts, --bodies,
#           --stock or --host beside it. While it runs it keeps its past, in its own folder.
#           With --dir <folder>, new or empty, it is a copy that stays (#10887): named `<template>`, and at its end its
#           programs and its Soul end and the folder is left as it is, also when this command is killed. `--dir <folder>`
#           alone goes on with it: the same address and port, the same Soul, and the past of every run since the first.
#           Each start says how large the folder is and how far back the past goes. The past's saved minutes have a limit,
#           2 GB unless WORLDD_HISTORY_MOST_BYTES says another number: over it the oldest hours keep their first minute.
#           The folder grows all the same; the way out is to delete `<folder>/store` and `<folder>/world/history` while
#           the world is stopped: the past is gone then, for good, and the world goes on (stays.mjs).
#           World time never stops: what the world was stopped for, or the computer slept, it goes through afterwards, and
#           says so (slept.mjs).
#           With a file in the template's place, a copy of the world a creator wrote to it (`god export`), at any
#           release: read once, never a served world or a world's folder. Its things stand where the file has them, each
#           by this checkout's entry for its kind; the kinds its creator made, and their models, come from the file. What
#           this engine cannot read ends the run, saying what. What a public
#           viewer of that world could not read stays out, and so do its Souls, its owners' names and its own name: the
#           copy is `world-copy-<build>` (export-file.mjs).
#           A new world's day is that of the computer it is made on (zone.mjs, #11306): 3 PM here is 3 PM there, and it keeps
#           that zone. Another: TZ=Europe/Lisbon before the first start. Its creator pins the sky at an hour with
#           `<folder>/god time 14:00`, and `time live` gives it back.
#   --back  with --dir <folder>: before another engine than the last runs a copy that stays, a copy of its folder is set
#           aside in `<folder>.before/`. An engine that cannot open the world leaves the folder as it was; one that opened
#           it and is no good is left behind with --back <number>, which puts the world from before in its place, says how to
#           go on with the engine it had, and starts nothing. Without a number it says which there are (before.mjs, #10888).
#   --page  with --copy: its address draws the world as soul.game does. The page (`apps/web`) is built from this checkout,
#           in seconds and 30 MB, again only when something in the checkout changed; it needs `pnpm install` (600 MB)
#           and `pnpm assets:pull` (270 MB, no account) first. So a kind whose own shape you changed is drawn changed;
#           one the page has an older drawing of is not (docs/development.md, "Try an engine change"). One more program,
#           the page's launcher, on port + 4, ends with the copy (copy-page.mjs, #9856).
#   --with-soul  with --copy, or the --dir of a copy that stays: starts the test Soul's client with the copy.
#   --at    with an export file, where Souls arrive (`<x>,<z>` in metres), in place of where the file has it.
#   --plan  with the options of the run it is about: prints what that run would download and build on this machine, with
#           sizes, and ends. It asks which kits are published and writes nothing. Exit 1: the run would stop, and why.
#
# The world is at <url>/w/dev/: its agents' paths, its pairing and its stream, as soul.game's front door routes them.
# The world page (apps/web, what soul.game draws) is here only for a copy (--page): on soul.game the launcher serves it, and locally
# `tools/playtest/arena/new-engine/old-page.mjs` runs this command with the launcher and the front door in front of it
# (#7508; docs/development.md, "A local world on the new engine"). Its creator is the test person Ada (any other
# name is a test person who owns nothing). V2_SEED_SOULS=<n> seeds n test Souls on its open ground (a viewer bench's
# bodies; default 0). V2_CREATOR=<name> makes another test person the creator in Ada's place, read only when the folder
# holds no world yet (the old page's dev sign-in gives lower-case names: old-page.mjs --create --maker). Otherwise no
# Soul stands in it until one joins: a client pairs against the directory (port + 1) and a test person approves, as
# client/served/e2e/world.test.mjs does.
#
# What it needs: `node` and `git` on PATH. What else is missing it says before it begins, then fetches (`ready.mjs`,
# #9473): `caddy`, when there is none on PATH new enough (CADDY names another), and the engine's programs, when a
# published kit was built from the same v2/ and content/ and has them for this machine. Else they are built here. Its
# programs (release) and replica's WASM package are this engine version's shared build (`engine-build.mjs`: once per
# version on this machine); in CI, what is missing it builds, as `tools/ci.sh` does (`cargo build`, into
# target/debug, and target/wasm-load/pkg). The page is this checkout's: built (`vite build`) at a start when what it is
# built from changed since its last build, else reused (`page-reuse.mjs`, #8388).
# Prebuilt instead: V2_BIN names the folder holding worldd, gatewayd, directoryd, testworld and assets-check (the
# gateway's uploads checker); V2_REPLICA_PKG the WASM package; V2_WEB a built page (its `dist`).
# Local only: loopback ports, its own folder, never a production world or its data.
set -euo pipefail
V2=$(cd "$(dirname "$0")/../.." && pwd)
PORT=7400 HOST=127.0.0.1 DIR=$V2/../.local/v2-dev FACTS= BODIES= STOCK= CLIENT= COPY= PAGE= WITH_SOUL= PLAN= EXPORT= AT= GIVEN= WORLD=dev
FOLDER= PORTED= STAYS= BORN= BACK= NTH=   # --dir as given, --port as given; whether the copy stays, and since when its world is there
CREATOR_NAME=${V2_CREATOR:-Ada}
while [ $# -gt 0 ]; do
  case "$1" in
    --port) PORT=$2 PORTED=$2; shift 2 ;;
    --copy) [ "$#" -gt 1 ] || { echo "run.sh: --copy needs a template's name or a world's export file" >&2; exit 2; }; COPY=$2; shift 2 ;;
    --page) PAGE=1; shift ;;
    --with-soul) WITH_SOUL=1; shift ;;
    --plan) PLAN=1; shift ;;
    --at) [[ "${2:-}" =~ ^-?[0-9]+(\.[0-9]+)?,-?[0-9]+(\.[0-9]+)?$ ]] || { echo "run.sh: --at needs <x>,<z> in metres" >&2; exit 2; }; AT=$2; shift 2 ;;
    --dir) DIR=$2 FOLDER=$2; shift 2 ;;
    --back) BACK=1; shift; if [[ "${1:-}" =~ ^[0-9]+$ ]]; then NTH=$1; shift; fi ;;
    --host) GIVEN+=" $1" HOST=$2; shift 2 ;;
    --client) [ "$#" -gt 1 ] && [ -d "$2" ] || { echo "run.sh: --client needs a built client folder" >&2; exit 2; }; CLIENT=$(cd "$2" && pwd); shift 2 ;;
    --facts) GIVEN+=" $1" FACTS=$(cd "$(dirname "$2")" && pwd)/$(basename "$2"); shift 2 ;;
    --bodies) GIVEN+=" $1" BODIES=$(cd "$(dirname "$2")" && pwd)/$(basename "$2"); shift 2 ;;
    --stock) GIVEN+=" $1" STOCK=$(cd "$(dirname "$2")" && pwd)/$(basename "$2"); shift 2 ;;
    *) sed -n '2,72p' "$0" >&2; exit 2 ;;
  esac
done
die() { echo "run.sh: $*" >&2; exit 1; }
[[ "$PORT" =~ ^[0-9]+$ ]] && [ "$PORT" -ge 1024 ] && [ "$PORT" -le 65532 ] || die "--port is a number from 1024 to 65532"
command -v node > /dev/null || die "node is not on PATH: 22.18 or newer is needed (https://nodejs.org)"
node -e 'const [a, b] = process.versions.node.split(".").map(Number); process.exit(a > 22 || (a === 22 && b >= 18) ? 0 : 1)' || die "node $(node --version) is too old: 22.18 or newer is needed"
# A folder whose last start was broken off while another engine was let at it is put right before anything else is asked
# of it: there may be no folder at this moment, only what it is made of beside it (before.mjs).
if [ -n "$FOLDER" ] && [ -z "$PLAN" ]; then node "$V2/tools/dev/before.mjs" settle "$DIR" || exit 1; fi
[ -z "$PLAN" ] || [ ! -e "${DIR%/}.before/note" ] || { echo "run.sh: the last start of $DIR was broken off; the next one puts that right first"; exit; }
if [ -n "$BACK" ]; then
  [ -n "$FOLDER" ] && [ -z "$COPY$PAGE$WITH_SOUL$PLAN$AT$GIVEN$PORTED" ] || die "--back goes with --dir <folder>, and with nothing else"
  exec node "$V2/tools/dev/before.mjs" back "$DIR" $NTH
fi
[ -z "$FOLDER" ] || { [ -z "$COPY" ] && [ ! -e "$DIR/stays" ]; } || STAYS=1
[ -z "$PAGE" ] || [ -n "$COPY$STAYS" ] || die "--page goes with --copy, or with the --dir of a copy that stays"
[ -z "$WITH_SOUL" ] || [ -n "$COPY$STAYS" ] || die "--with-soul goes with --copy, or with the --dir of a copy that stays"
[ -z "$PAGE" ] || [ "$PORT" -le 65500 ] || die "--port is at most 65500 with --page"
# What this run lacks, said and then fetched (ready.mjs). An outside front door serves a client of its own.
ready() {
  [ -z "$PAGE" ] || set -- "$@" --page
  [ -z "$CLIENT" ] && [ -z "${V2_PUBLIC_URL:-}" ] || set -- "$@" --no-client
  node "$V2/tools/dev/ready.mjs" "$@"
}
# How the run starts a program (RUN): with the shell's environment, or for a copy with an empty one, so no store,
# backup, sign-in or model key set in the shell reaches it, its id written in the copy's folder before it begins.
RUN=(env)
if [ -n "$COPY$STAYS" ]; then
  if [ -z "$COPY" ]; then
    :   # its folder says what it is, below
  elif [ -f "$COPY" ]; then
    EXPORT=$(cd "$(dirname "$COPY")" && pwd)/$(basename "$COPY") COPY=world
  else
    [[ "$COPY" =~ ^[a-z0-9][a-z0-9-]{0,40}$ ]] && [ -f "$V2/../worlds/templates/$COPY/facts.json" ] ||
      die "--copy takes a template's name, one of: $(cd "$V2/../worlds/templates" && ls -d */facts.json | sed 's|/facts.json||' | paste -sd' ' -); or the file a world's creator wrote with \`god export\`, never a world's folder or address"
    [ -z "$AT" ] || die "--at goes with an export file: the template says where Souls arrive"
  fi
  [ -z "$GIVEN" ] || die "a copy is of its template or file, on this machine only: leave out$GIVEN"
  [ -z "${V2_PUBLIC_URL:-}" ] || die "a copy has no public address: unset V2_PUBLIC_URL"
  # A copy that stays: is it running already, and what does its folder hold? Asked before anything is written.
  if [ -n "$STAYS" ]; then
    FOUND=$(node "$V2/tools/dev/stays.mjs" at "$DIR" "$COPY" "$PORTED") || exit 1
    found() { sed -n "s/^$1=//p" <<< "$FOUND"; }
    DIR=$(found DIR)
    if [ -n "$(found RUNS)" ]; then
      echo "run.sh: this world runs already, at $(found RUNS), and is left as it is. Its Soul: $DIR/soul look. To stop it: Ctrl-C where it was started, or kill $(found PID)"
      exit
    fi
    COPY=$(found COPY) PORT=$(found PORT) BORN=$(found BORN)
    [ -z "$BORN" ] || [ -z "$AT" ] || die "--at goes with a world's first start"
  fi
  TEMPLATE=$V2/../worlds/templates/$COPY
  [ "$COPY" != world ] || TEMPLATE=$V2/../worlds/templates/empty
  FACTS=$TEMPLATE/facts.json
  [ -n "$BORN" ] || [ -f "$FACTS" ] || die "this checkout has no template $COPY any more, and the first start of $DIR was broken off: give a new folder"
  [ -z "$PLAN" ] || { ready --plan; exit; }
  MOST=${WORLDD_HISTORY_MOST_BYTES:-2000000000}
  [[ "$MOST" =~ ^[1-9][0-9]*$ ]] || die "WORLDD_HISTORY_MOST_BYTES is a number of bytes above 0"
  # What ends the copy, however this command ends: its programs, and the folder too unless it stays. One that another
  # engine was let at and did not open is put back as it was; REFUSED is what that engine said (before.mjs).
  over() {
    [ -n "$STAYS" ] || { node "$V2/tools/dev/copy.mjs" clean "$DIR"; return; }
    node "$V2/tools/dev/copy.mjs" end "$DIR" $$
    [ ! -e "$DIR.before/note" ] || node "$V2/tools/dev/before.mjs" settle "$DIR" "${REFUSED:-}"
  }
  if [ -n "$STAYS" ]; then
    node "$V2/tools/dev/stays.mjs" hold "$DIR" $$ "$COPY" "$PORT" $((PAGE ? 7 : 4)) || exit 1
    trap over EXIT
    trap 'exit 0' INT TERM HUP
  else
    # A world's sockets have at most 104 bytes for their path (macOS), the Soul's among them.
    T=${TMPDIR:-/tmp} T=${T%/}
    [ ${#T} -le 50 ] || T=/tmp
    DIR=$(cd "$(mktemp -d "$T/souls-copy.XXXXXX")" && pwd)
    echo "$COPY" > "$DIR/copy"
    trap over EXIT
    trap 'exit 0' INT TERM HUP
  fi
  node "$V2/tools/dev/copy.mjs" guard "$DIR" $$
  mkdir -p "$DIR/home" "$DIR/tmp"
  if [ -n "$BORN" ]; then
    :   # its world is there: nothing of a template or a file is read any more
  elif [ -n "$EXPORT" ]; then
    node "$V2/tools/dev/copy.mjs" read "$DIR" "$EXPORT" || die "that file is not copied (above)"
    FACTS=$DIR/facts.json AT=${AT:-$(cat "$DIR/at")}
  else
    AT=$(node -p 'JSON.parse(require("fs").readFileSync(process.argv[1], "utf8")).map((mm) => (mm + Math.sign(mm) / 2) / 1000).join()' "$TEMPLATE/entry.json")
  fi
  RUN=(sh -c 'echo $$ >> "$0/pids" && exec env -i PATH="$PATH" HOME="$0/home" TMPDIR="$0/tmp" "$@"' "$DIR")
elif [ -n "$AT" ]; then
  die "--at goes with --copy and an export file"
fi
AT=${AT:-0,0}
[ -z "$PLAN" ] || { ready --plan; exit; }
READY=$(ready) || exit 1
CADDY=$(sed -n 's/^CADDY=//p' <<< "$READY")
# The drawn page first: what it lacks is said before the engine is built.
[ -z "$PAGE" ] || node "$V2/tools/dev/copy-page.mjs" build "$DIR" || exit 1
mkdir -p "$DIR/logs"
DIR=$(cd "$DIR" && pwd)
BASE=http://$HOST:$PORT
# The address people reach the world at (the pairing link the directory gives): this run's page, or V2_PUBLIC_URL, a
# front door in front of it (tools/playtest/arena/new-engine/old-page.mjs), as soul.game is the directory's on the host.
PUBLIC=${V2_PUBLIC_URL:-$BASE}
DIRECTORY=127.0.0.1:$((PORT + 1)) GATEWAY=127.0.0.1:$((PORT + 2)) ORIGIN=127.0.0.1:$((PORT + 3))

if [ -n "$CLIENT" ]; then
  for f in soul-client.json soul.mjs eden.mjs replica.js replica_bg.wasm; do
    [ -f "$CLIENT/$f" ] || die "--client folder has no $f"
  done
  # Served from a copy that names the release this page is of (#12143), as the pinned client's folder does.
  node "$V2/client/pin.mjs" given --from "$CLIENT" --out "$DIR/client" > "$DIR/logs/client.log" 2>&1 ||
    die "the client folder could not be prepared: $(tail -n 3 "$DIR/logs/client.log")"
  CLIENT="$DIR/client"
elif [ "$PUBLIC" = "$BASE" ]; then
  CLIENT="$DIR/client"
  node "$V2/client/pin.mjs" served --out "$CLIENT" > "$DIR/logs/client.log" 2>&1 ||
    die "the pinned client could not be prepared: $(tail -n 3 "$DIR/logs/client.log")"
else
  # The external front door and launcher already choose their own served client.
  CLIENT="$DIR/no-client"
fi

# What is missing is built, as tools/ci.sh builds it.
TARGET=${CARGO_TARGET_DIR:-$V2/target}
BIN=${V2_BIN:-$TARGET/debug}
PKG=${V2_REPLICA_PKG:-$TARGET/wasm-load/pkg}
# Outside CI, what V2_BIN and V2_REPLICA_PKG do not name is this engine version's shared build (#5500).
if [ -z "${CI:-}" ] && [ -z "${V2_BIN:-}" -o -z "${V2_REPLICA_PKG:-}" ]; then
  SHARED=$(node "$V2/tools/dev/engine-build.mjs" --env) || die "engine-build.mjs failed"
  BIN=${V2_BIN:-$(sed -n 's/^V2_BIN=//p' <<< "$SHARED")} PKG=${V2_REPLICA_PKG:-$(sed -n 's/^V2_REPLICA_PKG=//p' <<< "$SHARED")}
fi
for b in worldd gatewayd directoryd testworld assets-check ${COPY:+register-world}; do
  [ -x "$BIN/$b" ] && continue
  [ -z "${V2_BIN:-}" ] || die "V2_BIN has no $b"
  # Two builds: `--bin` narrows a build to that binary alone, so one command with it would build only assets-check.
  (cd "$V2" && cargo build --locked -p worldd -p gatewayd -p directoryd -p testworld && cargo build --locked -p assets --bin assets-check)
  break
done
if [ ! -f "$PKG/replica.js" ]; then
  [ -z "${V2_REPLICA_PKG:-}" ] || die "V2_REPLICA_PKG has no replica.js"
  (cd "$V2" &&
    cargo install wasm-bindgen-cli --locked --root "$TARGET/tools" --quiet \
      --version "$(sed -n '/^name = "wasm-bindgen"$/{n;s/^version = "\(.*\)"$/\1/p;}' Cargo.lock)" &&
    cargo build -p replica --release --target wasm32-unknown-unknown --locked --features vectors &&
    "$TARGET/tools/bin/wasm-bindgen" --target web --out-dir "$PKG" "$TARGET/wasm32-unknown-unknown/release/replica.wasm")
fi
WEB=${V2_WEB:-$V2/web/dist}
if [ -z "${V2_WEB:-}" ]; then
  [ -d "$V2/web/node_modules" ] || npm ci --prefix "$V2/web" --no-audit --no-fund
  # #8388: built again only when what it is built from changed since the last build (page-reuse.mjs)
  if V2_REPLICA_PKG=$PKG node "$V2/tools/dev/page-reuse.mjs" fresh "$WEB" "$PKG"; then
    echo "run.sh: the page is unchanged since its last build: reused" >&2
  else
    (cd "$V2/web" && V2_REPLICA_PKG=$PKG V2_PAGE_INPUTS="$V2/web/node_modules/.page-build/inputs.json" npx vite build --logLevel warn) &&
      V2_REPLICA_PKG=$PKG node "$V2/tools/dev/page-reuse.mjs" record "$WEB" "$PKG" || die "the page did not build"
  fi
fi
[ -f "$WEB/index.html" ] || die "no built page in $WEB"

cd "$DIR"

PIDS=() NAMES=()
stop() {
  trap - EXIT INT TERM
  [ ${#PIDS[@]} -eq 0 ] || kill "${PIDS[@]}" 2> /dev/null || true
  wait 2> /dev/null || true
  [ -z "$COPY" ] || { cd / && over; }
}
trap stop EXIT
trap 'exit 0' INT TERM
# What a copy does with the time its computer slept or it was stopped (slept.mjs, #10888): said, and after a sleep made
# good by a restart of the world alone.
CLOCK= BEHIND=   # BEHIND: it stands behind for as long as it runs, and that is said once
clock() {
  local line say= again=
  while IFS= read -r line; do
    case $line in SAY=*) say=${line#SAY=} ;; RESTART=1) again=1 ;; STATE=*) CLOCK=${line#STATE=} ;; esac
  done < <(node "$V2/tools/dev/slept.mjs" "$1" "$DIR" "$CLOCK")
  if [ -n "$again" ] && others; then
    BEHIND=1
    echo "time  The computer slept, and this world stands behind since${STAYS:+. It goes through that time at its next start}"
    restart_world
    return 0
  fi
  [ -z "$say" ] || echo "time  $say"
  [ -n "$again" ] || return 0
  restart_world
  CLOCK="$(date +%s)000 ${CLOCK#* }"   # from here on only what the new program writes counts
}
slept() {
  local health=
  read -r -d '' health 2> /dev/null < world/health.json || true
  [ -z "$BEHIND" ] || return 0
  [ -n "$CLOCK" ] || [[ $health =~ \"ahead_ms\":-[0-9]{5} ]] || return 0
  clock look
}
# start <name> <command...>: in the background, its output in logs/<name>.log.
start() {
  local name=$1
  shift
  "${RUN[@]}" "$@" > "logs/$name.log" 2>&1 &
  PIDS+=($!) NAMES+=("$name")
}
# An engine's program that ended by itself before the world had opened has refused it, unless the machine was at fault.
REFUSED=
refused() {
  local code=0
  wait "$2" 2> /dev/null || code=$?
  [ "$code" -le 128 ] || return 0   # something ended it
  case $1 in directoryd | worldd | gatewayd) REFUSED=$(tail -n 1 "logs/$1.log") ;; esac
  ! grep -qiE 'no space left|disk\.full|address (already )?in use|cannot allocate' <<< "$REFUSED" || REFUSED=
}
# until_up <name> <test command...>: waits for a program's own ready signal for as long as it runs (#8388: a world
# still loading on a busy machine is not a failed one); one that ended is reported with its last lines, and every
# 30 s it says it is still waiting, with the program's last line.
until_up() {
  local name=$1 pid=${PIDS[${#PIDS[@]} - 1]} t0=$SECONDS next=30
  shift
  until "$@" > /dev/null 2>&1; do
    kill -0 "$pid" 2> /dev/null || { refused "$name" "$pid"; die "$name ended before it was ready: $(tail -n 3 "logs/$name.log")"; }
    # by the clock (SECONDS), not by turns of this loop: on a busy machine a turn takes far longer than its sleep
    if [ $((SECONDS - t0)) -ge "$next" ]; then
      echo "run.sh: still waiting for $name ($((SECONDS - t0)) s): $(tail -n 1 "logs/$name.log")" >&2
      next=$((next + 30))
    fi
    sleep 0.1
  done
}
# said <log> <text>: whether a line of the log ends with the text. A program's ready line is one write of its own, but
# its other output (its stderr, written in pieces) can land just before it in the shared log, so the line need not
# start with it: matching from the start of a line once missed a gateway that was listening.
said() { [ "$(heard "$@")" -gt 0 ]; }
# heard <log> <text>: how many lines of the log end with the text (0 when there is no log).
heard() {
  awk -v t="$2" 'length($0) >= length(t) && substr($0, length($0) - length(t) + 1) == t { n++ } END { print n + 0 }' "$1" 2> /dev/null || echo 0
}
# until_ready <name> <test command...>: waits up to 60 s; a program that ended is reported with its last lines.
until_ready() {
  local name=$1 pid=${PIDS[${#PIDS[@]} - 1]}
  shift
  for _ in $(seq 600); do
    "$@" > /dev/null 2>&1 && return 0
    kill -0 "$pid" 2> /dev/null || { refused "$name" "$pid"; die "$name did not start: $(tail -n 3 "logs/$name.log")"; }
    sleep 0.1
  done
  die "$name was not ready in 60 s: $(tail -n 3 "logs/$name.log")"
}

# The build the gateway names: none for a plain run; for a copy the hash of its worldd, as a hosted world's is. A
# throwaway copy has it in its name too; one that stays is on another build some day, and its Soul knows it by its name.
BUILD=1220$(printf '%064d' 0)
build_of() { echo "1220$( (command -v sha256sum > /dev/null && sha256sum "$1" || shasum -a 256 "$1") | cut -c1-64)"; }
if [ -n "$COPY" ]; then
  KEPT=$(node "$V2/tools/dev/before.mjs" kept "$BIN" "$PKG")
  BIN=$(sed -n 's/^V2_BIN=//p' <<< "$KEPT") PKG=$(sed -n 's/^V2_REPLICA_PKG=//p' <<< "$KEPT")
  BUILD=$(build_of "$BIN/worldd")
  [ -n "$STAYS" ] && WORLD=$COPY || WORLD=$COPY-copy-${BUILD:4:8}
fi

# The world: N2's test world and the body's family from the repository's own entries, its creator the test person
# Ada. Seeded once per folder. The gateway's session exchange compares a session's principal with the world's creator
# (gatewayd `creator.rs`), and the directory makes Ada's principal, at random, on her first sign-in: so the directory
# signs her in once here, and the world is seeded with that principal (`creator`, kept beside it).
if [ ! -f world/world.json ]; then
  mkdir -p seed/entries
  od -An -tx1 -N32 /dev/urandom | tr -d ' \n' > view.key
  start directoryd "$BIN/directoryd" --listen "$DIRECTORY" --public-url "$PUBLIC" --store "$DIR/accounts.sqlite" \
    --pairing "$DIR/pairing.sqlite" --gateway-tokens "$DIR/seed/tokens" --view-key "$DIR/view.key" --test-sign-in
  until_ready directoryd said logs/directoryd.log "listening on $DIRECTORY"
  node -e 'fetch(process.argv[1], { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ name: process.argv[2] }) })
    .then((r) => r.json()).then((b) => console.log(b.principal.replace(":", "-")))' "http://$DIRECTORY/v1/account/test-sign-in" "$CREATOR_NAME" > creator
  printf '%s\n' "$CREATOR_NAME" > creator-name
  kill "${PIDS[0]}" && wait "${PIDS[0]}" 2> /dev/null || true
  PIDS=() NAMES=()
  grep -Eq '^[0-9a-f]{32}-[0-9]+$' creator || die "the directory gave $CREATOR_NAME no principal: $(tail -n 3 logs/directoryd.log)"
  if [ -n "$FACTS" ]; then
    cp -R "$V2/../content/kinds/." seed/entries/ && cp "$FACTS" seed/world.facts.json
  else
    "${RUN[@]}" "$BIN/testworld" --seed 1 --things 0 --out seed > logs/seed.log && mv seed/testworld-s1-t0.facts.json seed/world.facts.json
    cp "$V2/../content/kinds/body/humanoid.json" seed/entries/
  fi
  "${RUN[@]}" "$BIN/worldd" seed --facts "$DIR/seed/world.facts.json" --dir "$DIR/world" --souls "${V2_SEED_SOULS:-0}" --at "$AT" --entries "$DIR/seed/entries" \
    --creator "$(cat creator)" ${BODIES:+--bodies "$BODIES"} ${STOCK:+--stock "$STOCK"} >> logs/seed.log 2>&1 || die "${EXPORT:+this engine cannot read that file: }worldd seed failed: $(tail -n 3 logs/seed.log)"
  # its day is the one of the computer it is made on, and stays that for good (#11306)
  node "$V2/tools/dev/zone.mjs" world/world.json || echo "run.sh: the world's day is New York's (above)" >&2
  [ -z "$EXPORT" ] || node "$V2/tools/dev/copy.mjs" models "$DIR" "$BIN/assets-check" || die "that file is not copied (above)"
fi
[ -f creator ] || die "$DIR holds a world seeded before its creator was Ada's principal: use a new --dir"
CREATOR=$(cat creator)
# the folder's creator stays the one it was seeded with (a folder seeded before creator-name was Ada's)
CREATOR_NAME=$(cat creator-name 2> /dev/null || echo Ada)
# A copy's past: its own folder is the store its world ships its records to, without which a world writes no history. The
# world's creator stands in it before the world first asks (register-world), else every edit is `edit.not-the-creator`.
# It is made once, at the world's birth, and never again: an empty one beside an older world knows no creator, and a
# world whose log no longer begins at its start would not start with it (`restart-gap`).
# --addons: a rule of the world's own runs, if `worldd addon` set one: this is its owner's machine (#10895).
SERVE=("$BIN/worldd" serve --dir "$DIR/world" --socket "$DIR/w.sock" --addons)
if [ -n "$COPY" ]; then
  if [ -z "$BORN" ]; then
    mkdir -p store
    "${RUN[@]}" env DIRECTORYD_WORLD_STORE="$DIR/store" "$BIN/register-world" "$WORLD" --instance "$(node -p 'JSON.parse(require("fs").readFileSync("world/world.json", "utf8")).name')" \
      --creator "$CREATOR" >> logs/seed.log 2>&1 || die "the copy's past has no creator: $(tail -n 3 logs/seed.log)"
    [ -z "$STAYS" ] || node "$V2/tools/dev/stays.mjs" born "$DIR"
  fi
  if [ -e "store/world-name/$WORLD" ]; then   # what register-world wrote: an emptied store may still hold a file of the system's
    SERVE=(env WORLDD_HISTORY_MOST_BYTES="$MOST" "${SERVE[@]}" --store "folder:$DIR/store")
  else
    echo "run.sh: $DIR/store is gone or emptied: the world goes on where it was, and saves no more of its past" >&2
    [ ! -d world/history ] || echo "run.sh: the minutes saved until then can still be looked at; they are $DIR/world/history, which can be deleted too while the world is stopped" >&2
  fi
fi
# The owner's messages (R13): the directory keeps them, the gateway gives them to the Souls' sockets, sharing a key.
[ -f mailbox.key ] || od -An -tx1 -N32 /dev/urandom | tr -d ' \n' > mailbox.key

# Another engine than the last: a copy of the world is set aside before any of its programs is let at the folder.
[ -z "$BORN" ] || node "$V2/tools/dev/before.mjs" aside "$DIR" "$BIN" "$PKG" || exit 1
# The directory first: with the dev sign-in it refuses a page address that is not loopback, and nothing else starts.
start directoryd "$BIN/directoryd" --listen "$DIRECTORY" --public-url "$PUBLIC" --store "$DIR/accounts.sqlite" \
  --pairing "$DIR/pairing.sqlite" --gateway-tokens "$DIR/world/tokens" --view-key "$DIR/view.key" \
  --test-sign-in --test-own "$CREATOR_NAME=creator-$CREATOR" --mailbox-key "$DIR/mailbox.key"
until_ready directoryd said logs/directoryd.log "listening on $DIRECTORY"

# The world's folder and socket by their full paths: a `pkill -f` aimed at another run's world then cannot match this
# one (the same relative words in every run's command line let one run's cleanup stop every local world).
rm -f w.sock
[ -z "$BORN" ] || clock since   # how long it was stopped: read before the world writes again
start worldd "${SERVE[@]}"
WORLDD=$((${#PIDS[@]} - 1))
# its ready signal: the "listening <socket>" line it prints once it serves (views/world.json can come after it, below)
until_up worldd said logs/worldd.log "listening $DIR/w.sock"
start gatewayd "$BIN/gatewayd" --listen "$GATEWAY" --world "$DIR/w.sock" --tokens world/tokens --build "$BUILD" \
  --entries world/entries --view-key view.key --creator "$CREATOR" --directory "$DIRECTORY" --mailbox "$DIRECTORY" --mailbox-key mailbox.key \
  --uploads world/uploads --inbox-dir world/inbox
until_ready gatewayd said logs/gatewayd.log "listening $GATEWAY"

# The origin serves the world's stream and history as a placed world's (place-world.sh's links), and routes the
# world's name to its gateway (world-routes.mjs). No provider is configured, so the page signs in with `as=`.
mkdir -p "public/w/$WORLD" slugs
ln -sfn "$DIR/world/views" "public/w/$WORLD/views"
ln -sfn "$DIR/world/history" "public/w/$WORLD/history"
: > "slugs/$WORLD"
# The stream's pointer (views/world.json): worldd listens before its public stream's first flush writes it (#8398), and
# a stream still recovering (its store slow or out of reach) writes it later (#8388). Waited for as long as worldd
# runs, saying every 30 s what worldd last said; a stream that stopped, or a worldd that ended, ends the run by name.
t0=$SECONDS next=30
until [ -f world/views/world.json ]; do
  kill -0 "${PIDS[$WORLDD]}" 2> /dev/null || die "worldd ended before its public stream's pointer (views/world.json): $(tail -n 3 logs/worldd.log)"
  stopped=$(grep -m 1 'the public stream stopped' logs/worldd.log || true)
  [ -z "$stopped" ] || die "worldd serves no public stream, so no views/world.json: $stopped"
  if [ $((SECONDS - t0)) -ge "$next" ]; then
    echo "run.sh: still waiting for worldd's public stream (views/world.json, $((SECONDS - t0)) s): $(tail -n 1 logs/worldd.log)" >&2
    next=$((next + 30))
  fi
  sleep 0.1
done
STREAM=$(node -p 'JSON.parse(require("fs").readFileSync("world/views/world.json", "utf8")).stream')
cat > routes.json << JSON
{"schema": "souls/world-routes/1", "worlds": {"$WORLD": {"gateway": "http://$GATEWAY", "stream": "/s/w/$WORLD/${STREAM%/}/",
  "history": "/s/w/$WORLD/history/", "canonical": true}}}
JSON
start origin env -u AUTH_PROVIDER SOULS_WEB="$WEB" SOULS_DATA="$DIR" SOULS_CLIENT="$CLIENT" SOULS_WORLD_ROUTES="$DIR/routes.json" \
  node "$V2/tools/origin/origin.mjs" "$DIR/public" "${ORIGIN#*:}" 127.0.0.1
until_ready origin grep -q '^origin' logs/origin.log

# The front door's other port is the page's launcher on soul.game. Here the origin takes it, or with --page a launcher:
# loopback, the local test sign-in, its folder the copy's own, no world of its own and none to be made.
FRONT=$ORIGIN
if [ -n "$PAGE" ]; then
  FRONT=127.0.0.1:$((PORT + 4))
  node "$V2/tools/dev/copy-page.mjs" bind "$DIR" "$CLIENT" || die "the drawn page has no way to the copy (above)"
  start page env BRAIN_MODE=fake SIM_PLACE_SHOTS_DRAW=0 SOULS_CUTOVER_BINDING="$DIR/page/binding.json" SOULS_V2_DIRECTORY="http://$DIRECTORY" \
    node "$V2/../tools/world-launcher/launcher.mjs" --port "${FRONT#*:}" --public-origin "$BASE" --data "$DIR/page/launcher" --dev-auth \
    --no-create-on-new-engine --new-engine-templates "$DIR/page/templates" --range "$((PORT + 5))-$((PORT + 6))" --web "$DIR/page/web" --mars-web "$V2/../mars/viewer/public"
  until_ready page grep -q '^\[launcher\] http' logs/page.log
fi

# A copy says so in every answer: one header more in the front door's site block.
SAYS=
[ -z "$COPY" ] || SAYS="s|^	header {\$|	header X-Souls-Copy \"$COPY; build=$BUILD\"\\"$'\n'"&|"
# What a stream has at an address never changes, unless a world from before is put back: then the same address has other
# bytes. So a browser keeps nothing of the stream of a copy that stays without asking again.
[ -z "$STAYS" ] || SAYS="s|^	header {\$|	header X-Souls-Copy \"$COPY; build=$BUILD\"\\"$'\n'"	header /s/* >Cache-Control \"max-age=[0-9]+(, immutable)?\" \"no-cache\"\\"$'\n'"&|"
# The page: the front door's own routes, with this run's addresses and folders in place of the install's.
{
  printf '{\n\tadmin off\n\tauto_https off\n\tpersist_config off\n\tdefault_bind 127.0.0.1\n\tstorage file_system "%s"\n}\n' "$DIR/caddy"
  sed -e "s|https://soul.game|$BASE|" -e "s|/usr/local/lib/souls/web|$WEB|g" \
    -e "s|/var/lib/souls-routes/slugs|$DIR/slugs|g" -e "s|/var/lib/souls-routes|$DIR/routes|g" \
    -e "s|/var/lib/souls/models|$DIR/models|g" -e "s|localhost:7310|$DIRECTORY|g" -e "s|localhost:7320|$ORIGIN|g" -e "s|localhost:7330|$ORIGIN|g" \
    -e "$SAYS" -e "s|localhost:@@PRODUCTION_PORT@@|$FRONT|g" -e "s|/srv/sim-worlds/production/apps/web|$V2/../apps/web|g" "$V2/tools/ops/proxy/soul-game.caddy"
} > Caddyfile
start caddy env XDG_CONFIG_HOME="$DIR/caddy" XDG_DATA_HOME="$DIR/caddy" "$CADDY" run --adapter caddyfile --config "$DIR/Caddyfile"
until_ready caddy node -e 'fetch(process.argv[1]).then(async (r) => process.exit(r.ok && (await r.json()).world === process.argv[2] ? 0 : 1), () => process.exit(1))' \
  "$BASE/w/$WORLD/v1/bootstrap" "$WORLD"
# It has opened, and nobody has been in it yet: from here on the folder is this engine's.
[ -z "$STAYS" ] || node "$V2/tools/dev/before.mjs" well "$DIR" "$BIN" "$PKG" || die "the folder could not note which engine runs it"

# Whether other programs lie now where a copy's were started from: another engine, which gets at a folder that stays only
# at a start, after a copy of it is set aside (before.mjs). Stopping a throwaway copy deletes it, so nobody is told to.
others() { [ -n "$COPY" ] && [ "$(build_of "$BIN/worldd" 2> /dev/null)" != "$BUILD" ]; }
# SIGUSR1: worldd stopped, then started again on its folder and socket, its log kept (the header's restart).
restart_world() {
  if others; then
    local then="Stop it and start it to run it with these"
    [ -n "$STAYS" ] || then="Its end deletes it; $DIR/god export <full path of a file> keeps what is built in it"
    echo "restart-refused worldd: the programs in $BIN are not those this world was started with. It runs on as it is. $then"
    return 0
  fi
  kill "${PIDS[$WORLDD]}" 2> /dev/null || true
  wait "${PIDS[$WORLDD]}" 2> /dev/null || true
  echo "run.sh: worldd stopped for a restart at $(date -u +%FT%TZ)" >> logs/worldd.log
  rm -f w.sock
  # #8388: ready at its next "listening" line, for as long as it runs
  local before
  before=$(heard logs/worldd.log "listening $DIR/w.sock")
  "${RUN[@]}" "${SERVE[@]}" >> logs/worldd.log 2>&1 &
  PIDS[$WORLDD]=$!
  while kill -0 "${PIDS[$WORLDD]}" 2> /dev/null; do
    [ "$(heard logs/worldd.log "listening $DIR/w.sock")" -gt "$before" ] && echo "restarted worldd" && return 0
    sleep 0.1
  done
  echo "restart-failed worldd: $(tail -n 3 logs/worldd.log | tr '\n' ' ')"
  die "worldd did not restart: $(tail -n 3 logs/worldd.log)"
}
trap restart_world USR1
echo "ready $BASE"
echo "world $BASE/w/$WORLD/   signed in as $CREATOR_NAME: $BASE/w/$WORLD/?as=$CREATOR_NAME   logs: $DIR/logs"
if [ -n "$COPY" ]; then
  FROM=$(git -C "$V2" rev-parse --short=10 HEAD 2> /dev/null || echo "no commit") CHANGED=$(git -C "$V2/.." status --porcelain -- v2 content 2> /dev/null | wc -l | tr -d ' ')
  echo "copy  a $([ -n "$STAYS" ] && echo "copy of $COPY that stays," || echo "throwaway copy of $COPY") on the engine of ${V2_BIN:+V2_BIN, not }this checkout: commit $FROM and $CHANGED changed file(s) in v2/ and content/; build $BUILD"
  [ -e soul.paired ] && WHICH="the Soul it had" || WHICH="one test Soul"
  if ! COPY_PKG=$PKG node "$V2/tools/dev/copy.mjs" commands "$DIR" "$BASE" "$BASE/w/$WORLD/"; then
    echo "soul  none: its commands could not be written (above); the world is served all the same"
  else
    if [ -z "$WITH_SOUL" ]; then
      echo "soul  $DIR/soul look   (not started: this command starts the client of $WHICH, for this copy only; --with-soul starts it with the copy. Then: act <id> --wait, say, help)"
    elif node "$V2/tools/dev/copy.mjs" soul "$DIR" "$BASE" "$BASE/w/$WORLD/"; then
      echo "soul  $DIR/soul look   (started: the client of $WHICH, for this copy only. Then: act <id> --wait, say, help)"
    else
      echo "soul  none: the test Soul could not be started (above); the world is served all the same"
    fi
    echo "god   $DIR/god map   (not started: this command starts the client of this copy's creator, on this machine, and no other world's. Then: describe, place, move, remove)"
  fi
  [ -z "$PAGE" ] || echo "page  $BASE/w/$WORLD/   (open it in a browser: the world drawn by this checkout's page, live)"
  [ -z "$EXPORT" ] || echo "from  your file, its kinds as this checkout has them: $(cat left)"
  if [ -n "$STAYS" ]; then
    echo "folder  $DIR: $(node "$V2/tools/dev/stays.mjs" weighs "$DIR")"
    [ -z "$BORN" ] || node "$V2/tools/dev/stays.mjs" kinds "$DIR" "$BIN/worldd" "$(cd "$V2/../content/kinds" && pwd)"
    echo "end   Ctrl-C stops it: its programs and its Soul end, the folder stays. To go on: v2/tools/dev/run.sh --dir $DIR${PAGE:+ --page}"
  else
    echo "end   Ctrl-C ends the copy: its programs, its Soul and its folder go"
  fi
fi
# A program that ends is named with its exit status, here and at the end of its own log (128+n: signal n; 143 is a
# SIGTERM from outside this run, which a world server answers with no line of its own).
SECOND=0
while sleep 1; do
  SECOND=$((SECOND + 1))
  [ -z "$COPY" ] || [ $((SECOND % 10)) != 0 ] || slept
  for k in "${!PIDS[@]}"; do
    kill -0 "${PIDS[$k]}" 2> /dev/null && continue
    status=0
    wait "${PIDS[$k]}" || status=$?
    echo "run.sh: ${NAMES[$k]} ended with exit status $status at $(date -u +%FT%TZ)" >> "logs/${NAMES[$k]}.log"
    [ -z "$COPY" ] || tail -n 40 "logs/${NAMES[$k]}.log" >&2   # its folder goes with it
    die "${NAMES[$k]} ended with exit status $status (128+n: signal n); see $DIR/logs"
  done
done
