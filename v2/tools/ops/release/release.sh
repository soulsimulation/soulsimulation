#!/usr/bin/env bash
# One release of Engine v2 is one commit (Engine v2 O18, #2811): built once, staged by hash, moved by canary, rolled
# back by a workflow. `.github/workflows/release-v2.yml` and `rollback-v2.yml` run it; docs: docs/release.md.
#
# On the runner:
#   bash release.sh checks <sha>                       refuses `release.missing-check: <name>` for each check of
#                                                      release-checks.txt the head has not passed (gh api); the
#                                                      merge queue's green `ci` run at <sha> counts for its CI checks
#   bash release.sh bundle <out> <sha> <version> <cargo release dir> <page dist dir> <client dir> [<wasm pkg dir>]
#                                                      the artifacts, the tools and manifest.json (name, hash);
#                                                      client.tar is the served client: the `soul` release the pin
#                                                      names (<client dir>/release.json, `pin.mjs served`, K36b #6094;
#                                                      R17 #2818), each served file a `served` line of the manifest;
#                                                      <wasm pkg dir> is no longer read (the release carries its library);
#                                                      directoryd, origin.tar (install.sh origin) and units.tar (their
#                                                      unit files) are the directory and the viewers' origin;
#                                                      watch.tar (install.sh watch) the watcher's look (M10);
#                                                      mcp.tar (install.sh mcp) the chat-app connector (#6198),
#                                                      from the pinned client (#7361);
#                                                      proxy.tar the front door's files (v2/tools/ops/proxy:
#                                                      frontdoor-install.sh and what it reads, #6558, with the
#                                                      older name's souls-game.caddy, #4972);
#                                                      reseed/ holds Eden's reseed, its undo, content/kinds and
#                                                      Eden's stock with its libraries (reseed/stock, #4837); ops/
#                                                      the placement scripts (install.sh ops), for `placement`;
#                                                      templates/ the repository's own templates (worlds/templates/
#                                                      <name>/facts.json and entry.json: `empty`, E105), and the
#                                                      facts of each of EXPORTED, made here from its genesis (#9562);
#                                                      launcher/ the launcher and the unit files no release lays, with
#                                                      their own list files.json (#9982); without one it only warns
#   bash release.sh publish <version> <sha> <date>     in a checkout of main: the tag, the GitHub Release and the
#                                                      changelog pull request, each only if it is not there yet
#   RELEASE_TARGET=<ssh target> bash release.sh remote stage <bundle>
#   RELEASE_TARGET=<ssh target> bash release.sh remote <command> [args]   runs this file's <command> on the machine
# On the machine (as root):
#   stage <bundle>                 each artifact to $WORLDS_ROOT/builds/<hash>/<name> if its bytes hash to the
#                                  manifest's; the release's record to $DATA/releases/<sha>/; then verify; last the
#                                  launcher's files to <that folder>/launcher (#9982), which can only warn
#   verify <sha>                   the staged files' hashes against the manifest's, as a table
#   move <sha> [<canary world>|@eden]   the canary's pin by `deploy` (O7), then every other world's, then the gateway by
#                                  `gateway-upgrade` (O16), then the page, then the served client
#                                  ($LIB/client, which a world's address serves), then the directory (souls-directory)
#                                  and the viewers' origin (souls-origin), then the watcher's look (souls-watch-look,
#                                  $LIB/watch) where $ETC/watch.env says the operator installed it, each restarted once
#                                  on the release's program and unit and checked healthy, else put back on its previous
#                                  ones; last, after the mailbox check, the chat-app connector (souls-mcp, $LIB/mcp) the
#                                  same way, enabled once healthy, whose failure is `warn: release.mcp-unhealthy` (put
#                                  back, or stopped if it was never healthy here), never the release's stop; each step done
#                                  once per release. Before the deploys, `bodies worlds`; after the page, `bodies binding`
#                                  and `stream binding`; after the served client, `appearance binding`. Last of all, after the connector,
#                                  `front-door move`.
#                                  Just before each world's deploy, `entries stage` for that world: its deploy rehearses
#                                  the new build on them and swaps them in between the pin and the restart, so only the
#                                  new build reads them (supervisor deploy.rs); a failed deploy leaves none staged.
#                                  A world other than the canary whose rehearsal fails, or whose log's records cannot be
#                                  counted, keeps its build and the other worlds move; the move then refuses before the
#                                  gateway, and a rerun deploys only it. A rehearsal that failed on entries whose kinds
#                                  get another hash (#12025) is first made once more, on the world's own of these.
#                                  A world whose socket does not answer before the move (#7527) is left as it is, named
#                                  `left as it is: not serving before the move`, and news announces the release without it
#                                  So is one whose directory row is archiving or archived with no fence (#7677: an
#                                  archive that failed after the row changed): `deploy archived` gives the launch guard's
#                                  verdict, and the move names it `left as it is: its directory row is archived …`
#                                  And so is one in a restart loop (#7717): its supervisor's restart record holds
#                                  RELEASE_LOOP_EXITS (3) failed exits in the last RELEASE_LOOP_MIN (10) minutes, so a
#                                  probe's answer depends on the moment; it is named `left as it is: restarting in a loop`
#                                  A world asleep (#6586; its unit inactive, last exit 75) is not asked: every world but
#                                  the canary is deployed `--leave-asleep`, so a sleeper is pinned and given its entries
#                                  and not started (`MovedAsleep`, counted apart); its next wake runs the build. With no
#                                  canary named, the canary is the first awake world. The checks after the worlds (the
#                                  mailbox's, the origin's) ask awake worlds
#   reads [<sha>]                  whether every world that runs or sleeps, and the directory, could start again: asked in
#                                  a unit made for it with that unit's own user, settings files and credentials, whether
#                                  what a start reads is readable. Read only; the move asks the same before it restarts anything, and
#                                  refuses `release.unreadable`. Which and what: $ETC/reads-check.txt (the log is public).
#                                  With RELEASE_READS_ANYWAY=<a reason, one line> it says so with the reason and goes on
#   entries plan|stage <sha> [<world>...]   each world's library entries (<world>/entries, which worldd reads at
#                                  start and a seed wrote once) brought up to this release's (reseed/kinds: content/kinds
#                                  at its commit) by this release's `worldd entries`, every world when none is named:
#                                  plan lists per world which entries change or are added, which is kept (its change
#                                  would not fit the world; the rest still go, #7412) and which world is refused
#                                  and why, changing nothing; stage writes them as <world>/entries.next, never entries/.
#                                  A refused world and a world with none keep theirs; a fork takes a change that keeps
#                                  the kind's hash, but not of an entry somebody else changed (#10234)
#   bodies worlds <page.tar> [<world>...]   the page's body catalogue (assets/bodies/bodies.json) into each world's
#                                  folder (every world when none is named) that has none, or whose own it admits
#                                  every body of; a fork keeps its own (its boot pins it). worldd reads it at start
#   bodies binding                 each world of the launcher's cutover binding (SOULS_CUTOVER_BINDING, else
#                                  $ETC/cutover-binding.json, as the launcher finds it) that names no catalogue gets
#                                  bodiesDir $LIB/web/assets/bodies: its page draws the bodies Souls wear, served at
#                                  /w/<slug>/v2/bodies/ (the launcher reads the file again within a second)
#   stream binding                 the cutover binding's site-wide `streamOriginDefault` (#6530) set to the stream CDN
#                                  ($STREAM_CDN) when the file has none, so every world's page, bound or created, reads
#                                  its live stream there from its first load; `false` (stream-cdn-switch.mjs --default
#                                  off) is the owner's off switch and is kept, as is a world's own `v2StreamOrigin`
#   appearance binding <sha>      each world of the cutover binding bound to its canonical appearance (#6798): the
#                                  release's ops/appearance (install.sh appearance) over the world folder its route's stream names
#                                  (its facts.json, world.kinds and entries/) with the replica the page loads (the
#                                  binding's clientDir), the file in $DATA/appearance by its hash; the page's config then
#                                  names it (`v2Appearance`) and draws a held thing of the world's own from its entry.
#                                  move runs it after the served client; a world it cannot read keeps its binding
#   mailbox plan|apply|check       the owner's messages (R13): plan prints what apply would change (the mailbox key,
#                                  made once, 0600; `--mailbox-key` in directory.args; `--mailbox <directory>
#                                  --mailbox-key` in each gateway-<world>.env), apply changes it; check sends one
#                                  owner's message for a grant nobody holds through each world's gateway and wants it
#                                  accepted, then closes it at the directory. move applies before the gateways
#                                  restart and checks after the directory.
#                                  A world stopped, fenced, left or asleep is not asked, save the move's canary
#                                  (RELEASE_CANARY) asleep; gateways here and none asked fails the check (#6586)
#   inbox plan|apply               words kept for an away Soul (#6535): plan prints each gateway-<world>.env without
#                                  `--inbox-dir` (the folder of its --tokens, plus inbox), apply adds it at the end;
#                                  move applies it after the mailbox, before the gateways restart
#   eden-alias plan|apply          the Eden alias in the world-authority map (#6199): created, unchanged, or a stale one
#                                  of Eden's replaced; one held by another world is refused. plan changes nothing;
#                                  move applies it after the mailbox and goes on when it is refused
#   front-door plan|move <sha>     the front door (#6558), from this release's proxy.tar: plan, read only, renders the
#                                  release's file (frontdoor-install.sh render) and compares it with the live one
#                                  ($CADDY_ETC/sites/soul-game.caddy): `front-door: same`, or `front-door: differs`
#                                  with the path families (front-paths.json) the live file lacks and how many world
#                                  lines differ, and a line for each older name's file (sites/souls-game.caddy, #4972)
#                                  not installed or not the release's, then, when they differ, the install's own checks run read only
#                                  (frontdoor-install.sh check, #7336): one that would refuse is `warn:
#                                  release.front-door: the install would refuse: <its line>`; then the one root
#                                  command that installs it; it never prints a line of
#                                  either file (the live one holds the machine's port and proxy ranges, and a run's log
#                                  is public). move unpacks proxy.tar
#                                  to $LIB/proxy unless it already holds that tar (its .artifact), then by
#                                  RELEASE_FRONT_DOOR: `compare` (the default, and what any other value does, with a
#                                  warning) compares as plan does and, when they differ, prints the one root command;
#                                  `install` runs that command, frontdoor-install.sh (it checks first, changes nothing
#                                  on a failed check and puts the file before back on a failed check after the write).
#                                  Its failure is `warn: release.front-door: <its last line>`, never the release's stop
#   rollback <to> <from> <world>...   `deploy rollback`: refuses unless each world is pinned to <from>, and a world on
#                                  a store generation (#4954) unless <to> reads it. Exit 3 names those that did not go
#                                  back whole: still on <from>, on <to> and not serving, or on neither
#   rollback check <to> <from> <world>...   the same questions, but for whether <to> can read a world, which `deploy
#                                  rollback` alone asks; says which build each world is pinned to, changes nothing
#   reseed <sha> check|run [<label>]   Eden fresh on this release's build (reseed/reseed-eden.sh with this release's
#                                  world-aside and kinds); with <label>, resumes that reseed. check changes nothing
#   reseed-undo <label> check|run  undoes that reseed, with the undo the release it moved to carried
#   placement <sha> check|run      New world on this release's build ($ETC/placement.json; with none, nothing to do):
#                                  each template of the catalogue (a folder with a `template` file) and each of the
#                                  repository's the release carries (templates/, from its facts with the release's
#                                  kinds as its entries, E105) seeded, published
#                                  by the release's publish-template and dry-run forked by its worldd, in a folder
#                                  beside the catalogue; check stops there and changes nothing. run then, with
#                                  souls-host.service stopped (an operator's placement in flight waited for) and the directory down
#                                  when the catalogue it reads changes, renames into place the library's worldd and
#                                  ops/ (the previous: .worldd.prev, .ops.prev), the pin (.placement.json.prev) and each
#                                  template (templates/.aside/<name>), and starts them again; if a rename fails or the
#                                  directory is then unhealthy, all of it goes back. A failure before the renames
#                                  changes nothing: the previous templates stay. An exported template (EXPORTED,
#                                  #9562) takes its facts and kinds from the release and its entry point, moves and
#                                  body catalogue from the catalogue's. The first copy of each of FIRST_KEPT stays for
#                                  good, as its release made it, under templates/.aside/<name>.own. No world's folder is
#                                  written. Before the renames `ops support-ship` puts each world's support in the bucket
#                                  and its --check asks that every world has one: if not, or it cannot ask, nothing is
#                                  renamed, `warn: release.placement-waits` says how many worlds ($ETC/support-check.txt names
#                                  them: the log is public), it exits 0 and a rerun does it. A world with
#                                  none to ship is named by the operator in $ETC/support-missing. A run killed between
#                                  the renames is put back by the next one, which then does them again
#   news <sha> <version> <link> <date>   one release entry in $DATA/news.jsonl, keyed by its link; refuses
#                                  `release.not-live` unless this release moved every world
# A refusal prints `refused: <name>: <why>` and exits 3; it changes nothing it has not already done.
set -euo pipefail

DATA=${RELEASE_DATA:-/var/lib/souls}
WORLDS_ROOT=${WORLDS_ROOT:-$DATA/worlds}
# the longest one world's `worldd entries plan|stage` may take, seconds
ENTRIES_WITHIN_S=${ENTRIES_WITHIN_S:-300}
LIB=${RELEASE_LIB:-/usr/local/lib/souls}
ETC=${RELEASE_ETC:-/etc/souls}
UNITS=${RELEASE_UNITS:-/etc/systemd/system}
export WORLDS_ROOT
# The artifacts of a release, by their names under builds/<hash>/; worldd's hash is its build (O1, O7). directoryd,
# origin.tar and units.tar (souls-directory.service, souls-origin.service, souls-watch-look.service, souls-mcp.service,
# souls-host.service and souls-usage's service and timer: the placement step lays the last three) are the directory,
# the viewers' origin and the watcher's look (watch.tar, M10 #5490: its unit runs it as souls, which cannot read the
# production checkout, so each release refreshes this copy).
ARTIFACTS=(worldd gatewayd page.tar client.tar directoryd origin.tar units.tar watch.tar mcp.tar proxy.tar)
# The repository's templates kept as a genesis, not as facts (#9562), each `<name> <genesis> <map>`: `bundle` exports
# their facts, so the generated 12 MB are never committed.
EXPORTED=('eden-2026 worlds/templates/eden-2026.json content/worlds/eden/map.json'
  'mars-camp worlds/templates/mars-camp.json content/worlds/mars/map.json')
# Templates whose first copy, as the release before it was exported made it (Eden: #9562, the camp: #11825),
# `placement` keeps for good: .aside/<name>.own.
FIRST_KEPT=(eden-2026 mars-camp)
# Unit files a release does not lay (install.sh does); units.tar carries them so the move can say which are older here.
UNITS_COMPARED=(worldd@.service souls-gateway@.service souls-agents.service souls-alarms.service souls-place.service souls-cost.service)
# The front door's files (#6558): proxy.tar, unpacked to $LIB/proxy by the move; Caddy's folder, whose
# sites/soul-game.caddy is the live front door; the routes table its world lines are made from.
FRONT_DOOR_FILES=(soul-game-moved.caddy moved-install.sh frontdoor-install.sh front-paths.json souls-game.caddy)
# The older names' files among them (#4972): each its own site, installed by frontdoor-install.sh as sites/<file>
FRONT_DOOR_OLD_NAMES=(souls-game.caddy)
CADDY_ETC=${RELEASE_CADDY_ETC:-/etc/caddy}
ROUTES_TABLE=${RELEASE_ROUTES:-$DATA/routes/worlds.json}
# The services the move restarts after the worlds and the gateway; the scratch machine runs none (scratch.sh). The
# look moves only where the operator installed it ($ETC/watch.env, v2/docs/runbook/alerts.md). mcp is the chat-app
# connector (souls-mcp.service, mcp.tar; v2/docs/runbook/mcp.md), moved last by mcp_move: its failure only warns.
SERVICES=${RELEASE_SERVICES-directory origin watch mcp}
# What moves them, carried with the release; world-aside sets a world's store objects aside for a reseed (0.133 R13);
# assets-check, the gateway's uploads checker (#1960), goes in beside the gateway when the gateway moves; store-copy is
# store-switch.sh's copy tool (v2/docs/runbook/store-switch.md), carried so the host need not build it; templates is
# publish-template, which `placement` republishes the catalogue's templates with; ops ships and checks each world's
# support (`ops support-ship`) before the templates they were made from are replaced.
TOOLS=(deploy gateway-upgrade world-aside assets-check store-copy templates ops)
# The launcher and the unit files that no release lays (#9982). A release builds them, stages them under
# $DATA/releases/<sha>/launcher/ and lays none: files.json there names each by its hash, so that a later install can lay
# the released bytes. manifest.json does not name them, and nothing else here or in an older release reads them. A
# release never fails for them: `warn: release.launcher`, and it goes on without them.
LAUNCHER=(supervisor worldd@.service souls-gateway@.service souls-agents.service)
# A reseed of Eden, carried under reseed/ with the kinds it seeds from (content/kinds at the release's commit) and its
# stock (reseed/stock: content/worlds/eden/stock.json and content/library/, #4837).
RESEED=(reseed-eden.sh reseed-eden-undo.sh)

die() {
  echo "release: $*" >&2
  exit 2
}
refuse() {
  echo "refused: $*"
  exit 3
}

# A file's hash as O1 names a build: the SHA-256 multihash, `1220` and 64 hex.
hash() {
  local s
  if command -v sha256sum > /dev/null; then s=$(sha256sum "$1"); else s=$(shasum -a 256 "$1"); fi
  echo "1220${s:0:64}"
}

# The manifest's artifacts, one `<name> <hash> <bytes>` line each (bundle writes one artifact per line).
entries() { sed -n 's/^{"name":"\([^"]*\)","hash":"\(1220[0-9a-f]\{64\}\)","bytes":\([0-9]*\)}.*/\1 \2 \3/p' "$1"; }
field() { sed -n "s/.*\"$2\":\"\\([^\"]*\\)\".*/\\1/p" "$1" | head -1; }
artifact() { entries "$1" | awk -v n="$2" '$1 == n {print $2}'; }

# A4: every check release-checks.txt (beside this file) lists passed at <sha>: a run of that name
# concluded success there. 0.133 R13: for `ci-ok` and the v2 legs, so does the merge queue's `ci` run concluding
# success at <sha> (a queued commit lands on main as itself): a pull request enters the queue only with ci-ok green at
# its own head, which needs every v2 leg its paths select, and the queue's run checks that the combined code
# compiles. Main's own push run is often cancelled by the next merge, and runs no leg its paths do not select.
checks() {
  local sha=$1 list names passed n queued counted='' missing=()
  list=$(dirname "$0")/release-checks.txt
  [[ $sha =~ ^[0-9a-f]{40}$ ]] || die "checks <full 40-hex sha>"
  names=$(sed -e 's/[[:space:]]*#.*//' -e '/^[[:space:]]*$/d' "$list") || die "no list of checks at $list"
  [ -n "$names" ] || die "no checks listed in $list"
  passed=$(gh api --paginate "repos/${GITHUB_REPOSITORY:?}/commits/$sha/check-runs?per_page=100" --jq \
    '.check_runs[] | select(.conclusion == "success") | .name' | sort -u)
  queued=$(gh api "repos/${GITHUB_REPOSITORY:?}/actions/runs?head_sha=$sha&event=merge_group&per_page=100" --jq \
    '[.workflow_runs[] | select(.name == "ci" and .conclusion == "success")] | length')
  if [ "${queued:-0}" -gt 0 ]; then
    counted=$(grep -xE 'ci-ok|v2-.+' <<< "$names" | grep -vxF -- "$passed" || true)
    echo "checks: the merge queue's ci run passed at ${sha:0:12}: that proves the combined code compiles, not that a v2 test passes on it"
    passed=$(printf '%s\n' "$passed" "$counted" | sort -u)
  fi
  while IFS= read -r n; do
    grep -qxF -- "$n" <<< "$passed" || missing+=("$n")
  done <<< "$names"
  if [ ${#missing[@]} -gt 0 ]; then
    for n in "${missing[@]}"; do echo "refused: release.missing-check: $n has not passed at ${sha:0:12}"; done
    exit 3
  fi
  # one line, the last: release.yml's summary shows only that one
  [ -z "$counted" ] || counted="; only counted by the merge queue's run, their tests not run at this commit (a full ci run there runs them): $(tr '\n' ' ' <<< "$counted")"
  echo "checks: every listed check passed or counts at ${sha:0:12}: $(tr '\n' ' ' <<< "$names")$counted"
}

# launcher_bundle <bundle> <sha> <version> <cargo release dir>: launcher/ with its files.json, in manifest.json's form
# (`entries`, `artifact` read it). Called as a condition, so `set -e` does not hold in it: every step says `|| return 1`.
launcher_bundle() {
  local to=$1/launcher units n h lines=()
  units=$(dirname "$0")/../units
  rm -rf "$to" && mkdir -p "$to" || return 1
  install -m 755 "$4/supervisor" "$to/supervisor" || return 1
  for n in "${LAUNCHER[@]:1}"; do install -m 644 "$units/$n" "$to/$n" || return 1; done
  for n in "${LAUNCHER[@]}"; do
    h=$(hash "$to/$n") && [[ $h =~ ^1220[0-9a-f]{64}$ ]] || return 1
    lines+=("$(printf '{"name":"%s","hash":"%s","bytes":%s}' "$n" "$h" "$(wc -c < "$to/$n" | tr -d ' ')")")
  done
  {
    printf '{"commit":"%s","version":"%s","artifacts":[\n' "$2" "$3"
    printf '%s\n' "${lines[@]}" | sed '$!s/$/,/'
    printf ']}\n'
  } > "$to/files.json" || return 1
  echo "bundle: the launcher and its unit files, which this release does not lay (#9982)"
  entries "$to/files.json" | awk '{printf "  %-22s %s  %s bytes\n", $1, $2, $3}'
  h=$(hash "$to/files.json") && echo "  files.json             $h, by which an install names all of them"
}

# launcher_stage <bundle> <release folder>: what the bundle carries, if its bytes are its list's and the program starts
# on this machine; what an earlier stage of this commit left goes first. A condition too (launcher_bundle).
launcher_stage() {
  local from=$1/launcher to=$2/launcher n h by=()
  rm -rf "$to" "$2/.launcher.new" || return 1
  [ -f "$from/files.json" ] || { echo "stage: the bundle has no launcher"; return 1; }
  for n in "${LAUNCHER[@]}"; do
    h=$(artifact "$from/files.json" "$n")
    [ -n "$h" ] && [ "$(hash "$from/$n")" = "$h" ] || { echo "stage: the launcher's $n is not what its list names"; return 1; }
  done
  if command -v timeout > /dev/null; then by=(timeout 20); fi
  h=$(artifact "$from/files.json" supervisor)
  [ "$(${by[@]+"${by[@]}"} "$from/supervisor" hash "$from/supervisor" 2> /dev/null)" = "$h" ] || { echo "stage: the launcher does not start on this machine"; return 1; }
  cp -R "$from" "$2/.launcher.new" && mv "$2/.launcher.new" "$to" || { rm -rf "$2/.launcher.new"; return 1; }
  echo "stage: the launcher ${h:0:16}… and its unit files to ${to#"$DATA"/}; this release does not lay them"
}
LAUNCHER_LEFT="the release goes on without the launcher's files (#9982): no install can lay them from this release"

bundle() {
  local out=$1 sha=$2 version=$3 bins=$4 page=$5 client=$6 pkg=${7:-$6/../target/wasm-load/pkg} a t lines=() served=()
  [[ $sha =~ ^[0-9a-f]{40}$ ]] || die "bundle: the sha is the full 40 hex"
  # X2: the page folder is the body files (bodies.ts) or a page build
  [ -f "$page/index.html" ] || [ -f "$page/assets/bodies/bodies.json" ] || die "bundle: no page folder at $page"
  [ -f "$client/release.json" ] && [ -f "$client/pin.mjs" ] || die "bundle: no client pin (release.json, pin.mjs) at $client"
  rm -rf "$out"
  mkdir -p "$out/artifacts" "$out/bin"
  install -m 755 "$bins/worldd" "$out/artifacts/worldd"
  install -m 755 "$bins/gatewayd" "$out/artifacts/gatewayd"
  install -m 755 "$bins/directoryd" "$out/artifacts/directoryd"
  # The origin's files as the install puts them (install.sh origin), and the two services' unit files.
  bash "$(dirname "$0")/../install.sh" origin "$out/origin"
  COPYFILE_DISABLE=1 tar -C "$out/origin" -cf "$out/artifacts/origin.tar" .
  mkdir -p "$out/units"
  cp "$(dirname "$0")/../units/souls-directory.service" "$(dirname "$0")/../units/souls-origin.service" \
    "$(dirname "$0")/../units/souls-watch-look.service" "$(dirname "$0")/../units/souls-mcp.service" \
    "$(dirname "$0")/../units/souls-host.service" "$(dirname "$0")/../units/souls-usage.service" \
    "$(dirname "$0")/../units/souls-usage.timer" "$out/units/"
  for t in "${UNITS_COMPARED[@]}"; do cp "$(dirname "$0")/../units/$t" "$out/units/"; done
  COPYFILE_DISABLE=1 tar -C "$out/units" -cf "$out/artifacts/units.tar" .
  bash "$(dirname "$0")/../install.sh" watch "$out/watch"
  COPYFILE_DISABLE=1 tar -C "$out/watch" -cf "$out/artifacts/watch.tar" .
  mkdir -p "$out/proxy"
  for t in "${FRONT_DOOR_FILES[@]}"; do cp "$(dirname "$0")/../proxy/$t" "$out/proxy/$t"; done
  COPYFILE_DISABLE=1 tar -C "$out/proxy" -cf "$out/artifacts/proxy.tar" .
  rm -rf "$out/origin" "$out/units" "$out/watch" "$out/mcp" "$out/proxy"
  COPYFILE_DISABLE=1 tar -C "$page" -cf "$out/artifacts/page.tar" .
  # The served client (R17): the `soul` release the pin names (K36b #6094, $client/release.json), fetched and checked
  # by its hash, not built from this tree; its files by name, version, length and hash, as soul-client.json gives them.
  # Beside them, the pin's copy (release.json) naming this release: /v1/config's window and `world` (#6398).
  node "$client/pin.mjs" served --out "$out/served" --release "$version" > /dev/null || die "bundle: the pinned client (node $client/pin.mjs check)"
  local stamp
  stamp=$(node -p "require('$out/served/soul-client.json').version")
  COPYFILE_DISABLE=1 tar -C "$out/served" -cf "$out/artifacts/client.tar" .
  # The chat-app connector (#7361): that same served client, unpacked (install.sh mcp).
  bash "$(dirname "$0")/../install.sh" mcp "$out/mcp" "$pkg" "$version" "$out/served"
  COPYFILE_DISABLE=1 tar -C "$out/mcp" -cf "$out/artifacts/mcp.tar" .
  rm -rf "$out/mcp"
  for t in "$out"/served/*; do
    case ${t##*/} in soul-client.json | release.json) continue ;; esac
    served+=("$(printf '{"served":"%s","version":"%s","hash":"%s","bytes":%s}' "${t##*/}" "$stamp" "$(hash "$t")" "$(wc -c < "$t" | tr -d ' ')")")
  done
  rm -rf "$out/served"
  for t in "${TOOLS[@]}"; do install -m 755 "$bins/$t" "$out/bin/$t"; done
  launcher_bundle "$out" "$sha" "$version" "$bins" || { rm -rf "$out/launcher"; echo "warn: release.launcher: $LAUNCHER_LEFT"; }
  install -m 755 "$0" "$out/release.sh"
  bash "$(dirname "$0")/../install.sh" ops "$out/ops"
  # `appearance binding`'s tool (#6798) beside the placement scripts, so stage and placement carry it with them.
  bash "$(dirname "$0")/../install.sh" appearance "$out/ops/appearance"
  mkdir -p "$out/reseed"
  for t in "${RESEED[@]}"; do install -m 755 "$(dirname "$0")/../cutover/$t" "$out/reseed/$t"; done
  cp -R "$(dirname "$0")/../../../../content/kinds" "$out/reseed/kinds"
  # Eden's stock and the libraries it draws (#4837), as a world folder keeps them: reseed-eden.sh seeds with them.
  mkdir -p "$out/reseed/stock/library"
  cp "$(dirname "$0")/../../../../content/worlds/eden/stock.json" "$out/reseed/stock/stock.json"
  cp "$(dirname "$0")/../../../../content/library/"*.json "$out/reseed/stock/library/"
  # The repository's own templates (E105, #5419): each worlds/templates/<name>/ holding a facts.json, with its entry
  # point, which `placement` seeds with the whole kind library (reseed/kinds) and publishes into the catalogue.
  mkdir -p "$out/templates"
  for t in "$(dirname "$0")"/../../../../worlds/templates/*/facts.json; do
    [ -f "$t" ] || continue
    mkdir -p "$out/templates/$(basename "$(dirname "$t")")"
    cp "$(dirname "$t")"/{facts,entry}.json "$out/templates/$(basename "$(dirname "$t")")/"
  done
  local name genesis map to
  to=$(cd "$out/templates" && pwd)
  for t in ${EXPORTED[@]+"${EXPORTED[@]}"}; do
    read -r name genesis map <<< "$t"
    mkdir -p "$to/$name"
    (cd "$(dirname "$0")/../../../.." && node v2/tools/import-eden/export/export.ts --template "$genesis" --map "$map" --out "$to/$name/facts.json") > /dev/null \
      || die "bundle: $name's facts could not be exported from $genesis (packages: prepare.sh)"
    echo "bundle: template $name: $(wc -c < "$to/$name/facts.json" | tr -d ' ') bytes of facts from $genesis"
  done
  for a in "${ARTIFACTS[@]}"; do
    lines+=("$(printf '{"name":"%s","hash":"%s","bytes":%s}' "$a" "$(hash "$out/artifacts/$a")" "$(wc -c < "$out/artifacts/$a" | tr -d ' ')")")
  done
  # one artifact per line, as `entries` reads it
  {
    printf '{"commit":"%s","version":"%s","artifacts":[\n' "$sha" "$version"
    printf '%s\n' "${lines[@]}" | sed '$!s/$/,/'
    printf '],"served":[\n'
    printf '%s\n' "${served[@]}" | sed '$!s/$/,/'
    printf ']}\n'
  } > "$out/manifest.json"
  echo "bundle: ${#ARTIFACTS[@]} artifacts at ${sha:0:12}"
  entries "$out/manifest.json" | awk '{printf "  %-11s %s  %s bytes\n", $1, $2, $3}'
}

verify() {
  local rel=$DATA/releases/$1 name h n got bad=0
  [ -f "$rel/manifest.json" ] || refuse "release.not-staged: $1"
  printf '| artifact | manifest hash | staged file | its hash | equal |\n|---|---|---|---|---|\n'
  while read -r name h n; do
    got=missing
    [ -f "$WORLDS_ROOT/builds/$h/$name" ] && got=$(hash "$WORLDS_ROOT/builds/$h/$name")
    printf '| %s | %s | builds/%s…/%s | %s | %s |\n' "$name" "$h" "${h:0:16}" "$name" "$got" "$([ "$got" = "$h" ] && echo yes || echo NO)"
    [ "$got" = "$h" ] || bad=1
  done < <(entries "$rel/manifest.json")
  [ "$bad" = 0 ] || refuse "release.staged-mismatch: a staged file is not what the manifest names"
}

stage() {
  local from=$1 sha name h n d rel
  [ -f "$from/manifest.json" ] || die "stage: $from is not a bundle"
  sha=$(field "$from/manifest.json" commit)
  [ "$(entries "$from/manifest.json" | wc -l | tr -d ' ')" = "${#ARTIFACTS[@]}" ] || refuse "release.manifest: not ${#ARTIFACTS[@]} artifacts"
  # Nothing is written unless every artifact's bytes are the manifest's.
  while read -r name h n; do
    [ "$(hash "$from/artifacts/$name")" = "$h" ] || refuse "release.hash-mismatch: $name is not $h"
  done < <(entries "$from/manifest.json")
  # A binary built against a newer system library than this machine's will not start: find out before any pin moves.
  "$from/artifacts/worldd" schemas > /dev/null 2>&1 || refuse "release.will-not-start: worldd schemas fails on this machine"
  while read -r name h n; do
    d=$WORLDS_ROOT/builds/$h
    if [ -f "$d/$name" ] && [ "$(hash "$d/$name")" = "$h" ]; then
      echo "stage: $name already at builds/${h:0:16}…"
      continue
    fi
    mkdir -p "$d"
    install -m 755 "$from/artifacts/$name" "$d/.$name.new"
    mv "$d/.$name.new" "$d/$name"
    echo "stage: $name to builds/${h:0:16}…"
  done < <(entries "$from/manifest.json")
  rel=$DATA/releases/$sha
  mkdir -p "$rel/bin" "$rel/moved"
  install -m 644 "$from/manifest.json" "$rel/manifest.json"
  install -m 755 "$from/release.sh" "$rel/release.sh"
  for n in "${TOOLS[@]}"; do install -m 755 "$from/bin/$n" "$rel/bin/$n"; done
  rm -rf "$rel/reseed" "$rel/ops" "$rel/templates"
  cp -R "$from/reseed" "$rel/reseed"
  cp -R "$from/ops" "$rel/ops"
  if [ -d "$from/templates" ]; then cp -R "$from/templates" "$rel/templates"; fi
  verify "$sha"
  launcher_stage "$from" "$rel" || echo "warn: release.launcher: $LAUNCHER_LEFT"
}

every_world() { [ ! -d "$WORLDS_ROOT/worlds" ] || find "$WORLDS_ROOT/worlds" -mindepth 1 -maxdepth 1 -type d 2> /dev/null | sed 's|.*/||' | sort; }
# A world whose worldd unit is disabled was stopped on purpose, its data kept (29 Nov: five test worlds, Gene's
# choice). So is a world being archived or archived (#7498): the archive's fence, $ETC/placement-data/archived/<world>,
# is set before its units stop, and both units test it before they start (worldd@.service, souls-gateway@.service), so
# a deploy's restart could only fail (0.163). A release leaves either stopped: it is not deployed (which restarts), its
# gateway is not upgraded, and it is not a world the release must move or announce.
archiving() { [ -e "$ETC/placement-data/archived/$1" ]; }
stopped() { archiving "$1" || [ "$(systemctl is-enabled "worldd@$1.service" 2> /dev/null)" = disabled ]; }
# What the move does with a world `stopped` holds for, in words: a fenced world may still run (the fence is set before its
# units stop), so it is left as it is, never said to be stopped.
why_stopped() {
  if archiving "$1"; then echo "left as it is: its archive fence is set (archived, or being archived), so it would not start again"
  else echo "stays stopped: worldd@$1 is disabled"; fi
}
worlds() {
  local w
  for w in $(every_world); do stopped "$w" || echo "$w"; done
}
# #7677: the launch guard reads the directory row too (supervisor `archive_guard`): an archive asked for marks the row
# before the host's archive runs, and one that then fails (#7582) leaves the world serving with no fence, which no
# restart on any build brings back (0.166). The move asks its own release's deploy for the guard's verdict
# (`deploy archived`, RELEASE_DEPLOY, set by the move) and leaves such a world as it is, recorded in `left/<world>`.
ARCHIVED_ROW_LEFT="left as it is: its directory row is archived or being archived, so it would not start again"
archived_row() {
  [ -n "${RELEASE_DEPLOY:-}" ] || return 1
  case $(SOULS_ARCHIVE_FENCES="$ETC/placement-data/archived" "$RELEASE_DEPLOY" archived "$1" 2> /dev/null) in archived*) return 0 ;; esac
  return 1
}
# A world that does not serve before the move (#7527) is dead on any build: 0.164's move deployed one, the canary watch
# saw it end while starting, pinned it back, and the old build did not serve either (`canary.not-serving`), so one dead
# world held every release. The move asks each world's socket first, as the canary watch does (supervisor deploy.rs
# `served_socket`: a placed world's under <root>/../run/, else its folder's own), for RELEASE_SERVING_S seconds; a world
# that never answers is left as it is (not deployed, its gateway not upgraded), named, and recorded in the release's
# `left/<world>` for the mailbox check and news. A world that served before and fails after still stops the release.
# RELEASE_PROBE_SERVING=0 skips the probe (a machine with no world programs, as the release tests' stand-ins).
NOT_SERVING="left as it is: not serving before the move (no answer on its socket), so a deploy could not prove the build"
served_socket() {
  if [ -d "$WORLDS_ROOT/../run" ]; then echo "$WORLDS_ROOT/../run/$1.sock"; else echo "$WORLDS_ROOT/worlds/$1/gateway.sock"; fi
}
# The socket is asked by its name from its folder: a world's path can be longer than a socket address allows.
SERVING_PROBE='const net = require("net"), path = require("path"), [sock, within] = process.argv.slice(1), end = Date.now() + Number(within) * 1000;
try { process.chdir(path.dirname(sock)); } catch { process.exit(1); }
const once = () => { const s = net.connect(path.basename(sock)); s.once("connect", () => { s.destroy(); process.exit(0); });
  s.once("error", () => { if (Date.now() >= end) process.exit(1); setTimeout(once, 250); }); };
once();'
# #7717: a world that serves and then dies, again and again (0.167: one killed by its memory cap about every 105 s since
# 6 Dec), answers a probe in one window and not in the next, so one run left it and the rerun deployed it. The
# supervisor's restart record (`health/<world>.log`, one `<ms> exit <what>` per failure, a planned stop is `stop`) says
# what one probe cannot: a world with RELEASE_LOOP_EXITS failed exits in the last RELEASE_LOOP_MIN minutes is left as it
# is, like a world not serving. `looping` prints its count and window.
LOOP_PROBE='const fs = require("fs"), [file, min, most] = process.argv.slice(1), since = Date.now() - Number(min) * 60000;
let text = ""; try { text = fs.readFileSync(file, "utf8"); } catch { process.exit(1); }
const n = text.split("\n").filter((l) => { const [t, what] = l.split(" "); return what === "exit" && Number(t) >= since; }).length;
if (n < Number(most)) process.exit(1);
console.log(`${n} failed exits in the last ${min} min`);'
looping() { node -e "$LOOP_PROBE" "$WORLDS_ROOT/health/$1.log" "${RELEASE_LOOP_MIN:-10}" "${RELEASE_LOOP_EXITS:-3}"; }
# A world asleep (O2, #6586): its unit inactive with last exit 75, as sleep-rollout.sh's `state` reads it. Its socket is
# closed, so it is not asked whether it serves: every world but the canary is deployed with `--leave-asleep`, which
# pins a sleeper and gives it its entries and starts nothing (`MovedAsleep`); its next wake runs the new build. The
# canary is restarted and watched asleep or not: a release must have seen the new build serve once.
asleep() {
  ! systemctl is-active --quiet "worldd@$1.service" 2> /dev/null \
    && [ "$(systemctl show -p ExecMainStatus --value "worldd@$1.service" 2> /dev/null)" = 75 ]
}
serving() {
  [ "${RELEASE_PROBE_SERVING:-1}" != 0 ] || return 0
  node -e "$SERVING_PROBE" "$(served_socket "$1")" "${RELEASE_SERVING_S:-10}"
}
# The directory's store for deploy's pins: the one worldd@'s launcher reads (#1960 B6). The install's drop-in gives
# worldd@ the secrets file after the unit's directory.env, so its store settings (only those) come from there and win,
# as systemd reads them (0.133 ST2: the store is set in secrets.env only).
directory_env() {
  local k v
  if [ -f "$ETC/directory.env" ]; then
    set -a
    # shellcheck disable=SC1091
    . "$ETC/directory.env"
    set +a
  fi
  if [ -r "$ETC/secrets.env" ]; then
    while IFS='=' read -r k v; do
      k=${k#export }
      case $k in
        DIRECTORY_STORE_* | AWS_ACCESS_KEY_ID | AWS_SECRET_ACCESS_KEY | AWS_DEFAULT_REGION)
          v=${v%\"} v=${v#\"} v=${v%\'} v=${v#\'}
          export "$k=$v"
          ;;
      esac
    done < "$ETC/secrets.env"
  fi
}

# A world whose start is refused for a file it cannot read is down on every build: its rehearsal runs without the
# machine's settings, so it passes, and the way back restarts it into the same refusal. So whether each unit the move
# restarts could start again is asked first, while all of them still run.
# START_READS, run in a unit made for the question, prints `reads` or `cannot: <why>`, never a value: with a backup
# bucket set, the key's file must be there, readable, its first line of 16 bytes or more (directoryd backup.rs). $1: the
# SOULS_BACKUP_KEY_FILE the unit's start line sets, which wins over its settings; a file in the unit's folder of
# credentials is `@credentials@/<name>`, since this unit has a folder of its own.
START_READS='case ${SOULS_BACKUP_URL:-} in *[![:space:]]*) ;; *) echo reads; exit ;; esac
f=${1:-${SOULS_BACKUP_KEY_FILE:-}}
case $f in @credentials@/*) f=${CREDENTIALS_DIRECTORY:-/nowhere}/${f#*/} ;; esac
if [ -z "$f" ]; then echo "cannot: SOULS_BACKUP_URL is set and SOULS_BACKUP_KEY_FILE is not"; exit; fi
if ! k=$(head -n 1 "$f" 2> /dev/null); then echo "cannot: the file SOULS_BACKUP_KEY_FILE names is not there or not readable by $(id -un)"; exit; fi
if [ "$(printf %s "$k" | wc -c)" -lt 16 ]; then echo "cannot: the first line of the file SOULS_BACKUP_KEY_FILE names has fewer than 16 bytes"; exit; fi
echo reads'
# key_file <text>: the SOULS_BACKUP_KEY_FILE a start line or a list of settings gives, as START_READS takes it.
key_file() {
  local f
  f=$(grep -oE "SOULS_BACKUP_KEY_FILE=[\"']?[^ ;\"']+" <<< "$1" | tail -1) || return 0
  f=${f#*=} f=${f#[\"\']}
  case $f in /run/credentials/*/* | *CREDENTIALS_DIRECTORY*/*) f=@credentials@/${f##*/} ;; esac
  echo "$f"
}
# can_read <unit...>: refuses when one of them could not start again. The question is put by a unit of its own with the
# user, the settings files, the credentials and the start line's own setting that systemd gives the real one, drop-ins
# and all: never by what a settings file says alone. systemd reads the files, so no value is in a command line. Units
# alike are asked once. One that cannot be asked is only a warning: this never holds a release on its own fault.
can_read() {
  local u i s line f shown with creds key odd last='' heard='' said masked=0 asked=0 unasked=0 cannot=0 note=$ETC/reads-check.txt bad=''
  # a machine without systemd (a rehearsal's)
  command -v systemctl > /dev/null || set --
  for u; do
    said=
    shown=$(systemctl show "$u" -p LoadState -p ActiveState -p User -p Group -p SupplementaryGroups -p ProtectHome -p ProtectSystem \
      -p PrivateTmp -p Environment -p EnvironmentFiles -p ExecStart 2> /dev/null < /dev/null) || true
    # Only a unit systemd does not know is passed over (a scratch machine, the tests' stand-ins). One it holds as broken
    # does not start again: two start lines from a drop-in, say, are `bad-setting`.
    line=$(sed -n 's/^LoadState=//p' <<< "$shown")
    [ "$line" != not-found ] || continue
    # A world an operator masked and that does not run: nothing starts it, a release neither (it only pins a sleeper).
    # One that is masked and runs would not come back from its restart: that is a `cannot` below.
    if [ "$line" = masked ] && [[ $u = worldd@* ]] && grep -qE '^ActiveState=(inactive|failed)$' <<< "$shown"; then
      masked=$((masked + 1))
      continue
    fi
    asked=$((asked + 1)) with=() key= odd=
    case $line in
      loaded) ;;
      '') said="systemctl show gave no answer" ;;
      bad-setting | error | masked) said="cannot: systemd does not start it as its unit stands (LoadState=$line)" ;;
      *) said="LoadState=$line" ;;
    esac
    while IFS= read -r line; do
      case $line in
        *=) ;;
        User=* | Group=* | SupplementaryGroups=* | ProtectHome=* | ProtectSystem=* | PrivateTmp=*) with+=(-p "$line") ;;
        EnvironmentFiles=*)
          f=${line#*=}
          case $f in
            *'(ignore_errors=no)')
              f=${f% (ignore_errors=*}
              with+=(-p "EnvironmentFile=$f")
              # `ls` of its folder tells a file that is not there from one this user may not look at
              case $f in
                *[*?[]*) ;; # a pattern
                *) [ -e "$f" ] || ! ls "$(dirname "$f")" > /dev/null 2>&1 || said=${said:-"cannot: a settings file its unit requires is not there"} ;;
              esac
              ;;
            *) with+=(-p "EnvironmentFile=-${f% (ignore_errors=*}") ;;
          esac
          ;;
        ExecStart=*) key=$(key_file "$line") ;;
        Environment=*)
          f=$(key_file "$line")
          [ -z "$f" ] || with+=(-p "Environment=SOULS_BACKUP_KEY_FILE=$f")
          f=$(grep -oE 'SOULS_BACKUP_URL=[^ "]*' <<< "$line" || true)
          [ -z "$f" ] || with+=(-p "Environment=$f")
          ;;
      esac
    done <<< "$shown"
    # the credentials from the unit's text, which `systemctl show` prints as [unprintable]; an empty one clears those
    # before it, as systemd reads them, and %i is its instance. One with another specifier is not carried
    i=${u%.service} i=${i#*@} creds=()
    while IFS= read -r line; do
      if [ -z "${line#*=}" ]; then creds=(); continue; fi
      line=${line//%i/$i} line=${line//%I/$i}
      case $line in *%*) ;; *) creds+=(-p "$line") ;; esac
    done < <(systemctl cat "$u" 2> /dev/null < /dev/null | sed -nE 's/^[[:space:]]*(LoadCredential(Encrypted)?)[[:space:]]*=[[:space:]]*/\1=/p' || true)
    with+=(${creds[@]+"${creds[@]}"})
    # a key the unit is given another way (SetCredential, ImportCredential, a folder): its absence here says nothing
    case $key in
      @credentials@/*) grep -qE "=${key#*/}(:|\$)" < <(printf '%s\n' ${creds[@]+"${creds[@]}"}) || odd="its key is a credential given in a way this check does not carry" ;;
    esac
    if [ -n "$said" ]; then
      :
    elif [ -n "$last" ] && [ "${with[*]-} $key$odd" = "$last" ]; then
      said=$heard
    else
      last="${with[*]-} $key$odd" s=0
      said=$(systemd-run --quiet --wait --pipe --collect -p RuntimeMaxSec=30 ${with[@]+"${with[@]}"} /bin/sh -s -- "$key" <<< "$START_READS" 2>&1) || s=$?
      # its answer, whatever else was printed beside it
      line=$(grep -m 1 -E '^(cannot: .*|reads)$' <<< "$said") && said=$line
      case $said in "cannot: the file "*) said=${odd:-$said} ;; esac
      # systemd's own exit status for a unit it does not start because a credential cannot be set up
      [ "$s" != 243 ] || said="cannot: a credential of its unit cannot be set up: its file is not there or not readable"
      heard=$said
    fi
    case $said in
      reads) ;;
      "cannot: "*) cannot=$((cannot + 1)) bad+="$u $said"$'\n' ;;
      *) unasked=$((unasked + 1)) bad+="$u could not be asked: ${said:-no answer}"$'\n' ;;
    esac
  done
  [ "$masked" = 0 ] || echo "reads: $masked masked and not running: not asked, for nothing starts them"
  if [ -z "$bad" ]; then
    rm -f "$note"
    if [ "$asked" = 0 ]; then echo "reads: no unit here to ask"; else echo "reads: all $asked can read the backup's key, where one is set"; fi
    return 0
  fi
  (umask 077; printf %s "$bad" > "$note.new" && mv -f "$note.new" "$note") || true
  [ "$unasked" = 0 ] || echo "warn: release.reads: $unasked of $asked could not be asked whether they can start again (${note##*/} on the machine names each and why)"
  [ "$cannot" != 0 ] || return 0
  [[ ${RELEASE_READS_ANYWAY:-} = *[![:space:]]* ]] || refuse "release.unreadable: $cannot of $asked could not start again: nothing was restarted (${note##*/} on the machine names each and why; if that is wrong, docs/release.md, What a start reads)"
  echo "warn: release.unreadable: $cannot of $asked could not start again (${note##*/} on the machine names each and why), and the release goes on: $RELEASE_READS_ANYWAY"
}
# The units a move restarts whose start reads the backup's settings: these worlds', and the directory's.
reading_units() {
  local w
  for w; do echo "worldd@$w.service"; done
  if grep -qw directory <<< " $SERVICES "; then echo souls-directory.service; fi
}
reads() {
  local w up=()
  # with a release's sha its deploy says which rows are archived, as in the move
  [ $# = 0 ] || RELEASE_DEPLOY=$DATA/releases/$1/bin/deploy
  directory_env
  # The worlds the move takes: one that does not run is not started by a release, so it holds none (#7527), and one whose
  # row is archived or that restarts in a loop is left as it is.
  for w in $(worlds); do
    if { asleep "$w" || systemctl is-active --quiet "worldd@$w.service"; } && ! archived_row "$w" && ! looping "$w" > /dev/null; then up+=("$w"); fi
  done
  # shellcheck disable=SC2046 # a unit's name is one word
  can_read $(reading_units ${up[@]+"${up[@]}"})
}

# Each world's support (what its start reads beside its log, #9580) in the bucket before the template it was made from is
# replaced (#9562): with it a restore needs no template. A world ships its own when it starts on a build that does; one a
# release does not start (asleep, held, stopped, left as it is), or whose build is older, ships none, so the release does.
# support_ops <rel> [--check]: `ops support-ship` with the store settings a world's own shipping has. A run's log is
# public and its output names worlds and may name a store: the callers print counts, its fixed reasons and exit codes,
# and what it said of each world goes to $ETC/support-check.txt.
# --in-release: it runs inside a move, which by hand it refuses to, and also replaces a copy older than the folder of a
# world that does not run (a sleeper this release gave new entries). --check exits 0 when every world has one that fits,
# 1 with a line `missing <instance>: <why>` for each that has not, 3 when it could not ask (`unread <instance>: <why>`
# for a world it could not read), 2 on a wrong use.
SUPPORT_WITHIN_S=${SUPPORT_WITHIN_S:-600}
store_env() {
  local k v
  directory_env
  if [ -r "$ETC/secrets.env" ]; then
    while IFS='=' read -r k v; do
      k=${k#export }
      case $k in
        SOULS_BACKUP_URL | SOULS_BACKUP_KEY_FILE | WORLDD_STORE)
          v=${v%\"} v=${v#\"} v=${v%\'} v=${v#\'}
          export "$k=$v"
          ;;
      esac
    done < "$ETC/secrets.env"
  fi
}
# no_support <rel>: why there is nothing to ship or ask, and 0; or 1 when there is. A release staged before its bundle
# carried ops goes its own way without the call; a machine whose settings name no store backs no world up (a scratch
# machine). Settings that cannot be read are neither.
no_support() (
  if [ ! -x "$1/bin/ops" ]; then echo "this release carries no ops (from before #9562)"; return 0; fi
  if [ -e "$ETC/secrets.env" ] && [ ! -r "$ETC/secrets.env" ]; then return 1; fi
  store_env
  [ -z "${DIRECTORY_STORE_URL:-}${DIRECTORY_STORE_ENDPOINT:-}${WORLDD_STORE:-}${SOULS_BACKUP_URL:-}" ] || return 1
  echo "no store is set on this machine, so no world is backed up"
)
# How long each call may take while new worlds are paused, for the worlds made since the calls before the pause.
SUPPORT_PAUSED_S=${SUPPORT_PAUSED_S:-60}
support_ops() (
  rel=$1
  shift
  store_env
  if command -v timeout > /dev/null; then exec timeout -k 5 "$SUPPORT_WITHIN_S" "$rel/bin/ops" support-ship --in-release "$@"; fi
  exec "$rel/bin/ops" support-ship --in-release "$@"
)
# missing_of <the command's output>: `<instance> <why>`, one missing world a line. named: the worlds the operator let go
# missing, in $ETC/support-missing (one instance a line, # a comment). but <these> <those>: the lines of <these> whose
# first word is no first word of <those>.
missing_of() { sed -n 's/^missing \([0-9A-Za-z._-]\{1,\}\): /\1 /p' <<< "$1" | sort -u; }
named() { sed 's/#.*//; s/[[:space:]]//g; /^$/d' "$ETC/support-missing" 2> /dev/null | sort -u || true; }
but() { awk 'NR == FNR { those[$1] = 1; next } NF && !($1 in those)' <(echo "$2") <(echo "$1"); }
# support_ship <rel> [instance...]: every world's support (these worlds', when any is named) to the bucket where none lies
# yet. It never stops a release: whether the templates may be replaced is supported()'s to say, by asking the bucket.
# A copy there that does not fit or does not open is replaced and the old one kept: how many is said here, and which
# and where goes to $ETC/support-replaced.txt, a line each, for good.
support_ship() {
  local s=0 why out rel=$1 only=() w
  shift
  for w; do only+=(--world "$w"); done
  if why=$(no_support "$rel"); then echo "support: not shipped: $why"; return 0; fi
  out=$(support_ops "$rel" ${only[@]+"${only[@]}"} 2> /dev/null) || s=$?
  why=$(grep '^replaced ' <<< "$out" || true)
  if [ -n "$why" ]; then
    (umask 077; sed "s/^/$(date -u +%Y-%m-%dT%H:%M:%SZ) /" <<< "$why" >> "$ETC/support-replaced.txt") || true
    echo "support: $(wc -l <<< "$why" | tr -d ' ') in the bucket did not fit or did not open: replaced, the old copies kept (support-replaced.txt names them)"
  fi
  if [ "$s" = 0 ]; then echo "support: shipped for every world that had none in the bucket"
  elif [ "$s" = 1 ] && [ -n "$(missing_of "$out")" ] && [ -z "$(but "$(missing_of "$out")" "$(named)")" ]; then
    echo "support: shipped for every world that had none in the bucket, but those named in support-missing"
  else echo "warn: release.support-ship: ops support-ship exited $s: placement asks the bucket before it replaces a template"; fi
}
# supported <rel> [instance...]: whether every world's (or these worlds') support is in the bucket, so the templates may be replaced; else 1, with the
# reason in WAITS. A world that has nothing to ship (its folder broken or gone) would hold every release: the operator
# names it in $ETC/support-missing (one instance a line, # a comment), and only the worlds named there may be missing.
WAITS=
supported() {
  local out s=0 why note=$ETC/support-check.txt named missing left known stale unread rel=$1 only=() w
  shift
  for w; do only+=(--world "$w"); done
  if why=$(no_support "$rel"); then echo "support: not asked: $why"; return 0; fi
  out=$(support_ops "$rel" --check ${only[@]+"${only[@]}"} 2> /dev/null) || s=$?
  # one world a line, by name and why; for the operator, on the machine only
  missing=$(missing_of "$out") named=$(named)
  left=$(but "$missing" "$named")
  known=$(but "$missing" "$left")
  stale=
  # asked for some worlds only, it says nothing of the others: neither of a name to take out nor for the note
  if [ ${#only[@]} = 0 ]; then stale=$(but "$named" "$missing"); rm -f "$note"; fi
  (
    umask 077
    { grep -E '^(missing|unread)' <<< "$out" || true
      if [ "$s" = 0 ] || [ "$s" = 1 ]; then sed -n 's/..*/not missing any more, take it out of support-missing: &/p' <<< "$stale"; fi
    } > "$note.new"
    if [ -s "$note.new" ]; then mv -f "$note.new" "$note"; else rm -f "$note.new"; fi
  ) || true
  # a `missing` line this cannot read names a world it would otherwise leave out
  unread=$(($(grep -c '^missing' <<< "$out" || true) - $(grep -cE '^missing [0-9A-Za-z._-]+: ' <<< "$out" || true)))
  if [ "$unread" != 0 ] || { [ "$s" != 0 ] && { [ "$s" != 1 ] || [ -z "$missing" ]; }; }; then
    s="exited $s"
    [ "$unread" = 0 ] || s+="; $unread of its lines not understood"
    ! grep -q '^unread ' <<< "$out" || s+="; $(grep -c '^unread ' <<< "$out") not read, named in support-check.txt"
    WAITS="the bucket could not be asked which worlds have their support (ops support-ship --check $s)"
    return 1
  fi
  [ -z "$stale" ] || echo "warn: release.support-missing: $(wc -l <<< "$stale" | tr -d ' ') named in support-missing not missing any more: take them out (support-check.txt names them)"
  if [ -n "$left" ]; then
    WAITS="no support in the bucket for $(reasons "$left"), named in support-check.txt (one with nothing to ship: name it in support-missing)"
    return 1
  fi
  if [ -n "$known" ]; then echo "warn: release.support-missing: going on without $(reasons "$known"), each named in support-missing"
  elif [ ${#only[@]} != 0 ]; then echo "support: every world made since has a support in the bucket that fits it"
  else echo "support: every world has a support in the bucket that fits it"; fi
}
# supports_ahead <rel>: for `placement check`, whether a run would wait for a world's support. It only asks the bucket. What
# is not there the run ships itself; a copy that does not fit it replaces where the world stands still, and a world that
# runs ships its own when it starts on this release. Which would hold it: $ETC/support-ahead.txt.
supports_ahead() {
  local out s=0 left note=$ETC/support-ahead.txt would="and new worlds would be made as before"
  if no_support "$1" > /dev/null; then return 0; fi
  rm -f "$note"
  out=$(support_ops "$1" --check 2> /dev/null) || s=$?
  # as `supported` takes it: a `missing` line it cannot read is no answer
  if grep '^missing' <<< "$out" | grep -qvE '^missing [0-9A-Za-z._-]+: ' || { [ "$s" != 0 ] && { [ "$s" != 1 ] || [ -z "$(missing_of "$out")" ]; }; }; then
    echo "warn: release.placement-waits: a run now would wait, $would: the bucket could not be asked which worlds have their support (ops support-ship --check exited $s)"
    return 0
  fi
  left=$(but "$(missing_of "$out" | awk '{ why = $0; sub(/^[^ ]* /, "", why) }
    why ~ /^not in the bucket:/ { next }
    why ~ /^there but does not fit:/ && (why ~ /; running[;)]/ || (why ~ /; (archived|asleep|held|stopped)[;)]/ && why !~ /; not replaced, for /)) { next }
    { print }')" "$(named)")
  if [ -z "$left" ]; then echo "placement: a run would wait for no world's support"; return 0; fi
  (umask 077; echo "$left" > "$note.new" && mv -f "$note.new" "$note") || true
  echo "warn: release.placement-waits: a run now would wait, $would: a release cannot ship the support of $(reasons "$left"), named in support-ahead.txt (mend it, or name it in support-missing)"
}
# reasons <`<instance> <why>` lines>: how many worlds and why, never which: `3 worlds (2 not in the bucket, 1 there but
# does not fit)`. The command's why begins with one of its fixed ones and goes on about the world, which is left out
# here; one that begins otherwise is `other`.
reasons() {
  awk '{ n++; w = $0; sub(/^[^ ]* /, "", w)
      if (match(w, /^(not in the bucket|there but does not fit|nothing left to ship|could not be judged)(:|$)/)) { w = substr(w, 1, RLENGTH); sub(/:$/, "", w) } else w = "other"
      if (!(w in c)) order[++k] = w; c[w]++ }
    END { for (i = 1; i <= k; i++) { if (i > 1) t = t ", "; t = t c[order[i]] " " order[i] }
      s = "s"; if (n == 1) s = ""; printf "%d world%s (%s)", n, s, t }' <<< "$1"
}

# The body catalogue (souls/bodies/1) a release's page carries (bodies.ts) is the one every world admits: a Soul's
# `wear` is refused by a world without it, and a page whose binding names none draws every body as a default person.
# ADMITS <old> <new>: exits 0 when <new> is a catalogue that admits every body <old> does (or <old> is none).
ADMITS='const fs = require("fs"), cat = (f) => { try { const c = JSON.parse(fs.readFileSync(f, "utf8")); return c && c.format === "souls/bodies/1" && Array.isArray(c.bodies) ? new Set(c.bodies.map((b) => b && b.hash)) : null; } catch { return null; } };
const [o, n] = process.argv.slice(1).map(cat); process.exit(n && (!o || [...o].every((h) => n.has(h))) ? 0 : 1);'
# BIND <binding> <dir>: bodiesDir <dir> on each world of the binding that names no catalogue (bodiesDir or v2Bodies).
BIND='const fs = require("fs"), [file, dir] = process.argv.slice(1), b = JSON.parse(fs.readFileSync(file, "utf8"));
const list = Array.isArray(b.worlds) ? b.worlds : [b], set = list.filter((w) => w && typeof w === "object" && !w.bodiesDir && !w.v2Bodies);
for (const w of set) w.bodiesDir = dir;
if (set.length) { const st = fs.statSync(file), tmp = `${file}.bodies.new`; fs.writeFileSync(tmp, JSON.stringify(b, null, 2) + "\n", { mode: st.mode & 0o777 });
  if (process.getuid() === 0) fs.chownSync(tmp, st.uid, st.gid); fs.renameSync(tmp, file); }
console.log(`bodies: the binding serves ${dir} for ${set.length || "no other"} world${set.length > 1 ? "s" : ""}; ${list.length - set.length} already named a catalogue`);'

bodies_worlds() {
  local tarball=$1 tmp new f w
  shift
  # shellcheck disable=SC2046 # a world's name is one word
  if [ $# -eq 0 ]; then set -- $(worlds); fi
  tmp=$(mktemp -d)
  tar -xf "$tarball" -C "$tmp" ./assets/bodies/bodies.json 2> /dev/null || tar -xf "$tarball" -C "$tmp" assets/bodies/bodies.json 2> /dev/null || true
  new=$tmp/assets/bodies/bodies.json
  if ! node -e "$ADMITS" "$new" "$new"; then
    rm -rf "$tmp"
    echo "bodies: this release's page carries no body catalogue; every world keeps its own"
    return 0
  fi
  for w in "$@"; do
    f=$WORLDS_ROOT/worlds/$w
    if grep -q '"fork" *: *true' "$f/world.json" 2> /dev/null; then
      echo "bodies: $w keeps its own catalogue (a fork's boot pins it)"
    elif [ -f "$f/bodies.json" ] && cmp -s "$new" "$f/bodies.json"; then
      echo "bodies: $w has this release's catalogue"
    elif [ -f "$f/bodies.json" ] && ! node -e "$ADMITS" "$f/bodies.json" "$new"; then
      echo "bodies: $w keeps its own catalogue (this release's does not admit every body it does)"
    else
      install -m 644 "$new" "$f/.bodies.json.new"
      if [ "$(id -u)" = 0 ]; then chown --reference="$f/world.json" "$f/.bodies.json.new"; fi
      mv "$f/.bodies.json.new" "$f/bodies.json"
      echo "bodies: $w gets this release's catalogue (read when its deploy restarts it)"
    fi
  done
  rm -rf "$tmp"
}

# One world's `worldd entries <plan|stage> [<its option>]`, by this release's worldd on this release's kinds; its status
# (3: refused).
# A stage writes <world>/entries.next only; the world's deploy swaps it in (or a stage that finds nothing removes it).
entries_world() {
  local act=$1 rel=$2 w=$3 more=${4:-} f=$WORLDS_ROOT/worlds/$3 bin out s=0 within
  bin=$WORLDS_ROOT/builds/$(artifact "$rel/manifest.json" worldd)/worldd
  if [ ! -d "$f/entries" ] || [ ! -d "$rel/reseed/kinds" ]; then
    [ "$act" != stage ] || [ -e "$f/entries.swapping" ] || rm -rf "$f/entries.next"
    if [ ! -d "$f/entries" ]; then echo "entries: $w: kept: no entries"; else echo "entries: $w: kept: this release carries no kinds (staged by an older release-v2)"; fi
    return 0
  fi
  # it reads the whole world from its disk (9 s for Eden's): one that does not come back is stopped, having staged nothing
  if command -v timeout > /dev/null; then within=(timeout -k 5 "$ENTRIES_WITHIN_S"); else within=(env); fi
  out=$("${within[@]}" "$bin" entries "$act" --dir "$f" --kinds "$rel/reseed/kinds" ${more:+"$more"} 2>&1) || s=$?
  # the build's own lines (its rides, punts, stand points and header) are the world's start's to print, not this
  grep -E '^(entries|kept|refused|worldd entries)' <<< "$out" || true
  case $s in
    0 | 3) ;;
    124 | 137) echo "entries: $w: not upgraded: worldd entries $act stopped (exit $s; it has $ENTRIES_WITHIN_S s)" ;;
    *) echo "entries: $w: not upgraded: worldd entries $act exited $s" ;;
  esac
  return "$s"
}

# entries plan|stage <sha> [<world>...]: entries_world for each world; a refused or failed world never stops the rest.
library() {
  local act=${1:-} sha=${2:-} rel w
  { [ "$act" = plan ] || [ "$act" = stage ]; } && [[ $sha =~ ^[0-9a-f]{40}$ ]] || die "entries plan|stage <sha> [<world>...]"
  rel=$DATA/releases/$sha
  [ -f "$rel/manifest.json" ] || refuse "release.not-staged: $sha"
  shift 2
  # shellcheck disable=SC2046 # a world's name is one word
  if [ $# -eq 0 ]; then set -- $(worlds); fi
  for w in "$@"; do entries_world "$act" "$rel" "$w" || true; done
}

bodies_binding() {
  local file=${SOULS_CUTOVER_BINDING:-$ETC/cutover-binding.json} dir=$LIB/web/assets/bodies
  if [ ! -f "$file" ]; then
    echo "bodies: no cutover binding at $file"
  elif [ ! -f "$dir/bodies.json" ]; then
    echo "bodies: no catalogue at $dir; the binding is unchanged"
  else
    node -e "$BIND" "$file" "$dir" || echo "bodies: the binding at $file could not be read; it is unchanged"
  fi
}

# #6530: the stream CDN every world's page reads its live stream from (apps/web stream-cdn.ts accepts only this one).
STREAM_CDN=https://stream.soul.game
# STREAM_DEFAULT <binding> <origin>: the binding's top-level streamOriginDefault set to <origin> when it has none (a
# `false` there is the owner's off and stays); the file replaced whole, keeping its mode and owner.
STREAM_DEFAULT='const fs = require("fs"), [file, origin] = process.argv.slice(1), b = JSON.parse(fs.readFileSync(file, "utf8"));
if (!b || typeof b !== "object" || Array.isArray(b)) throw Error("not a binding");
if (b.streamOriginDefault === false) { console.log("stream: the binding keeps every world on its own origin (streamOriginDefault false: the owner switched it off)"); process.exit(0); }
if (b.streamOriginDefault !== undefined) { console.log(`stream: every world already reads its stream from ${b.streamOriginDefault}`); process.exit(0); }
b.streamOriginDefault = origin;
const st = fs.statSync(file), tmp = `${file}.stream.new`; fs.writeFileSync(tmp, JSON.stringify(b, null, 2) + "\n", { mode: st.mode & 0o777 });
if (process.getuid() === 0) fs.chownSync(tmp, st.uid, st.gid); fs.renameSync(tmp, file);
console.log(`stream: every world now reads its stream from ${origin}, but one switched off by name`);'

stream_binding() {
  local file=${SOULS_CUTOVER_BINDING:-$ETC/cutover-binding.json}
  if [ ! -f "$file" ]; then
    echo "stream: no cutover binding at $file"
  else
    node -e "$STREAM_DEFAULT" "$file" "$STREAM_CDN" || echo "stream: the binding at $file could not be read; it is unchanged"
  fi
}

# The tool in its folder (install.sh appearance: the repository's layout, run by Node's type stripping).
APPEARANCE_TOOL=tools/world-launcher/canonical-appearance.mjs
appearance_binding() {
  local sha=${1:-} rel file=${SOULS_CUTOVER_BINDING:-$ETC/cutover-binding.json}
  [[ $sha =~ ^[0-9a-f]{40}$ ]] || die "appearance binding <sha>"
  rel=$DATA/releases/$sha
  if [ ! -f "$file" ]; then
    echo "appearance: no cutover binding at $file"
  elif [ ! -f "$rel/ops/appearance/$APPEARANCE_TOOL" ]; then
    echo "appearance: release ${sha:0:12} carries no $APPEARANCE_TOOL; the binding is unchanged"
  else
    node "$rel/ops/appearance/$APPEARANCE_TOOL" bind --binding "$file" --worlds "$WORLDS_ROOT/worlds" --out "$DATA/appearance" \
      || echo "appearance: the binding at $file could not be read; it is unchanged"
  fi
}

# The owner's messages (R13): every world's gateway reads them from the directory with the install's mailbox key
# (gatewayd --mailbox <directory> --mailbox-key <key>; directoryd --mailbox-key <key>). Without them a message sent
# from a Soul's card is refused `no-mailbox`. MAILBOX_CFG <etc> plan|apply [<uid> <gid>]: the key made once (0600, the
# services' user), `--mailbox-key` added to directory.args and both flags to each gateway-<world>.env, when missing;
# a flag already there is left as it is. One line per change (`would …` in a plan), then `changed:` and what changed:
# `directory` and the worlds whose gateway file changed. Nothing when there is no directory.args (no directory here).
MAILBOX_CFG='const fs = require("fs"), crypto = require("crypto"), path = require("path");
const [etc, mode, uid, gid] = process.argv.slice(1), apply = mode === "apply", key = path.join(etc, "mailbox.key"), changed = [];
const say = (what) => console.log(`mailbox: ${apply ? "" : "would "}${what}`);
const args = path.join(etc, "directory.args");
if (!fs.existsSync(args)) { console.log(`mailbox: no directory here (${args}); nothing to set`); console.log("changed:"); process.exit(0); }
const words = (v) => v.replace(/^(["\x27])(.*)\1$/, "$2").split(/\s+/).filter(Boolean);
const flag = (v, f) => { const w = words(v), i = w.indexOf(f); return i < 0 ? null : (w[i + 1] ?? ""); };
const add = (v, more) => { const q = /^(["\x27]).*\1$/.test(v) ? v[0] : ""; const inner = q ? v.slice(1, -1) : v; return q + (inner.trimEnd() + " " + more).trim() + q; };
// edit <file> <NAME> <fn(value) -> new value | null>: the line NAME=…, rewritten in place (same mode and owner)
const edit = (file, name, fn) => {
  const text = fs.readFileSync(file, "utf8"), re = new RegExp(`^(\\s*(?:export\\s+)?${name}=)(.*)$`, "m"), m = text.match(re);
  if (!m) { console.log(`mailbox: ${file} has no ${name} line; left as it is`); return false; }
  const next = fn(m[2]);
  if (next === null) return false;
  if (apply) {
    const st = fs.statSync(file), tmp = `${file}.mailbox.new`;
    fs.writeFileSync(tmp, text.replace(re, (_, k) => k + next), { mode: st.mode & 0o777 });
    if (process.getuid() === 0) fs.chownSync(tmp, st.uid, st.gid);
    fs.renameSync(tmp, file);
  }
  return true;
};
if (!fs.existsSync(key)) {
  say(`make ${key} (a new key, 0600)`);
  if (apply) {
    fs.writeFileSync(key, crypto.randomBytes(32).toString("hex"), { mode: 0o600, flag: "wx" });
    if (process.getuid() === 0 && uid) fs.chownSync(key, Number(uid), Number(gid));
  }
  changed.push("key");
}
const listen = flag(fs.readFileSync(args, "utf8").match(/^\s*(?:export\s+)?DIRECTORYD_ARGS=(.*)$/m)?.[1] ?? "", "--listen") || "127.0.0.1:7310";
if (edit(args, "DIRECTORYD_ARGS", (v) => flag(v, "--mailbox-key") !== null ? null : add(v, `--mailbox-key ${key}`))) {
  say(`add --mailbox-key ${key} to ${args}`); changed.push("directory");
}
for (const f of fs.readdirSync(etc).filter((f) => /^gateway-.+\.env$/.test(f)).sort()) {
  const file = path.join(etc, f), world = f.slice(8, -4);
  let more = "";
  if (edit(file, "GATEWAYD_ARGS", (v) => {
    more = [flag(v, "--mailbox") === null ? `--mailbox ${listen}` : "", flag(v, "--mailbox-key") === null ? `--mailbox-key ${key}` : ""].filter(Boolean).join(" ");
    return more ? add(v, more) : null;
  })) { say(`add ${more} to ${file}`); changed.push(world); }
}
if (!changed.length) console.log("mailbox: the key, the directory and every gateway already have it");
console.log(`changed: ${changed.join(" ")}`);'
# MAILBOX_PROBE <etc>: through each world's gateway (its gateway-<world>.env: --listen, --view-key), as an owner's page
# sends: a view token for a grant nobody holds (minted with the install's view key, two minutes), then `put` one
# message for it. `accepted` is the directory's id for it: the gateway has its mailbox and the directory took its key.
# Nothing reads the message (no client signs in for that grant, no page holds it), and one to a Soul waits until it is
# answered, 20 at most (#2753). So `clear` closes it at the directory, with the gateway's own --mailbox and
# --mailbox-key, as a Soul's answer is closed; before each send too, for what a check stopped on the way left. The grant
# is a Soul's and always the same one: a gateway whose world has a creator refuses any other creator's, and the next
# check finds what this one left. Exits 1 unless every gateway accepted and every message is closed again.
# MAILBOX_PROBE <etc> [<world> ...]: the worlds named after <etc> were stopped on purpose (worldd disabled): their
# gateways are not asked, as the move leaves them stopped.
MAILBOX_PROBE='const fs = require("fs"), crypto = require("crypto"), http = require("http"), path = require("path");
const etc = process.argv[1], off = new Map(process.argv.slice(2).flatMap((w, i, a) => (i % 2 ? [] : [[w, a[i + 1]]]))), GRANT = `soul-${"f".repeat(32)}-0`;
const files = fs.readdirSync(etc).filter((f) => /^gateway-.+\.env$/.test(f)).sort();
const flag = (v, f) => { const w = v.replace(/^(["\x27])(.*)\1$/, "$2").split(/\s+/), i = w.indexOf(f); return i < 0 ? null : w[i + 1]; };
const cborText = (s) => { const b = Buffer.from(s); const h = b.length < 24 ? [0x60 + b.length] : b.length < 256 ? [0x78, b.length] : [0x79, b.length >> 8, b.length & 255]; return Buffer.concat([Buffer.from(h), b]); };
const probe = (world, listen, viewKey) => new Promise((done) => {
  const expires = Math.floor(Date.now() / 1000) + 120, body = `view.${expires}.${GRANT}`;
  const token = `${body}.${crypto.createHmac("sha256", Buffer.from(fs.readFileSync(viewKey, "utf8").trim(), "hex")).update(body).digest("hex")}`;
  const ws = new WebSocket(`ws://${listen}/v2/ws`); ws.binaryType = "arraybuffer";
  let step = 0, over = false;
  const end = (what) => { if (over) return; over = true; clearTimeout(t); try { ws.close(); } catch {} done(what); };
  const t = setTimeout(() => end("no-answer"), 10_000);
  ws.onopen = () => ws.send(Buffer.from([0xa2, 0x01, 0x02, 0x02, 0x40]));
  ws.onerror = () => end("not-reachable");
  ws.onmessage = (ev) => {
    if (typeof ev.data === "string") {
      if (!ev.data.startsWith("{\"sent\"")) return;
      const s = JSON.parse(ev.data).sent ?? {};
      return end(s.id ? `accepted ${s.id}` : `refused ${s.refused}`);
    }
    const text = Buffer.from(ev.data).toString("latin1");
    if (step === 0) { step = 1; return ws.send(Buffer.concat([Buffer.from([0xa1, 0x01]), cborText(token)])); }
    if (step === 1 && text.includes("view.started")) { step = 2; return ws.send(`put ${GRANT}\nrelease check: a message for nobody`); }
    if (step === 1 && text.includes("refused")) return end("refused view-token");
  };
});
// The body of the 200 the directory at <at> answers, else null.
const ask = (at, key, method, where, soul, body) => new Promise((done) => {
  const headers = { authorization: `Bearer ${key}`, "content-length": Buffer.byteLength(body), ...(soul && { "souls-soul": soul }) };
  const r = http.request(`http://${at}${where}`, { method, headers, agent: false, timeout: 5_000 }, (a) => {
    let text = "";
    a.setEncoding("utf8").on("data", (d) => { text += d; }).on("end", () => done(a.statusCode === 200 ? text : null));
    a.on("error", () => done(null)).on("close", () => done(null));
  });
  r.on("timeout", () => r.destroy()).on("error", () => done(null)).end(body);
});
// Closes every open message of GRANT and of nobody else; false when the directory did not answer. Prints nothing of them:
// a directory from before #2753 tells all open messages, whoever is named.
const clear = async (at, keyFile) => {
  let key = "";
  try { key = fs.readFileSync(keyFile, "utf8").trim(); } catch { return false; }
  const open = await ask(at, key, "GET", "/v1/mailbox/open", "", GRANT);
  for (const line of (open ?? "").split("\n")) {
    const [soul, id] = line.split(" "), body = JSON.stringify({ close: { id, state: "failed", outcome: "taken-back" } });
    if (soul === GRANT && await ask(at, key, "POST", "/v1/mailbox/close", GRANT, body) === null) return false;
  }
  return open !== null;
};
(async () => {
  let bad = 0, asked = 0;
  if (!files.length) console.log("mailbox: no gateway here to check");
  for (const f of files) {
    const world = f.slice(8, -4), v = fs.readFileSync(path.join(etc, f), "utf8").match(/^\s*(?:export\s+)?GATEWAYD_ARGS=(.*)$/m)?.[1] ?? "";
    if (off.has(world)) { console.log(`mailbox: ${world}: not asked, ${off.get(world)}`); continue; }
    asked++;
    const listen = flag(v, "--listen"), viewKey = flag(v, "--view-key");
    const at = flag(v, "--mailbox"), key = flag(v, "--mailbox-key"), clean = async () => Boolean(at && key) && clear(at, key);
    await clean();
    const got = !listen ? "refused no-listen" : !viewKey ? "refused no-view-key" : await probe(world, listen, viewKey);
    const closed = await clean();
    if (got.startsWith("accepted") && !closed) { bad++; console.log(`mailbox: ${world}: the message of this check could not be closed again`); }
    if (!got.startsWith("accepted")) bad++;
    console.log(`mailbox: ${world}: an owner send ${got.startsWith("accepted") ? `is ${got}` : `was not accepted (${got})`}`);
  }
  // #6586: gateways here and none asked is no check at all
  if (files.length && !asked) { console.log("mailbox: no gateway was asked: every world here was set aside"); bad++; }
  process.exit(bad ? 1 : 0);
})();'

# mailbox plan|apply|check: MAILBOX_CFG's plan or change (apply prints `changed:` last), or MAILBOX_PROBE's check.
mailbox() {
  local u='' g=''
  case ${1:-} in
    plan) node -e "$MAILBOX_CFG" "$ETC" plan ;;
    apply)
      if id "${RELEASE_ACCOUNT:-souls}" > /dev/null 2>&1; then
        u=$(id -u "${RELEASE_ACCOUNT:-souls}") g=$(id -g "${RELEASE_ACCOUNT:-souls}")
      fi
      node -e "$MAILBOX_CFG" "$ETC" apply "$u" "$g"
      ;;
    check)
      local f w off=()
      for f in "$ETC"/gateway-*.env; do
        [ -e "$f" ] || continue
        w=${f##*/gateway-}
        w=${w%.env}
        if archiving "$w"; then off+=("$w" "its archive fence is set (archived, or being archived)")
        elif [ -n "${LEFT:-}" ] && [ -f "$LEFT/$w" ]; then off+=("$w" "$(cat "$LEFT/$w")")
        elif stopped "$w"; then off+=("$w" "stopped on purpose (worldd@$w is disabled)")
        elif asleep "$w" && [ "$w" != "${RELEASE_CANARY:-}" ]; then off+=("$w" "asleep (#6586): the release asks an awake world"); fi
      done
      node -e "$MAILBOX_PROBE" "$ETC" ${off[@]+"${off[@]}"}
      ;;
    *) die "mailbox plan|apply|check" ;;
  esac
}

# Words kept for an away Soul (#6535): a world's gateway keeps the words said to a Soul whose owner's agent is closed
# (gatewayd --inbox-dir <dir>; 0600 files in a 0700 folder it makes) until that agent reads them. INBOX_CFG <etc>
# plan|apply: `--inbox-dir <the folder of its --tokens>/inbox` added at the end of each gateway-<world>.env that has no
# --inbox-dir (place-world.sh writes it last, so a placed world's file then reads as one it places); a file that has
# one is left as it is. One line per change (`would …` in a plan), then `changed:` and the worlds whose file changed.
INBOX_CFG='const fs = require("fs"), path = require("path");
const [etc, mode] = process.argv.slice(1), apply = mode === "apply", changed = [];
const flag = (v, f) => { const w = v.replace(/^(["\x27])(.*)\1$/, "$2").split(/\s+/).filter(Boolean), i = w.indexOf(f); return i < 0 ? null : (w[i + 1] ?? ""); };
const add = (v, more) => { const q = /^(["\x27]).*\1$/.test(v) ? v[0] : ""; const inner = q ? v.slice(1, -1) : v; return q + (inner.trimEnd() + " " + more).trim() + q; };
const files = fs.existsSync(etc) ? fs.readdirSync(etc).filter((f) => /^gateway-.+\.env$/.test(f)).sort() : [];
for (const f of files) {
  const file = path.join(etc, f), world = f.slice(8, -4), text = fs.readFileSync(file, "utf8");
  const re = /^(\s*(?:export\s+)?GATEWAYD_ARGS=)(.*)$/m, m = text.match(re);
  if (!m) { console.log(`inbox: ${file} has no GATEWAYD_ARGS line; left as it is`); continue; }
  if (flag(m[2], "--inbox-dir") !== null) continue;
  const tokens = flag(m[2], "--tokens");
  if (!tokens) { console.log(`inbox: ${file} has no --tokens; left as it is`); continue; }
  const more = `--inbox-dir ${path.join(path.dirname(tokens), "inbox")}`;
  console.log(`inbox: ${apply ? "" : "would "}add ${more} to ${file}`);
  if (apply) {
    const st = fs.statSync(file), tmp = `${file}.inbox.new`;
    fs.writeFileSync(tmp, text.replace(re, (_, k) => k + add(m[2], more)), { mode: st.mode & 0o777 });
    if (process.getuid() === 0) fs.chownSync(tmp, st.uid, st.gid);
    fs.renameSync(tmp, file);
  }
  changed.push(world);
}
if (!files.length) console.log("inbox: no gateway here");
else if (!changed.length) console.log("inbox: every gateway already has --inbox-dir");
console.log(`changed: ${changed.join(" ")}`);'

# inbox plan|apply: INBOX_CFG's plan or change (apply prints `changed:` last).
inbox() {
  case ${1:-} in
    plan | apply) node -e "$INBOX_CFG" "$ETC" "$1" ;;
    *) die "inbox plan|apply" ;;
  esac
}

bodies() {
  case ${1:-} in
    worlds) shift && [ $# -ge 1 ] || die "bodies worlds <page.tar> [<world>...]"; bodies_worlds "$@" ;;
    binding) bodies_binding ;;
    *) die "bodies worlds <page.tar> [<world>...] | bodies binding" ;;
  esac
}

appearance() {
  case ${1:-} in
    binding) shift && appearance_binding "$@" ;;
    *) die "appearance binding <sha>" ;;
  esac
}

stream() {
  case ${1:-} in
    binding) stream_binding ;;
    *) die "stream binding" ;;
  esac
}

# The Eden alias (#6199): the world-authority map's `aliases.<alias>` naming Eden, which register-world --alias writes
# once and then refuses to change (`authority-conflict`). EDEN_ALIAS <map> <eden> <alias> plan|apply prints one line,
# `eden-alias: <case>: …`, and a plan changes nothing: `created` (none was there), `unchanged` (it names Eden),
# `replaced` (stale: it named Eden by its placed instance or another alias of Eden, or nothing the map holds, which the
# directory reads as world-authority-invalid). It refuses (exit 3, the map unchanged) `held` (it names another world, or
# is a world's own name or instance), `no-eden` (Eden is not in the map: register-world puts it there), `invalid` and
# `io` (the write failed; its temporary file is removed).
# The directory reads the map on each request, so nothing restarts; the file is replaced whole, keeping its mode and owner.
EDEN_ALIAS='const fs = require("fs");
const [file, eden, alias, act] = process.argv.slice(1), apply = act === "apply";
const say = (what) => console.log(`eden-alias: ${what}`);
const no = (name, why) => { say(`${name}: ${why}; the map is unchanged`); process.exit(3); };
let map;
try { map = JSON.parse(fs.readFileSync(file, "utf8")); } catch (e) { no("invalid", `${file}: ${e.message}`); }
const isMap = (v) => typeof v === "object" && v !== null && !Array.isArray(v);
if (!isMap(map) || map.format !== "souls/world-authority/1" || !isMap(map.worlds)) no("invalid", `${file} is not souls/world-authority/1`);
if (map.aliases !== undefined && !isMap(map.aliases)) no("invalid", "its aliases are not a map");
if (!isMap(map.worlds[eden]) || !map.worlds[eden].instance) no("no-eden", `${eden} is not in the map (register-world puts it there)`);
if (!/^[a-z0-9-]{1,80}$/.test(alias) || alias === eden) no("invalid", `${alias} cannot be an alias of ${eden}`);
// The world a key names: by its own name or placed instance, or through another alias.
const named = (key) => Object.keys(map.worlds).find((n) => n === key || map.worlds[n]?.instance === key);
const world = (key) => named(key) ?? (typeof map.aliases?.[key] === "string" ? named(map.aliases[key]) : undefined);
const own = named(alias);
if (own !== undefined) no("held", own === alias ? `${alias} is the world ${own}` : `${alias} is the instance of the world ${own}`);
const was = map.aliases?.[alias], held = typeof was === "string" ? world(was) : undefined;
if (was === eden) { say(`unchanged: ${alias} -> ${eden}`); process.exit(0); }
if (held !== undefined && held !== eden) no("held", `${alias} -> ${was}, the world ${held}`);
const how = was === undefined ? "created" : "replaced";
const why = was === undefined ? "" : ` (was ${JSON.stringify(was)}: ${held === eden ? `${eden} by another key` : "nothing the map holds"})`;
if (!apply) { say(`would be ${how}: ${alias} -> ${eden}${why}`); process.exit(0); }
map.aliases = { ...(map.aliases ?? {}), [alias]: eden };
const st = fs.statSync(file), tmp = `${file}.eden-alias.new`;
try {
  fs.writeFileSync(tmp, JSON.stringify(map) + "\n", { mode: st.mode & 0o7777 });
  fs.chmodSync(tmp, st.mode & 0o7777);
  const t = fs.statSync(tmp);
  if (t.uid !== st.uid || t.gid !== st.gid) fs.chownSync(tmp, st.uid, st.gid);
  fs.renameSync(tmp, file);
} catch (e) { fs.rmSync(tmp, { force: true }); no("io", `${file}: ${e.message}`); }
say(`${how}: ${alias} -> ${eden}${why}`);'

# eden-alias plan|apply: EDEN_ALIAS on the map the directory reads (DIRECTORYD_AUTHORITY_MAP in directory.env, else
# $ETC/placement-data/authority.json), Eden the world SLUG names in $ETC/cutover.env (else eden), the alias
# RELEASE_EDEN_ALIAS (else eden-2026, the cut-over's). No map here: nothing to set.
eden_alias() {
  local act=${1:-} map eden
  case $act in plan | apply) ;; *) die "eden-alias plan|apply" ;; esac
  # `|| true`: under pipefail a missing directory.env or cutover.env would end the caller here, silently
  map=${DIRECTORYD_AUTHORITY_MAP:-$(sed -n 's/^\(export \)\{0,1\}DIRECTORYD_AUTHORITY_MAP="\{0,1\}\([^"]*\)"\{0,1\}$/\2/p' "$ETC/directory.env" 2> /dev/null | tail -1 || true)}
  map=${map:-$ETC/placement-data/authority.json}
  [ -f "$map" ] || { echo "eden-alias: no world-authority map here ($map): nothing to set"; return 0; }
  eden=$(sed -n 's/^SLUG="\{0,1\}\([^"]*\)"\{0,1\}$/\1/p' "$ETC/cutover.env" 2> /dev/null | tail -1 || true)
  node -e "$EDEN_ALIAS" "$map" "${eden:-eden}" "${RELEASE_EDEN_ALIAS:-eden-2026}" "$act"
}

move() {
  local sha=$1 canary=${2:-} rel=$DATA/releases/$1 worldd gw page client w order=() all kept=() leave slept
  [ -f "$rel/manifest.json" ] || refuse "release.not-staged: $sha"
  worldd=$(artifact "$rel/manifest.json" worldd) gw=$(artifact "$rel/manifest.json" gatewayd)
  page=$(artifact "$rel/manifest.json" page.tar) client=$(artifact "$rel/manifest.json" client.tar)
  all=$(worlds)
  for w in $(every_world); do ! stopped "$w" || echo "move: $w $(why_stopped "$w")"; done
  [ -n "$all" ] || refuse "release.no-worlds: nothing under $WORLDS_ROOT/worlds"
  # #7527: a world not serving now is left as it is; one this release already moved is not asked again
  LEFT=$rel/left
  rm -rf "$LEFT"
  mkdir -p "$LEFT"
  local serving_now="" loop
  # the directory's store, for the archive rows below and deploy's pins
  directory_env
  RELEASE_DEPLOY=$rel/bin/deploy
  while IFS= read -r w; do
    if [ -f "$rel/moved/$w" ]; then serving_now+="$w"$'\n'
    elif archived_row "$w"; then echo "$ARCHIVED_ROW_LEFT" > "$LEFT/$w"; echo "move: $w $ARCHIVED_ROW_LEFT"
    elif loop=$(looping "$w"); then
      echo "left as it is: restarting in a loop ($loop), so a deploy could not prove the build" > "$LEFT/$w"
      echo "move: $w $(cat "$LEFT/$w")"
    elif asleep "$w"; then serving_now+="$w"$'\n'; echo "move: $w is asleep: it is moved asleep unless it is the canary"
    elif serving "$w"; then serving_now+="$w"$'\n'
    else echo "$NOT_SERVING" > "$LEFT/$w"; echo "move: $w $NOT_SERVING"; fi
  done <<< "$all"
  all=${serving_now%$'\n'}
  [ -n "$all" ] || refuse "release.no-worlds: no world serves before the move"
  # @eden: Eden's world (the cut-over's, $ETC/cutover.env), the canary of a release that reseeded it (0.133 R13)
  if [ "$canary" = @eden ]; then
    canary=$(sed -n 's/^WORLD="\{0,1\}\([^"]*\)"\{0,1\}$/\1/p' "$ETC/cutover.env" 2> /dev/null)
    [ -n "$canary" ] || refuse "release.no-such-world: no Eden world in $ETC/cutover.env"
  fi
  # with none named, the first awake world: a sleeping canary is woken to be watched
  if [ -z "$canary" ]; then
    for w in $all; do asleep "$w" || { canary=$w; break; }; done
  fi
  canary=${canary:-$(head -1 <<< "$all")}
  # the mailbox check asks the canary even asleep: it is the one world a release may wake (#6586)
  RELEASE_CANARY=$canary
  [ ! -f "$LEFT/$canary" ] || refuse "release.canary-not-serving: $canary does not serve before the move; name another canary"
  grep -qxF -- "$canary" <<< "$all" || refuse "release.no-such-world: $canary"
  order=("$canary")
  while IFS= read -r w; do [ "$w" = "$canary" ] || order+=("$w"); done <<< "$all"
  echo "move: ${sha:0:12}: worldd ${worldd:0:16}…, canary $canary, then ${#order[@]} worlds in all"
  # before anything is changed: could each of them start again?
  # shellcheck disable=SC2046 # a unit's name is one word
  can_read $(reading_units "${order[@]}")
  support_ship "$rel"
  # each world's catalogue before its deploy, which restarts it: worldd reads bodies.json at start
  bodies_worlds "$WORLDS_ROOT/builds/$page/page.tar" "${order[@]}"
  for w in "${order[@]}"; do
    if [ -f "$rel/moved/$w" ]; then
      echo "move: $w already moved by this release"
      continue
    fi
    # an archive asked for while the move ran fences the world: its deploy could only fail, so it is left (#7498)
    if archiving "$w"; then
      echo "move: $w $(why_stopped "$w") (set during the move)"
      continue
    fi
    if archived_row "$w"; then
      echo "$ARCHIVED_ROW_LEFT" > "$LEFT/$w"
      echo "move: $w $ARCHIVED_ROW_LEFT (set during the move)"
      continue
    fi
    leave=--leave-asleep
    [ "$w" != "$canary" ] || leave=
    local why own="" others
    while :; do
      # its entries staged just before its deploy, which rehearses the new build on them and swaps them in at its
      # restart; a refused or failed stage stages none, and the world deploys on its own entries
      entries_world stage "$rel" "$w" "$own" | tee "$rel/entries.out" || true
      echo "move: deploy $w$([ "$w" = "$canary" ] && echo ' (the canary)')"
      # deploy's last line is how it ended (supervisor deploy.rs `Ended`); `MovedAsleep` is a sleeper pinned, not started
      if "$rel/bin/deploy" "$w" "$worldd" --window-s "${RELEASE_WINDOW_S:-60}" $leave | tee "$rel/deploy.out"; then
        if [ "$(tail -n 1 "$rel/deploy.out")" = MovedAsleep ]; then echo asleep > "$rel/moved/$w"; else touch "$rel/moved/$w"; fi
        break
      fi
      # never left for a later deploy to take; but one killed as it swapped them (its note stands, #9483) may have put
      # the world's own there: the next stage, or deploy, gives them their name
      [ -e "$WORLDS_ROOT/worlds/$w/entries.swapping" ] || rm -rf "$WORLDS_ROOT/worlds/$w/entries.next"
      # A world other than the canary whose rehearsal failed, or whose log's records could not be counted (#9726), was
      # never pinned or restarted: it keeps its build and serves, and the other worlds move. Any other failure, and the
      # canary's, stops the move here.
      case $(tail -n 1 "$rel/deploy.out") in
        'NotDeployed { why: "rehearsal.'*) why="its rehearsal failed" ;;
        'NotDeployed { why: "deploy.records-uncounted: '*) why="its log's records could not be counted" ;;
        *) why= ;;
      esac
      # A rehearsal that failed on entries whose kinds get another hash (#12025) is made once more on the world's own of
      # these: one world they do not fit never holds up a release.
      others=$(sed -n 's/^entries: .*: change \([^ ]*\) .*; its kind gets another hash$/\1/p' "$rel/entries.out" | tr '\n' ' ')
      if [ "$why" = "its rehearsal failed" ] && [ -z "$own" ] && [ -n "$others" ]; then
        own=--keep-hashes
        echo "move: $w: its rehearsal failed; once more on its own entries of ${others% }, whose kinds the release's give another hash"
        continue
      fi
      if [ "$w" != "$canary" ] && [ -n "$why" ]; then
        echo "move: $w keeps its build: $why; the other worlds move"
        kept+=("$w")
        break
      fi
      refuse "release.deploy-failed: $w (worlds after it keep their build; worlds before it keep this one)"
    done
  done
  # Every world moved before the gateway, the page and the services do: a rerun moves those that kept their build.
  [ ${#kept[@]} -eq 0 ] || refuse "release.deploy-failed: ${kept[*]} kept their build (refused before their pin, each named above); every other world moved"
  slept=$(for w in "${order[@]}"; do [ "$(cat "$rel/moved/$w" 2> /dev/null)" != asleep ] || echo "$w"; done)
  [ -z "$slept" ] || echo "move: $(wc -l <<< "$slept" | tr -d ' ') moved asleep (pinned, not started; each takes the build at its next wake): $(echo $slept)"
  # The owner's messages (R13): the key and the flags, when missing, before the gateways and the directory restart on
  # the release below and read them. A rerun of a release whose gateways or directory had moved restarts what changed.
  local mb changed
  mb=$(mailbox apply) || refuse "release.mailbox-config: $(tail -1 <<< "$mb")"
  grep -v '^changed:' <<< "$mb" || true
  changed=$(sed -n 's/^changed: *//p' <<< "$mb")
  # Words kept for an away Soul (#6535): --inbox-dir, when missing, read by the same restarts.
  local ib inboxed
  ib=$(inbox apply) || refuse "release.inbox-config: $(tail -1 <<< "$ib")"
  grep -v '^changed:' <<< "$ib" || true
  inboxed=$(sed -n 's/^changed: *//p' <<< "$ib")
  # The Eden alias (#6199): set or repaired on every move; one held by another world stays and the move goes on.
  eden_alias apply || echo "move: the Eden alias stays as it is (above)"
  if [ -f "$rel/moved/gateway" ]; then
    echo "move: the gateway already moved by this release"
    for w in $changed; do
      case $w in key | directory) ;; *) stopped "$w" || { echo "move: souls-gateway@$w restarts for its mailbox"; systemctl restart "souls-gateway@$w" || true; } ;; esac
    done
    for w in $inboxed; do
      case " $changed " in *" $w "*) continue ;; esac
      stopped "$w" || { echo "move: souls-gateway@$w restarts for its kept inbox"; systemctl restart "souls-gateway@$w" || true; }
    done
  else
    echo "move: gateway-upgrade to ${gw:0:16}…"
    install -m 755 "$rel/bin/assets-check" "$LIB/.assets-check.new" && mv "$LIB/.assets-check.new" "$LIB/assets-check"
    # a world fenced during the move keeps its gateway: the fence refuses its start too (#7498)
    local up=()
    for w in "${order[@]}"; do archiving "$w" || [ -f "$LEFT/$w" ] || up+=("$w"); done
    "$rel/bin/gateway-upgrade" "$WORLDS_ROOT/builds/$gw/gatewayd" ${up[@]+"${up[@]}"} --lib "$LIB" || refuse "release.gateway-failed"
    touch "$rel/moved/gateway"
  fi
  if [ -f "$rel/moved/page" ]; then
    echo "move: the page already moved by this release"
  else
    rm -rf "$LIB/.web.new" "$LIB/.web.old"
    mkdir -p "$LIB/.web.new"
    tar -xf "$WORLDS_ROOT/builds/$page/page.tar" -C "$LIB/.web.new"
    if [ -d "$LIB/web" ]; then mv "$LIB/web" "$LIB/.web.old"; fi
    mv "$LIB/.web.new" "$LIB/web"
    rm -rf "$LIB/.web.old"
    touch "$rel/moved/page"
    echo "move: the page is ${page:0:16}… ($LIB/web)"
  fi
  bodies_binding
  stream_binding
  if [ -f "$rel/moved/client" ]; then
    echo "move: the served client already moved by this release"
  else
    rm -rf "$LIB/.client.new" "$LIB/.client.old"
    mkdir -p "$LIB/.client.new"
    tar -xf "$WORLDS_ROOT/builds/$client/client.tar" -C "$LIB/.client.new"
    if [ -d "$LIB/client" ]; then mv "$LIB/client" "$LIB/.client.old"; fi
    mv "$LIB/.client.new" "$LIB/client"
    rm -rf "$LIB/.client.old"
    touch "$rel/moved/client"
    echo "move: the served client is ${client:0:16}… ($LIB/client)"
  fi
  appearance_binding "$sha"
  # Last, once the worlds and the gateway are on the release: the directory, then the viewers' origin. Each restart is
  # a blip of a second or two; the page tries again.
  local s
  if [ -f "$rel/moved/directory" ] && grep -qw directory <<< "$changed"; then
    echo "move: souls-directory.service restarts for its mailbox key"
    systemctl restart souls-directory.service || true
  fi
  for s in $SERVICES; do
    case $s in
      directory)
        service "$rel" directory souls-directory.service directoryd 401 -X POST "$(directory_url)/v1/account/session"
        ;;
      origin)
        service "$rel" origin souls-origin.service origin.tar 200 \
          "${RELEASE_ORIGIN_URL:-http://localhost:7320}$(stream_path $(for w in "${order[@]}"; do asleep "$w" || echo "$w"; done) "${order[@]}")"
        ;;
      watch)
        # Its token is set (the runbook makes one), so a look asked without it answers 401: up, and still guarded.
        if [ -f "$ETC/watch.env" ]; then
          service "$rel" watch souls-watch-look.service watch.tar 401 "${RELEASE_WATCH_URL:-http://127.0.0.1:8091}/ops/watch"
        else
          echo "move: no $ETC/watch.env: the watcher's look is not installed on this machine"
        fi
        ;;
    esac
  done
  # After the restarts: an owner's send through each world's gateway must be accepted, not refused `no-mailbox`.
  if [ -f "$ETC/directory.args" ] && grep -qw directory <<< " $SERVICES "; then
    local seen
    seen=$(mailbox check) || { echo "$seen"; refuse "release.mailbox-unreachable: an owner's send was not accepted"; }
    echo "$seen"
  fi
  # Last of all, the chat-app connector: its failure is a warning, never the release's stop (mcp_move).
  if grep -qw mcp <<< " $SERVICES "; then mcp_move "$rel"; fi
  # Then the front door (#6558): compared, or installed when the owner said so; a failure only warns.
  front_door_move "$rel"
  units_differ "$rel"
  echo "moved: ${sha:0:12} is live on ${#order[@]} worlds$([ -z "$slept" ] || echo " ($(wc -l <<< "$slept" | tr -d ' ') of them asleep, at their next wake)"), their gateways, the page, the served client$([ -z "$SERVICES" ] || echo ', the directory and the origin')"
}

# The directory's address, from directory.args' --listen. `|| true`: under pipefail a missing directory.args would end
# the caller here, silently (#4954).
directory_url() {
  local l
  l=$(sed -n 's/.*--listen[ =]\([^ "]*\).*/\1/p' "$ETC/directory.args" 2> /dev/null | head -1 || true)
  echo "${RELEASE_DIRECTORY_URL:-http://${l:-127.0.0.1:7310}}"
}

# The first of these worlds' streams the origin serves (place-world.sh links /w/<world>/views), as its pointer's path;
# with none, the origin's own feed.
stream_path() {
  local w s
  for w in "$@"; do
    s=$(sed -n 's/.*"stream": *"\([^"]*\)".*/\1/p' "$WORLDS_ROOT/worlds/$w/views/world.json" 2> /dev/null | head -1)
    if [ -n "$s" ]; then
      echo "/w/$w/${s%/}/pointer"
      return
    fi
  done
  echo /v1/feed
}

# The HTTP status a request gets (000 with no answer), asked every half second for RELEASE_HEALTH_S (30) seconds until
# it is <want>; prints the last one when it never was.
answers() {
  local want=$1 end=$((SECONDS + ${RELEASE_HEALTH_S:-30})) got
  shift
  while :; do
    got=$(curl -s -o /dev/null -m 2 -w '%{http_code}' "$@" 2> /dev/null || true)
    [ "$got" = "$want" ] && return 0
    if [ "$SECONDS" -ge "$end" ]; then
      echo "${got:-000}"
      return 1
    fi
    sleep 0.5
  done
}

# service <release> <name> <unit> <artifact> <want> <request...>: the release's program ($LIB/directoryd, or the folder
# $LIB/origin from origin.tar) and its unit file (from units.tar, then a daemon-reload) go in beside the old ones and
# are renamed over them, the unit is restarted once, and the request must get <want>. If it does not, the previous
# program and unit go back, the unit is restarted on them, and the release stops: `release.<name>-unhealthy`.
# units_differ <release>: names the unit files on this machine that a release does not lay and that are not this one's.
units_differ() {
  local d t older=()
  d=$(mktemp -d)
  tar --no-same-owner -xf "$WORLDS_ROOT/builds/$(artifact "$1/manifest.json" units.tar)/units.tar" -C "$d" 2> /dev/null || true
  for t in "${UNITS_COMPARED[@]}"; do
    if [ -f "$d/$t" ] && [ -f "$UNITS/$t" ] && ! cmp -s "$d/$t" "$UNITS/$t"; then older+=("$t"); fi
  done
  rm -rf "$d"
  [ ${#older[@]} = 0 ] || echo "warn: release.units-differ: this machine's ${older[*]} differ from this release's: a release does not lay them, install.sh does; until then those services run as before"
}
# mcp_move <release>: the chat-app connector (souls-mcp.service, mcp.tar; v2/docs/runbook/mcp.md), after everything
# else has moved. Moved by `service` in a subshell whose failure ends `warn: release.mcp-unhealthy: …` (the connector
# put back on a previous copy that answers, else stopped), so an unhealthy connector never stops the release: the
# worlds, the page, the services and the steps after the move go on. Enabled at boot once it answered its card. A
# rerun of the move retries it (`service` skips what moved).
mcp_move() {
  local rel=$1 status
  # why it did not move, for the front door's install (front_door_move), which asks the connector first
  rm -f "$rel/mcp.warned"
  set +e
  (
    set -e
    warned() {
      echo "warn: $*"
      echo "$*" > "$rel/mcp.warned"
      exit 4
    }
    SERVICE_REFUSE=warned service "$rel" mcp souls-mcp.service mcp.tar 200 "${RELEASE_MCP_URL:-http://127.0.0.1:7360}/.well-known/mcp/server.json"
  )
  status=$?
  set -e
  case $status in
    0) ;;
    4)
      echo "move: the chat-app connector did not move (warning above); the rest of the release stands. Retry: rerun this move once it is fixed (v2/docs/runbook/mcp.md)"
      return 0
      ;;
    *)
      echo "warn: release.mcp-failed: its move ended with status $status (above); the rest of the release stands"
      echo "release.mcp-failed: its move ended with status $status" > "$rel/mcp.warned"
      return 0
      ;;
  esac
  if [ -f "$rel/moved/mcp" ] && ! systemctl is-enabled souls-mcp.service > /dev/null 2>&1; then
    systemctl enable --quiet souls-mcp.service || echo "warn: release.mcp-not-enabled: souls-mcp.service answers but systemctl enable failed: it will not start at boot"
  fi
}

# The front door (#6558). frontdoor <proxy dir> <args...>: that folder's frontdoor-install.sh on its own file (SRC),
# with this machine's Caddy folder and routes table (ETC there is Caddy's folder; this file's $ETC is its SOULS_ETC, the gateways' files).
frontdoor() {
  local d=$1
  shift
  SRC=$d/soul-game-moved.caddy ETC=$CADDY_ETC ROUTES=$ROUTES_TABLE SOULS_ETC=$ETC bash "$d/frontdoor-install.sh" "$@"
}
# A front-door script's line with its addresses hidden: a run's log is public, the machine's names, addresses, ports and
# proxy ranges are not. IPv4 and IPv6 addresses (with a port or a range); this machine's own names; a URL's host; a
# name with a port; a dotted name of three parts or more, or one under a private suffix (.local, .lan, .internal, .home).
hidden() {
  local n e=(-e 's#[0-9]{1,3}(\.[0-9]{1,3}){3}(/[0-9]{1,2})?(:[0-9]+)?#<address>#g'
    -e 's#\[?[0-9A-Fa-f]{0,4}(:[0-9A-Fa-f]{0,4}){2,7}\]?(%[A-Za-z0-9]+)?(:[0-9]+)?(/[0-9]{1,3})?#<address>#g')
  for n in $(hostname -f 2> /dev/null || true) $(hostname 2> /dev/null || true) $(hostname -s 2> /dev/null || true); do
    if [ ${#n} -ge 3 ] && [ "$n" != localhost ] && [[ $n =~ ^[A-Za-z0-9.-]+$ ]]; then
      e+=(-e "s#(^|[^A-Za-z0-9.-])${n//./\\.}([^A-Za-z0-9-]|\$)#\\1<host>\\2#g")
    fi
  done
  sed -E "${e[@]}" -e 's#([a-z][a-z0-9+.-]*://)[A-Za-z0-9._-]+(:[0-9]+)?#\1<host>#g' -e 's#localhost:[0-9]+#localhost:<port>#g' \
    -e 's#[A-Za-z][A-Za-z0-9.-]*:[0-9]+#<host>:<port>#g' -e 's#[A-Za-z0-9-]+(\.[A-Za-z0-9-]+){2,}#<host>#g' \
    -e 's#[A-Za-z0-9-]+\.(local|lan|internal|home|localdomain)([^A-Za-z0-9-]|$)#<host>\2#g'
}
# FRONT_DOOR_CMP <front-paths.json> <the release's file> <the live file>: one line, `front-door: differs: …`, naming
# each family of front-paths.json with the paths the release's file routes and the live one does not, and how many
# world lines (`import moved-world|moved-gateway …`) one has and the other not. Only names and counts: never a line.
FRONT_DOOR_CMP='
const fs = require("fs");
const [paths, rendered, live] = process.argv.slice(1).map((f) => fs.readFileSync(f, "utf8"));
const P = JSON.parse(paths);
// the directives only: a comment names paths it does not route
const code = (t) => t.split("\n").filter((l) => !/^\s*#/.test(l)).join("\n");
// the alternatives of a top-level (a|b|c) group, split where the brackets are balanced
const alternatives = (g) => {
  const out = []; let depth = 0, cur = "";
  for (const ch of g) { if ("([{".includes(ch)) depth++; if (")]}".includes(ch)) depth--; if (ch === "|" && depth === 0) { out.push(cur); cur = ""; } else cur += ch; }
  return [...out, cur];
};
const read = (t) => {
  const c = code(t), words = new Set(c.split(/\s+/)), gateway = new Set();
  for (const m of c.matchAll(/\/v2\/\((.*)\)\$/g)) for (const a of alternatives(m[1])) gateway.add(a);
  const has = (family, p) => family === "gateway" ? gateway.has(p) : family === "connector" ? c.includes(p)
    : p.startsWith("/w/<slug>/") ? c.includes(p.slice("/w/<slug>".length)) : words.has(p);
  return { has, worlds: new Set(c.split("\n").map((l) => l.trim()).filter((l) => /^import moved-(world|gateway) [a-z0-9]/.test(l))) };
};
const R = read(rendered), L = read(live), lacks = [];
for (const [family, list] of [["gateway", P.gateway.paths],
  ["directory", [...P.directory.agent, ...P.directory.worlds.paths, ...P.directory.site["soul-game-moved.caddy"]]],
  ["connector", [P.connector.pattern]], ["origin", P.origin.paths]]) {
  const missing = list.filter((p) => R.has(family, p) && !L.has(family, p));
  if (missing.length) lacks.push(family === "connector" ? "connector" : `${family} (${missing.join(" ")})`);
}
const n = [...R.worlds].filter((l) => !L.worlds.has(l)).length + [...L.worlds].filter((l) => !R.worlds.has(l)).length;
// #7079: folders the live file serves files from that the release'"'"'s does not, which go at install; a /mars-assets
// rule among them is named, since the release'"'"'s file leaves /mars-assets to the blobs folder and the launcher
const roots = (t) => new Set([...code(t).matchAll(/^\s*root\s+(?:\*\s+)?(\/\S+)/gm)].map((m) => m[1]));
const mars = (t) => /\/mars-assets\b/.test(code(t));
const RR = roots(rendered), extra = [...roots(live)].filter((r) => !RR.has(r)).length;
const goes = extra ? `; the live file serves ${extra} folder${extra === 1 ? "" : "s"} the release'"'"'s does not${mars(live) && !mars(rendered) ? ", with a /mars-assets rule" : ""} (gone at install)` : "";
console.log(`front-door: differs: the live file lacks ${lacks.length ? lacks.join(", ") : "no path family"}; ${n} world line${n === 1 ? "" : "s"} differ${n === 1 ? "s" : ""}${goes}`);'
# FRONT_DOOR_MARS <Caddy folder> <the live file>: one line for each other Caddy file whose rules serve /mars-assets from
# a folder no release writes (#7079), which installing the front door does not change. Only the file's name under the
# Caddy folder and a count: never a line or a folder. The release writes the blobs folder (activate.sh's blobs-follow),
# the live release and the install's library.
FRONT_DOOR_MARS='
const fs = require("fs"), path = require("path");
const [etc, live] = process.argv.slice(1);
const ours = /^\/(srv\/sim-blobs|srv\/sim-worlds\/production|usr\/local\/lib\/souls)(\/|$)/;
const files = (d) => { try { return fs.readdirSync(d, { withFileTypes: true }).flatMap((e) => e.isDirectory() ? files(path.join(d, e.name)) : e.isFile() ? [path.join(d, e.name)] : []); } catch { return []; } };
for (const f of files(etc).sort()) {
  if (path.resolve(f) === path.resolve(live) || /\.before-/.test(path.basename(f))) continue;
  let t; try { t = fs.readFileSync(f, "utf8"); } catch { continue; }
  const c = t.split("\n").filter((l) => !/^\s*#/.test(l)).join("\n");
  if (!/\/mars-assets\b/.test(c)) continue;
  const n = new Set([...c.matchAll(/^\s*root\s+(?:\*\s+)?(\/\S+)/gm)].map((m) => m[1]).filter((r) => !ours.test(r))).size;
  if (n) console.log(`front-door: ${path.relative(etc, f)} also serves /mars-assets from ${n} folder${n === 1 ? "" : "s"} no release writes: installing the front door does not change it`);
}'
# front_door_compare <proxy dir>: the release's file (rendered from that folder) against the live one, one line.
# Returns 0 same, 1 differs, 2 could not compare, 3 no front door on this machine.
front_door_compare() {
  local d=$1 live=$CADDY_ETC/sites/soul-game.caddy tmp out rc=0
  if [ ! -f "$live" ]; then
    echo "front-door: no live front door here ($live): nothing to compare"
    return 3
  fi
  tmp=$(mktemp -d)
  if ! out=$(frontdoor "$d" render "$tmp/rendered" 2>&1); then
    # the line that says what failed, not frontdoor-install's `(above)`
    echo "front-door: unknown: the release's file did not render: $(grep -v '(above)' <<< "$out" | head -1 | hidden)"
    rm -rf "$tmp"
    return 2
  fi
  if ! cmp -s "$tmp/rendered" "$live"; then
    node -e "$FRONT_DOOR_CMP" "$d/front-paths.json" "$tmp/rendered" "$live" || echo "front-door: differs (its path families could not be read)"
    rc=1
  fi
  # the older names' files (#4972), by name only; a release staged before them carries none
  for f in "${FRONT_DOOR_OLD_NAMES[@]}"; do
    [ -f "$d/$f" ] && ! cmp -s "$d/$f" "$CADDY_ETC/sites/$f" || continue
    echo "front-door: differs: sites/$f is $([ -f "$CADDY_ETC/sites/$f" ] && echo "not this release's" || echo "not installed")"
    rc=1
  done
  [ "$rc" = 1 ] || echo "front-door: same"
  node -e "$FRONT_DOOR_MARS" "$CADDY_ETC" "$live" || true
  rm -rf "$tmp"
  return $rc
}
# front_door_checks <proxy dir>: the install's own checks, read only (`frontdoor-install.sh check`, #7336): nothing when
# they pass; when one would refuse, the line the install would refuse with (its addresses hidden), as a warning. A
# release whose script has no check mode says its checks were not run.
front_door_checks() {
  local d=$1 out
  if ! grep -q '^install | check)' "$d/frontdoor-install.sh"; then
    echo "front-door: this release's frontdoor-install.sh has no check mode: the install's checks were not run"
    return 0
  fi
  out=$(frontdoor "$d" check 2>&1) && return 0
  echo "warn: release.front-door: the install would refuse: $(tail -1 <<< "$out" | hidden)"
}
# The one root command that installs the release's front door, from where its move puts it.
front_door_command() { echo "front-door: to install it, as root, once this release's move is done: sudo bash $LIB/proxy/frontdoor-install.sh"; }
# front-door plan|move <sha>: plan compares, read only, from the release's staged proxy.tar (not a checkout); move is
# the move's last step (front_door_move). A plan that cannot compare exits 1.
front_door() {
  local act=${1:-} sha=${2:-} rel h tmp rc=0
  case $act in plan | move) ;; *) die "front-door plan|move <sha>" ;; esac
  [[ $sha =~ ^[0-9a-f]{40}$ ]] || die "front-door $act <full 40-hex sha>"
  rel=$DATA/releases/$sha
  [ -f "$rel/manifest.json" ] || refuse "release.not-staged: $sha"
  if [ "$act" = move ]; then
    front_door_move "$rel"
    return 0
  fi
  h=$(artifact "$rel/manifest.json" proxy.tar)
  if [ -z "$h" ]; then
    echo "front-door: release ${sha:0:12} carries no proxy.tar (staged by an older release.sh): nothing to compare"
    return 0
  fi
  tmp=$(mktemp -d)
  if ! tar --no-same-owner -xf "$WORLDS_ROOT/builds/$h/proxy.tar" -C "$tmp"; then
    rm -rf "$tmp"
    echo "front-door: unknown: the release's proxy.tar did not unpack (above)"
    return 1
  fi
  front_door_compare "$tmp" || rc=$?
  [ "$rc" != 1 ] || front_door_checks "$tmp"
  rm -rf "$tmp"
  [ "$rc" != 1 ] || front_door_command
  [ "$rc" != 2 ]
}
# front_door_move <release>: after the connector, the release's proxy.tar unpacked to $LIB/proxy (unless that folder
# already holds it: its .artifact is the tar's hash, so a rerun of an older release's move puts its own files back),
# then by RELEASE_FRONT_DOOR: `compare` (the default) compares and, when the files differ, prints the one
# root command that installs it; `install` runs it (moved/front-door once it ended OK or unchanged). In a subshell, as
# mcp_move: any failure is `warn: release.front-door: …`, never the release's stop. The worlds have moved by then, and
# today's launcher relays a world's agent paths through a stale front door (#6553).
front_door_move() {
  local rel=$1 status
  set +e
  (
    set -e
    front_door_step "$rel"
  )
  status=$?
  set -e
  [ "$status" = 0 ] || echo "warn: release.front-door: its step ended with status $status (above); the rest of the release stands"
  return 0
}
front_door_step() {
  local rel=$1 mode=${RELEASE_FRONT_DOOR:-compare} h out rc=0 last
  h=$(artifact "$rel/manifest.json" proxy.tar)
  if [ -z "$h" ]; then
    echo "move: release ${rel##*/} carries no proxy.tar (staged by an older release.sh): the front door is not compared"
    return 0
  fi
  if [ "$(cat "$LIB/proxy/.artifact" 2> /dev/null)" = "$h" ]; then
    echo "move: the front door's files are already this release's"
  else
    rm -rf "$LIB/.proxy.new" "$LIB/.proxy.old"
    mkdir -p "$LIB/.proxy.new"
    tar --no-same-owner -xf "$WORLDS_ROOT/builds/$h/proxy.tar" -C "$LIB/.proxy.new"
    echo "$h" > "$LIB/.proxy.new/.artifact"
    if [ -d "$LIB/proxy" ]; then mv "$LIB/proxy" "$LIB/.proxy.old"; fi
    mv "$LIB/.proxy.new" "$LIB/proxy"
    rm -rf "$LIB/.proxy.old"
    echo "move: the front door's files are ${h:0:16}… ($LIB/proxy)"
  fi
  if [ -f "$rel/moved/front-door" ]; then
    echo "move: the front door already installed by this release"
    return 0
  fi
  case $mode in
    compare)
      front_door_compare "$LIB/proxy" || rc=$?
      [ "$rc" != 1 ] || front_door_command
      return 0
      ;;
    install) ;;
    *)
      echo "warn: release.front-door: RELEASE_FRONT_DOOR is '$mode', not install or compare: compared, nothing installed"
      front_door_compare "$LIB/proxy" || rc=$?
      [ "$rc" != 1 ] || front_door_command
      return 0
      ;;
  esac
  # Its install asks the connector on loopback first and stops, changing nothing, when it does not answer: say why.
  if [ -f "$rel/mcp.warned" ]; then
    echo "warn: release.front-door: the chat-app connector did not move ($(head -1 "$rel/mcp.warned" | hidden)), and the front door's install asks it first: nothing changed. Retry: rerun this move once the connector answers"
    return 0
  fi
  echo "move: the front door: frontdoor-install.sh (about a minute) …"
  out=$(frontdoor "$LIB/proxy" 2>&1) || rc=$?
  (
    umask 077
    printf '%s\n' "$out" > "$rel/front-door.out"
  )
  # only its last line: the others name this machine's addresses
  last=$(tail -1 <<< "$out" | hidden)
  if [ "$rc" = 0 ]; then
    touch "$rel/moved/front-door"
    echo "move: the front door: ${last#frontdoor-install: }"
  else
    echo "warn: release.front-door: ${last#frontdoor-install: }"
    echo "move: the front door is not this release's (above; its whole output is $rel/front-door.out); the rest of the release stands. Retry: rerun this move"
  fi
}

# A service the release installs itself (SELF_INSTALLED) and finds not enabled has never been healthy here: on a
# failure its previous program and unit go back and it is stopped, never restarted on a copy that never passed.
# $SERVICE_REFUSE (default refuse) is how a failure ends: the connector's move ends it as a warning (mcp_move).
SELF_INSTALLED=(mcp)
service() {
  local rel=$1 name=$2 unit=$3 a=$4 want=$5 h prog new prev changed=0 got again healthy_before=1 fail=${SERVICE_REFUSE:-refuse}
  shift 5
  if [ -f "$rel/moved/$name" ]; then
    echo "move: $unit already moved by this release"
    return 0
  fi
  h=$(artifact "$rel/manifest.json" "$a")
  if [ -z "$h" ]; then
    echo "move: release ${rel##*/} carries no $a (staged by an older release.sh): $unit not moved"
    return 0
  fi
  prog=$LIB/${a%.tar} new=$LIB/.${a%.tar}.new prev=$LIB/.${a%.tar}.prev
  rm -rf "$new" "$prev" "$rel/units" "$rel/prev/$unit"
  if [ "$a" = "${a%.tar}" ]; then
    install -m 755 "$WORLDS_ROOT/builds/$h/$a" "$new"
  else
    mkdir -p "$new"
    tar --no-same-owner -xf "$WORLDS_ROOT/builds/$h/$a" -C "$new"
  fi
  mkdir -p "$rel/units" "$rel/prev"
  tar --no-same-owner -xf "$WORLDS_ROOT/builds/$(artifact "$rel/manifest.json" units.tar)/units.tar" -C "$rel/units"
  if ! cmp -s "$rel/units/$unit" "$UNITS/$unit"; then
    if [ -f "$UNITS/$unit" ]; then cp -p "$UNITS/$unit" "$rel/prev/$unit"; fi
    install -m 644 "$rel/units/$unit" "$UNITS/.$unit.new"
    mv "$UNITS/.$unit.new" "$UNITS/$unit"
    systemctl daemon-reload
    changed=1
  fi
  if [ -d "$new" ]; then
    if [ -e "$prog" ]; then mv "$prog" "$prev"; fi
  elif [ -e "$prog" ]; then
    cp -p "$prog" "$prev"
  fi
  if [[ " ${SELF_INSTALLED[*]} " == *" $name "* ]] && ! systemctl is-enabled "$unit" > /dev/null 2>&1; then healthy_before=0; fi
  mv "$new" "$prog"
  echo "move: $unit restarts on ${h:0:16}…$([ "$changed" = 0 ] || echo ' with its new unit file')"
  systemctl restart "$unit" || true
  if got=$(answers "$want" "$@"); then
    rm -rf "$prev"
    touch "$rel/moved/$name"
    echo "move: $unit answers $want on ${h:0:16}…"
    return 0
  fi
  echo "move: $unit answered $got, not $want: back to its previous program and unit"
  if [ -e "$prev" ]; then
    if [ -d "$prev" ]; then rm -rf "$prog"; fi
    mv "$prev" "$prog"
  fi
  if [ -f "$rel/prev/$unit" ]; then
    install -m 644 "$rel/prev/$unit" "$UNITS/.$unit.new"
    mv "$UNITS/.$unit.new" "$UNITS/$unit"
    systemctl daemon-reload
  fi
  # never healthy here (or nothing to go back to): stopped, not left failing or restarted on a copy that never passed
  if [ "$healthy_before" = 0 ] || [ ! -e "$prog" ] || [ ! -e "$UNITS/$unit" ]; then
    systemctl stop "$unit" || true
    "$fail" "release.$name-unhealthy: $unit answered $got, not $want, on ${h:0:16}…, and was never healthy here: stopped"
  fi
  systemctl restart "$unit" || true
  if again=$(answers "$want" "$@"); then
    "$fail" "release.$name-unhealthy: $unit answered $got, not $want, on ${h:0:16}…; back on its previous program it answers $want"
  fi
  "$fail" "release.$name-unhealthy: $unit answered $got, not $want, on ${h:0:16}…; back on its previous program it answers $again"
}

# Each world on its own: one the older build cannot read (`rollback.kept-unread`, `rollback.schema-unread`) is refused by
# name and stays on the new build, and the others go back. The whole step then ends 3 although they did: its last lines
# name those that did not, by what their pin says. The pin moves before the restart, so a world whose old build then does
# not start or answer is on <to> with nothing serving it: it did not stay. Nothing here removes a folder of builds/.
rollback() {
  local look=
  [ "${1:-}" != check ] || { look=1; shift; }
  [ $# -gt 2 ] || die "rollback [check] <to> <from> <world>..."
  local to=$1 from=$2 w i pin rel stayed=() down=() unknown=() bad=()
  shift 2
  [ "$to" != "$from" ] || refuse "rollback.same: to and from are one build"
  # The release that brought <from> carries the deploy tool that knows its schemas.
  rel=$(grep -l "\"name\":\"worldd\",\"hash\":\"$from\"" "$DATA"/releases/*/manifest.json 2> /dev/null | head -1 || true)
  [ -n "$rel" ] || refuse "rollback.from-unknown: no staged release has worldd $from"
  rel=$(dirname "$rel")
  [ -f "$WORLDS_ROOT/builds/$to/worldd" ] || refuse "rollback.to-missing: $to is not on this machine"
  # The library of the release that brought <to>, when it is still staged: a kind <to> cannot read whose earlier
  # entry the world does not keep (a world made since) is taken from it (#9512).
  local was kinds=()
  was=$(grep -l "\"name\":\"worldd\",\"hash\":\"$to\"" "$DATA"/releases/*/manifest.json 2> /dev/null | head -1 || true)
  if [ -n "$was" ] && [ -d "$(dirname "$was")/reseed/kinds" ]; then kinds=(--kinds "$(dirname "$was")/reseed/kinds"); fi
  directory_env
  for w in "$@"; do
    echo "rollback${look:+ check}: $w to ${to:0:16}… from ${from:0:16}…"
    # A world on a store generation (a rebuild's, #4954) runs only a build that reads it: one from before would claim
    # the old world's record, take its shipping over and stop on a restart gap at every start.
    if [ -f "$WORLDS_ROOT/worlds/$w/generation" ] && ! grep -qa 'generation-bad: ' "$WORLDS_ROOT/builds/$to/worldd"; then
      echo "refused: rollback.generation: $w is on store generation g/$(tr -d '[:space:]' < "$WORLDS_ROOT/worlds/$w/generation")/, which ${to:0:16}… cannot read (a build from before #4954)"
      stayed+=("$w")
      continue
    fi
    if [ -n "$look" ]; then
      pin=$("$rel/bin/deploy" pinned "$w" 2> /dev/null || true)
      if [ "$pin" = "$from" ]; then
        echo "rollback check: $w is pinned to ${from:0:16}…"
      else
        echo "refused: rollback.wrong-from: $w is pinned to ${pin:-a build that could not be read}, not ${from:0:16}…"
        stayed+=("$w")
      fi
      continue
    fi
    # a sleeper is pinned back and stays asleep (#6586)
    if "$rel/bin/deploy" rollback "$w" "$to" --from "$from" --leave-asleep --entries-within-s "$ENTRIES_WITHIN_S" ${kinds[@]+"${kinds[@]}"}; then
      rm -f "$rel/moved/$w"
    else
      case $("$rel/bin/deploy" pinned "$w" 2> /dev/null || true) in
        "$from") stayed+=("$w") ;;
        "$to")
          rm -f "$rel/moved/$w"
          down+=("$w")
          ;;
        *) unknown+=("$w") ;;
      esac
    fi
  done
  if [ -n "$look" ]; then
    echo "rollback check: nothing was changed"
    [ ${#stayed[@]} -eq 0 ] || refuse "rollback.would-stay: ${stayed[*]} would not go back (why is above, at each)"
    return 0
  fi
  [ ${#stayed[@]} -eq 0 ] || bad+=("rollback.stayed: ${stayed[*]} did not go back and stays on ${from:0:16}… (why is above, at each)")
  [ ${#down[@]} -eq 0 ] || bad+=("rollback.not-serving: ${down[*]} is pinned to ${to:0:16}… and was not seen to serve on it (why is above, at each): it may stand still. On the machine: world-health.sh <world> says whether it runs, deploy <world> $from takes it forward again")
  [ ${#unknown[@]} -eq 0 ] || bad+=("rollback.pin-unknown: ${unknown[*]} is pinned to neither build, or its pin could not be read: deploy pinned <world> says which")
  [ ${#bad[@]} -gt 0 ] || return 0
  echo "rollback: every world the next lines do not name went back"
  for ((i = 0; i < ${#bad[@]} - 1; i++)); do echo "refused: ${bad[i]}"; done
  refuse "${bad[i]}"
}

# 0.133 R13: Eden's reseed as a release step, by the scripts, world-aside and kinds this release staged. The script
# finds this release's world-aside and kinds itself (reseed-eden.sh); `check` reads and prints, changing nothing.
reseed() {
  local sha=$1 act=${2:-} label=${3:-} rel=$DATA/releases/$1
  [[ $sha =~ ^[0-9a-f]{40}$ ]] && { [ "$act" = check ] || [ "$act" = run ]; } || die "reseed <sha> check|run [<label>]"
  [ -f "$rel/reseed/reseed-eden.sh" ] || refuse "release.no-reseed: release ${sha:0:12} carries no reseed (staged by an older release-v2)"
  if [ -n "$label" ]; then
    bash "$rel/reseed/reseed-eden.sh" "$sha" resume "$label" "$act"
  else
    bash "$rel/reseed/reseed-eden.sh" "$sha" "$act"
  fi
}

# Undoes the reseed <label>, with the undo of the release the reseed moved Eden to (its receipt's `new` build).
reseed_undo() {
  local label=$1 act=${2:-} receipt new rel
  [[ $label =~ ^[0-9]{8}T[0-9]{6}Z$ ]] && { [ "$act" = check ] || [ "$act" = run ]; } || die "reseed-undo <label> check|run"
  # `|| true`: under pipefail a probe that finds nothing would end the script before its refusal says why (#4954).
  receipt=$(ls "$WORLDS_ROOT"/aside/*-"$label".reseed 2> /dev/null | head -1 || true)
  [ -f "$receipt" ] || refuse "release.no-reseed: no reseed receipt for $label"
  new=$(sed -n 's/^new=//p' "$receipt")
  rel=$(grep -l "\"name\":\"worldd\",\"hash\":\"$new\"" "$DATA"/releases/*/manifest.json 2> /dev/null | head -1 || true)
  [ -n "$rel" ] && [ -f "$(dirname "$rel")/reseed/reseed-eden-undo.sh" ] || refuse "release.no-reseed: no staged release carries the undo for $label"
  RESEED_TOOL=${RESEED_TOOL:-$(dirname "$rel")/bin/world-aside} bash "$(dirname "$rel")/reseed/reseed-eden-undo.sh" "$label" "$act"
}

# New world (#5047, #5051). The placement initializer (souls-place.service) forks a template of the catalogue with the
# library's worldd, which must hash to placement.json's `build`, and worldd forks only a template published on its own
# build. So after each release's move: every template republished on its build and dry-run forked (check stops there),
# then the library's worldd and ops/, the pin and the templates renamed into place, and the directory, which reads the
# catalogue (each template's name, lineage and zone) only at its start, restarted when that changed.
DRY_RUN_THROUGH=dddddddddddddddddddddddddddddddd:1
SWAPPED=()
conf() { node -e 'process.stdout.write(String(JSON.parse(require("fs").readFileSync(process.argv[1], "utf8"))[process.argv[2]] ?? ""))' "$1" "$2"; }
# PIN <placement.json> <build> <out>: the file with `build` set, written to <out> with the file's mode and owner.
PIN='const fs = require("fs"), [file, build, out] = process.argv.slice(1), c = JSON.parse(fs.readFileSync(file, "utf8"));
const st = fs.statSync(file); c.build = build; fs.writeFileSync(out, JSON.stringify(c) + "\n"); fs.chmodSync(out, st.mode & 0o777);
if (process.getuid() === 0) fs.chownSync(out, st.uid, st.gid);'
# The catalogue as the directory reads it at its start: each folder with a `template` file, dot-names too, by name and
# that file's hash.
catalogue() (
  shopt -s dotglob nullglob
  for t in "$1"/*/; do
    if [ -f "$t/template" ]; then echo "$(basename "$t") $(hash "$t/template")"; fi
  done
)
# The repository's templates a staged release carries (bundle: worlds/templates/<name>/facts.json), one name a line.
repository() (
  shopt -s nullglob
  for t in "$1"/templates/*/facts.json; do
    basename "$(dirname "$t")"
  done
)
# FACTS <the catalogue's facts.json> <the release's>: what a new world of a template starts with, before and after (#9562):
# its things, how many carry their settings (`params`: colours, a wood's trees, a roof) and how many name their entry,
# and which are in only one of the two. It only reads: a file it cannot read is said so and stops nothing.
FACTS='const fs = require("fs"), read = (f) => { try { const t = JSON.parse(fs.readFileSync(f, "utf8")).things; return Array.isArray(t) ? t : null; } catch { return null; } };
const say = (t) => t ? `${t.length} things, ${t.filter((x) => x.params !== undefined).length} with settings, ${t.filter((x) => x.entry !== undefined).length} naming an entry` : "none that can be read";
const [a, b] = process.argv.slice(1).map(read), only = (x, y) => { const have = new Set(y.map((t) => t.id)); return x.filter((t) => !have.has(t.id)).length; };
process.stdout.write(`before: ${say(a)}; after: ${say(b)}${a && b ? `; ${only(b, a)} added, ${only(a, b)} removed` : ""}`);'
# swap <new> <live> <prev>: the previous <live> kept as <prev> (replacing an older one), then <new> renamed to <live>,
# over a file in one rename, so it is never missing. Each is written to $RENAMING, `<whether there was a live one>, <live>,
# <prev>`, before its live one is touched: a run that is killed leaves the list, and the next puts everything back from it.
# Returns 1 at the first failure. The list also names each unit quiet stopped, `stopped, <unit>`, from before its stop.
RENAMING=
swap() {
  local had=0
  rm -rf "$3" || return 1
  if [ -e "$2" ]; then had=1; fi
  if [ -f "$2" ]; then cp -p "$2" "$3.part" && mv -f "$3.part" "$3" || return 1; fi
  printf '%s\t%s\t%s\n' "$had" "$2" "$3" >> "$RENAMING" || return 1
  sync "$RENAMING" 2> /dev/null || true
  SWAPPED+=("$had" "$2" "$3")
  if [ -d "$2" ]; then mv "$2" "$3" || return 1; fi
  mv -f "$1" "$2"
}
# Every swap undone, last first: each <prev> back as its <live>, or a <live> that had none removed. One recorded and not
# begun (a live one and no <prev>) stays as it is.
unswap() {
  local i had live prev bad=
  for ((i = ${#SWAPPED[@]} - 3; i >= 0; i -= 3)); do
    had=${SWAPPED[i]} live=${SWAPPED[i + 1]} prev=${SWAPPED[i + 2]}
    if [ -d "$prev" ]; then
      rm -rf "$live" && mv "$prev" "$live" || bad=1
    elif [ -e "$prev" ]; then
      mv -f "$prev" "$live" || bad=1
    elif [ "$had" = 0 ]; then
      rm -rf "$live" || bad=1
    fi
  done
  SWAPPED=()
  [ -n "$bad" ] || rm -f "$RENAMING"
}
# halted <check|run>: what a placement that was killed left. run puts every rename back, so the worldd, ops/, pin and
# templates are again the ones from before, together, and starts the units that run had stopped; the placement then goes
# on as a first one. They usually run again by then (a run dies with its connection, after it started them), so with
# renames to put back both are stopped first, as for the renames. check says so, changes nothing, and returns 1 when there are renames to put back.
halted() {
  local act=$1 had live prev names= units all u
  [ -e "$RENAMING" ] || return 0
  SWAPPED=()
  units=$(sed -n $'s/^stopped\t\\(souls-[a-z]*\\.service\\)$/\\1/p' "$RENAMING" | sort -u)
  while IFS=$'\t' read -r had live prev; do
    SWAPPED+=("$had" "$live" "$prev")
    names+=" $(basename "$live")"
  done < <(grep $'^[01]\t.*\t.' "$RENAMING") # a line cut short was not acted on yet
  if [ "$act" = check ]; then
    [ ${#SWAPPED[@]} -gt 0 ] || return 0 # what does not run is said by paused()
    SWAPPED=()
    echo "placement: a run was stopped between its renames (${names# }): run puts back what was there before them, then does them again; check only, nothing changed"
    return 1
  fi
  if [ ${#SWAPPED[@]} -gt 0 ]; then
    quiet souls-host.service || true
    if ! placed; then
      resume
      refuse "release.placement-busy: souls-place.service was still placing a world after ${RELEASE_PLACE_WAIT_S:-300} s; what a stopped run left is as it was: run this again"
    fi
    quiet souls-directory.service || true
  fi
  all=$(printf '%s\n' "$units" ${STOPPED[@]+"${STOPPED[@]}"} | sort -u)
  STOPPED=()
  unswap
  for u in $all; do systemctl restart "$u" || true; done
  [ ! -e "$RENAMING" ] || refuse "release.placement-halted: a run was stopped between its renames and not all of them could be put back; .placement.renaming in the library names them"
  [ -z "$names" ] || echo "placement: a run was stopped between its renames: put back what was there before them (${names# }); they are done again below"
  [ -z "$units" ] || echo "placement: that run had stopped or paused $(paste -sd ' ' - <<< "$units"): started again"
}
# directory_here: whether this machine runs the directory: it is set up here (directory.args), or runs.
directory_here() {
  grep -qw directory <<< " $SERVICES " && { [ -f "$ETC/directory.args" ] || systemctl is-active --quiet souls-directory.service 2> /dev/null; }
}
# paused <sha>: for a check, what does not run, so nobody can make a world or none is placed, and the command that ends
# it. A run that was killed leaves that, this release's or an older one's.
paused() {
  local u down=
  if ! systemctl is-active --quiet souls-host.service 2> /dev/null; then down=souls-host.service; fi
  if [ -f "$ETC/directory.args" ] && grep -qw directory <<< " $SERVICES " && ! systemctl is-active --quiet souls-directory.service 2> /dev/null; then down+=" souls-directory.service"; fi
  if [ -z "$down" ] && [ -e "$RENAMING" ]; then
    echo "warn: release.placement-paused: a run that had paused new worlds was stopped: no new world is made until: release.sh placement $1 run"
  fi
  for u in $down; do echo "warn: release.placement-paused: $u does not run: no new world is made until: release.sh placement $1 run"; done
}
# directory_start: a directory that does not run is started: a run that was killed may have stopped it.
directory_start() {
  if directory_here && ! systemctl is-active --quiet souls-directory.service 2> /dev/null; then
    echo "placement: souls-directory.service was not running: started"
    systemctl start souls-directory.service || true
  fi
}
# directory_answers: no run ends well before the directory answers, whatever it had to do.
directory_answers() {
  local got
  directory_here || return 0
  got=$(answers 401 -X POST "$(directory_url)/v1/account/session") \
    || refuse "release.placement-directory-unhealthy: souls-directory.service answered $got, not 401 (journalctl -u souls-directory.service)"
}
# host_placing: how many placements the running host agent holds, and whether it sees new worlds paused, as
# `<count> <true|false>`; nothing from one that does not say (it does not answer, or is from before #9694). The key goes
# in on stdin, never on a command line.
host_placing() { host_ask | sed -n 's/^{"placing":\([0-9]*\),"paused":\([a-z]*\)}.*/\1 \2/p' || true; }
# host_ask: the host agent's answer to that, whatever it says; fails only when nothing answers.
host_ask() {
  curl -s -m 5 -X POST -K - "${RELEASE_HOST_URL:-http://127.0.0.1:7340}/v1/placing" 2> /dev/null \
    <<< "header = \"authorization: Bearer $(tr -d '[:space:]' < "$ETC/host.key")\""
}
# host_again: a host agent that ran through the pause is restarted, once, on the ops/ that is live now, and waited for
# until it answers (10 s at most): systemd calls it active before it listens, and a click in between finds no agent. Any
# answer counts: put back on an ops/ from before #9694, it runs and refuses the question.
KEPT=
host_again() {
  local end=$((SECONDS + ${RELEASE_HOST_WAIT_S:-10}))
  [ -n "$KEPT" ] || return 0
  systemctl restart souls-host.service || true
  until host_ask > /dev/null; do
    if [ "$SECONDS" -ge "$end" ]; then
      echo "placement: warning: souls-host.service does not answer after its restart: New world is not placing (journalctl -u souls-host.service)"
      return 0
    fi
    sleep 0.2
  done
}
# placed: waits until no world is being placed, by souls-place.service or by a host agent that runs through the pause, for
# at most 5 minutes; 1 when one still is.
placed() {
  local end=$((SECONDS + ${RELEASE_PLACE_WAIT_S:-300}))
  while systemctl is-active --quiet souls-place.service 2> /dev/null || { [ -n "$KEPT" ] && [ "$(host_placing)" != "0 true" ]; }; do
    [ "$SECONDS" -lt "$end" ] || return 1
    sleep 1
  done
}
# quiet <unit>: stopped when it runs, and started again by resume. resume: every unit quiet stopped, last first.
STOPPED=()
quiet() {
  # one waiting for its next start (`activating`) would come up in the middle of the renames: it is stopped too. Asked
  # once: between two questions it could come up.
  case "$(systemctl is-active "$1" 2> /dev/null)" in active | activating | reloading | deactivating) ;; *) return 1 ;; esac
  # on the list first, so a run killed from here on is known to have stopped it
  printf 'stopped\t%s\n' "$1" >> "$RENAMING" && { sync "$RENAMING" 2> /dev/null || true; }
  systemctl stop "$1" && STOPPED+=("$1")
}
# A host agent placement() reset (REVIVED) must still be up once started: one failing again names itself.
REVIVED=
resume() {
  local i
  for ((i = ${#STOPPED[@]} - 1; i >= 0; i--)); do systemctl start "${STOPPED[i]}" || true; done
  STOPPED=()
  # systemd calls it active before it can end: asked after a moment
  if [ -n "$REVIVED" ] && sleep 3 && ! systemctl is-active --quiet souls-host.service; then
    echo "placement: warning: souls-host.service is not active after its reset: New world is still not placing (journalctl -u souls-host.service)"
  fi
  REVIVED=
}
# put <new> <live> <prev>: swap, or every rename back, every stopped unit started and the release stopped.
put() { swap "$@" || {
  unswap
  resume
  refuse "release.placement-swap: $2 not renamed into place; every rename is back"
}; }

# waits <sha> <pin>: this placement is not done now, for the reason in WAITS: every unit it stopped runs again.
waits() {
  resume
  rm -f "$RENAMING"
  directory_answers
  echo "warn: release.placement-waits: $WAITS: nothing is replaced and new worlds are made as before, on ${2:0:16}…; to do it later: release.sh placement $1 run"
}

# republish <name> <template> <work> <worldd> <publish-template>: the template seeded again from what it carries (its
# facts, entries, moves, entry point and body catalogue), published as <work>/out/<name> and dry-run forked, all by
# this release's programs.
republish() {
  local name=$1 src=$2 work=$3 w=$4 pub=$5 at=0,0 out opt=()
  [ -f "$src/facts.json" ] || refuse "release.template-unreadable: $name has no facts.json"
  [ ! -d "$src/hatches" ] || refuse "release.template-hatches: $name carries code hatches, which publish-template does not carry"
  mkdir -p "$work/support"
  if [ -f "$src/moves.json" ]; then cp "$src/moves.json" "$work/support/"; fi
  if [ -d "$src/entries" ]; then opt+=(--entries "$src/entries"); fi
  if [ -f "$src/bodies.json" ]; then opt+=(--bodies "$src/bodies.json"); fi
  # entry.json is [x, z] in mm; seed takes metres and truncates, so half a millimetre outward keeps each exact
  if [ -f "$src/entry.json" ]; then
    at=$(node -e 'const [x, z] = JSON.parse(require("fs").readFileSync(process.argv[1], "utf8")), m = (v) => (v + Math.sign(v) / 2) / 1000; process.stdout.write(`${m(x)},${m(z)}`)' "$src/entry.json") ||
      refuse "release.template-unreadable: $name's entry.json"
  fi
  out=$("$w" seed --facts "$src/facts.json" --souls 0 --at "$at" --dir "$work/support" ${opt[@]+"${opt[@]}"} 2>&1) ||
    refuse "release.template-seed: $name: $(tail -1 <<< "$out")"
  if [ -f "$src/entry.json" ] && [ "$(tr -d ' \n' < "$src/entry.json")" != "$(tr -d ' \n' < "$work/support/entry.json")" ]; then
    refuse "release.template-entry: $name's entry point would change"
  fi
  out=$("$pub" "$src/facts.json" "$work/out" --name "$name" --support "$work/support" 2>&1) ||
    refuse "release.template-publish: $name: $(tail -1 <<< "$out")"
  [ -f "$work/out/$name/template" ] || refuse "release.template-publish: $name: publish-template made no $name (one from before #5047 takes no --name)"
  out=$("$w" fork --from "$work/out/$name/ckpt" --template "$work/out/$name" --to "$work/fork" --through "$DRY_RUN_THROUGH" 2>&1) ||
    refuse "release.template-fork: $name: $(tail -1 <<< "$out")"
  echo "placement: $name republished and dry-run forked: $(grep -m1 '^fork:' <<< "$out" || tail -1 <<< "$out")"
}

placement() {
  local sha=${1:-} act=${2:-} cfg=$ETC/placement.json rel lib tpl pin h w next was now names own from t s hold= had plan=() keep=() made=()
  [[ $sha =~ ^[0-9a-f]{40}$ ]] && { [ "$act" = check ] || [ "$act" = run ]; } || die "placement <sha> check|run"
  rel=$DATA/releases/$sha
  [ -f "$rel/manifest.json" ] || refuse "release.not-staged: $sha"
  if [ ! -f "$cfg" ]; then
    echo "placement: no $cfg: this machine makes no new worlds"
    return 0
  fi
  lib=$(conf "$cfg" library) tpl=$(conf "$cfg" templates)
  [ -n "$lib" ] && [ -n "$tpl" ] || refuse "release.placement-config: $cfg names no library or templates"
  RENAMING=$lib/.placement.renaming
  if [ "$act" = check ]; then paused "$sha"; fi
  halted "$act" || return 0
  if [ "$act" = run ]; then directory_start; fi
  if [ "$act" = run ] && [ -f "$rel/moved/placement" ]; then
    if ! systemctl is-active --quiet souls-host.service 2> /dev/null; then
      echo "placement: souls-host.service was not running: started"
      systemctl start souls-host.service || true
      systemctl is-active --quiet souls-host.service 2> /dev/null || refuse "release.host-agent-missing: souls-host.service does not start (journalctl -u souls-host.service)"
    fi
    directory_answers
    echo "placement: already done by this release"
    return 0
  fi
  [ -x "$rel/bin/templates" ] && [ -d "$rel/ops" ] || refuse "release.no-placement: release ${sha:0:12} carries no publish-template or ops/ (staged by an older release-v2)"
  pin=$(conf "$cfg" build)
  # The directory reaches this machine's worlds only through its host agent (#6591), which takes a call only with its key.
  [ -f "$ETC/host.key" ] || refuse "release.host-agent-missing: no $ETC/host.key: the directory reaches no world here (install.sh apply makes it)"
  h=$(artifact "$rel/manifest.json" worldd) w=$WORLDS_ROOT/builds/$h/worldd
  # Made beside the catalogue, never in it (the directory would list a stray folder there), on its disk: each swap
  # below is a rename. Whatever is left of it, or of a new file not renamed into place, goes when this ends.
  next=$(dirname "$tpl")/.templates.next
  # shellcheck disable=SC2064 # these paths, now
  trap "rm -rf '$next' '$lib/.worldd.new' '$lib/.ops.new' '$ETC/.placement.json.new'" EXIT
  rm -rf "$next"
  mkdir -p "$next"
  own=$(repository "$rel")
  # A template with its previous one aside and none in the catalogue: a release from before $RENAMING was stopped between
  # its two renames. The repository's (made each release) goes back; another may have been taken out on purpose.
  for s in "$tpl"/.aside/*/template; do
    t=$(basename "$(dirname "$s")")
    if [[ $t = *.* ]] || [ ! -f "$s" ] || [ -e "$tpl/$t" ]; then continue; fi
    if ! grep -qxF -- "$t" <<< "$own"; then
      echo "warn: release.template-aside: $t is in .aside/ and not in the catalogue (taken out, or a stopped release's): to have it back, move it there"
    elif [ "$act" = check ]; then
      echo "placement: $t: a stopped release left it only in .aside/: run puts it back first"
    else
      mv "$tpl/.aside/$t" "$tpl/$t" || refuse "release.placement-halted: $t could not be put back from .aside/"
      echo "placement: $t: a stopped release left it only in .aside/: put back, then made again below"
    fi
  done
  was=$(catalogue "$tpl")
  # The catalogue's templates, and the repository's own the release carries (E105: `empty`), which are made again from
  # the repository each release, with the release's whole kind library as their entries, whether or not one is there.
  names=$({ awk '{print $1}' <<< "$was"; printf '%s\n' $own; } | awk 'NF' | sort -u | paste -sd ' ' -)
  echo "placement: ${sha:0:12}: worldd ${h:0:16}…, templates: ${names:-none}${own:+ (from the repository: $(paste -sd ' ' - <<< "$own"))}"
  for t in $names; do
    [[ $t != .* ]] || refuse "release.placement-stray: $tpl/$t is listed by the directory as a template no release can name: move it out"
  done
  for t in $own; do
    [[ $t =~ ^[a-z0-9][a-z0-9-]*$ ]] || refuse "release.template-unreadable: the repository's template '$t' is not a name the directory lists"
  done
  for t in $names; do
    if [ -f "$rel/templates/$t/facts.json" ]; then
      # its facts and entry point as the repository has them, its entries the release's kinds (reseed/kinds)
      [ -d "$rel/reseed/kinds" ] || refuse "release.template-unreadable: $t: this release carries no kinds"
      mkdir -p "$next/$t/source"
      cp "$rel/templates/$t/"*.json "$next/$t/source/"
      cp -R "$rel/reseed/kinds" "$next/$t/source/entries"
      # What the repository does not say of it stays the catalogue's: where people arrive, its moves, its bodies. With no
      # entry point from either it is not made: a new world of it would start at 0, 0 with no bodies.
      from=$tpl/$t
      for s in "$tpl/.aside/$t" "$tpl/.aside/$t.own"; do [ -d "$from" ] || from=$s; done
      for s in entry.json moves.json bodies.json; do
        if [ ! -f "$next/$t/source/$s" ] && [ -f "$from/$s" ]; then cp "$from/$s" "$next/$t/source/$s"; fi
      done
      if [ ! -f "$next/$t/source/entry.json" ]; then
        echo "warn: release.template-entry: $t: neither the repository nor this machine's catalogue says where people arrive in it: not made"
        # left in the catalogue while worldd moves on, it could not be forked any more
        if [ -f "$tpl/$t/template" ]; then hold="$t is in the catalogue and cannot be made again without its entry point"; fi
        continue
      fi
      echo "placement: $t: facts $(node -e "$FACTS" "$tpl/$t/facts.json" "$next/$t/source/facts.json" || echo 'not counted')"
      republish "$t" "$next/$t/source" "$next/$t" "$w" "$rel/bin/templates"
    else
      republish "$t" "$tpl/$t" "$next/$t" "$w" "$rel/bin/templates"
    fi
    made+=("$t")
  done
  names=${made[*]-}
  cmp -s "$w" "$lib/worldd" || plan+=("the library's worldd")
  diff -rq "$rel/ops" "$lib/ops" > /dev/null 2>&1 || plan+=("its ops/")
  [ "$pin" = "$h" ] || plan+=("the pin (was ${pin:0:16}…)")
  for t in $names; do plan+=("$t"); done
  if [ "$act" = check ]; then
    if [ -n "$hold" ]; then echo "placement: run would wait: $hold; check only, nothing changed"
    else
      supports_ahead "$rel"
      echo "placement: run would rename into place: ${plan[*]:-nothing}; check only, nothing changed"
    fi
    return 0
  fi
  if [ -n "$hold" ]; then
    WAITS=$hold
    waits "$sha" "$pin"
    return 0
  fi
  # Everything made and checked first.
  if ! cmp -s "$w" "$lib/worldd"; then install -m 755 "$w" "$lib/.worldd.new"; fi
  if ! diff -rq "$rel/ops" "$lib/ops" > /dev/null 2>&1; then
    rm -rf "$lib/.ops.new"
    cp -R "$rel/ops" "$lib/.ops.new"
    chmod -R u=rwX,go=rX "$lib/.ops.new"
  fi
  if [ "$pin" != "$h" ]; then node -e "$PIN" "$cfg" "$h" "$ETC/.placement.json.new"; fi
  for t in $names; do chmod -R u=rwX,go=rX "$next/$t/out/$t"; done
  # The first copy is kept for good, as it was, by the first of these releases, for one that wants it back: .aside/<name>
  # holds only the last release's. Once the repository's facts have been placed (.<name>.exported), the catalogue's is no
  # longer that one and is never kept in its place.
  for t in "${FIRST_KEPT[@]}"; do
    [ -d "$next/$t/out/$t" ] || continue
    if [ ! -e "$lib/.$t.exported" ]; then
      if [ -d "$tpl/$t" ] && [ ! -d "$tpl/.aside/$t.own" ]; then
        cp -Rp "$tpl/$t" "$next/$t.own" || refuse "release.template-own: it could not be copied to keep; nothing renamed"
        keep+=("$t")
      fi
      if [ -f "$rel/templates/$t/facts.json" ]; then echo "${sha:0:12} first placed the repository's $t" > "$next/$t.exported"; fi
    elif [ -f "$rel/templates/$t/facts.json" ] && [ ! -d "$tpl/.aside/$t.own" ]; then
      echo "warn: release.template-own: $t: the one kept is gone, and the catalogue's is the repository's by now: none is kept in its place"
    fi
  done
  now=$(for t in $names; do echo "$t $(hash "$next/$t/out/$t/template")"; done)
  # Then the renames, back to back, with nothing creating: no placement starts, one already placing finishes (a template
  # renamed under its fork would leave that world half made), and the directory, which takes a create under the lineage
  # it read at its start, is down until it reads the new catalogue (a create under the old lineage is refused for good).
  # The host agent (#6591) places the directory's creates and runs the library's ops/. While $RENAMING stands it refuses
  # new placements and goes on with the rest, writing tokens among it (#9694); after the renames it restarts once, on the
  # new ops/. One from before that does not know the pause is stopped for the renames instead.
  # The release's host agent unit (units.tar) is laid first, so the stop below waits for a placement in flight
  # (KillMode=mixed, TimeoutStopSec) on a machine installed before it; the previous one is kept in the release's prev/.
  mkdir -p "$rel/units" "$rel/prev"
  tar --no-same-owner -xf "$WORLDS_ROOT/builds/$(artifact "$rel/manifest.json" units.tar)/units.tar" -C "$rel/units"
  if [ -f "$rel/units/souls-host.service" ] && ! cmp -s "$rel/units/souls-host.service" "$UNITS/souls-host.service"; then
    if [ -f "$UNITS/souls-host.service" ]; then cp -p "$UNITS/souls-host.service" "$rel/prev/souls-host.service"; fi
    install -m 644 "$rel/units/souls-host.service" "$UNITS/.souls-host.service.new"
    mv "$UNITS/.souls-host.service.new" "$UNITS/souls-host.service"
    systemctl daemon-reload
    echo "placement: souls-host.service's unit is the release's"
  fi
  # The day's usage counts (#8161): its two units as the release carries them, and its timer enabled and started, so
  # each release keeps the daily file running (its scripts come with ops/, renamed in below). A failure only warns.
  local laid=()
  for t in souls-usage.service souls-usage.timer; do
    if [ -f "$rel/units/$t" ] && ! cmp -s "$rel/units/$t" "$UNITS/$t"; then
      if install -m 644 "$rel/units/$t" "$UNITS/.$t.new" && mv "$UNITS/.$t.new" "$UNITS/$t"; then laid+=("$t"); else echo "warn: release.usage-unit: $t not laid"; fi
    fi
  done
  if [ ${#laid[@]} -gt 0 ]; then
    systemctl daemon-reload || true
    echo "placement: ${laid[*]}: the release's units"
  fi
  if [ -f "$UNITS/souls-usage.timer" ] && ! systemctl is-active --quiet souls-usage.timer 2> /dev/null; then
    systemctl enable --now --quiet souls-usage.timer && echo "placement: souls-usage.timer enabled and started" \
      || echo "warn: release.usage-timer: souls-usage.timer did not start (journalctl -u souls-usage.timer)"
  fi
  # One that ends at each start (waiting for its next, or given up by systemd) never stops the release that may mend it.
  local ends=
  case "$(systemctl is-active souls-host.service 2> /dev/null)" in failed | activating) ends=1 ;; esac
  # A host agent that was never started is started now; one that does not come up stops the release, nothing renamed.
  if [ -z "$ends" ] && ! systemctl is-active --quiet souls-host.service 2> /dev/null; then
    echo "placement: souls-host.service was not running: enabled and started"
    systemctl enable --now souls-host.service || true
    systemctl is-active --quiet souls-host.service 2> /dev/null \
      || refuse "release.host-agent-missing: souls-host.service does not start (journalctl -u souls-host.service); nothing renamed"
  fi
  # Every world there is is asked for: its support in the bucket, or the template it was made from stays. The whole
  # placement waits, not one template: worldd forks only its own build's. This can take minutes, so it comes before the
  # pause; the list of worlds is read first, so one made during it is seen below.
  had=$(every_world)
  support_ship "$rel"
  if ! supported "$rel"; then
    waits "$sha" "$pin"
    return 0
  fi
  # One that ends at each start may answer in the moment it runs; it would not be there to say that it has finished.
  if [ -z "$ends" ] && [ -n "$(host_placing)" ]; then
    # on the list, so a run killed from here on is known to have paused it, and the next restarts it
    KEPT=1
    printf 'stopped\tsouls-host.service\n' >> "$RENAMING"
    sync "$RENAMING" 2> /dev/null || true
    echo "placement: new worlds are paused; souls-host.service goes on with the rest"
  else
    quiet souls-host.service || true
  fi
  # A host agent failed by systemd's start limit is cleared here and started again with the others, so each release
  # leaves New world placing.
  if systemctl is-failed --quiet souls-host.service 2> /dev/null; then
    echo "placement: souls-host.service had failed (New world was not placing): reset, started again with the others"
    printf 'stopped\tsouls-host.service\n' >> "$RENAMING"
    systemctl reset-failed souls-host.service || true
    STOPPED+=(souls-host.service)
    REVIVED=1
  elif [ -n "$ends" ]; then
    echo "placement: souls-host.service ended at each start (New world was not placing): stopped, started again with the others"
    REVIVED=1
  fi
  if ! placed; then
    resume
    rm -f "$RENAMING"
    refuse "release.placement-busy: ${KEPT:+the host agent or }souls-place.service was still placing a world after ${RELEASE_PLACE_WAIT_S:-300} s; nothing renamed"
  fi
  # Nothing makes a world now. One made since the list was read has not been asked for: now it is, with little time.
  s=$(but "$(every_world)" "$had")
  if [ -n "$s" ]; then
    SUPPORT_WITHIN_S=$SUPPORT_PAUSED_S
    # shellcheck disable=SC2086 # one instance a word
    support_ship "$rel" $s
    # shellcheck disable=SC2086
    if ! supported "$rel" $s; then
      waits "$sha" "$pin"
      return 0
    fi
  fi
  if [ "$now" != "$was" ] && grep -qw directory <<< " $SERVICES "; then quiet souls-directory.service || true; fi
  [ ${#STOPPED[@]} = 0 ] || echo "placement: ${STOPPED[*]} stopped for the renames"
  mkdir -p "$tpl/.aside"
  if [ -f "$lib/.worldd.new" ]; then put "$lib/.worldd.new" "$lib/worldd" "$lib/.worldd.prev"; fi
  if [ -d "$lib/.ops.new" ]; then put "$lib/.ops.new" "$lib/ops" "$lib/.ops.prev"; fi
  if [ -f "$ETC/.placement.json.new" ]; then put "$ETC/.placement.json.new" "$cfg" "$ETC/.placement.json.prev"; fi
  for t in "${FIRST_KEPT[@]}"; do
    if [ -d "$next/$t.own" ]; then put "$next/$t.own" "$tpl/.aside/$t.own" "$tpl/.aside/.$t.own.prev"; fi
    if [ -f "$next/$t.exported" ]; then put "$next/$t.exported" "$lib/.$t.exported" "$lib/.$t.exported.prev"; fi
  done
  for t in $names; do put "$next/$t/out/$t" "$tpl/$t" "$tpl/.aside/$t"; done
  host_again
  resume
  echo "placement: renamed into place: ${plan[*]:-nothing}"
  for t in ${keep[@]+"${keep[@]}"}; do echo "placement: $t: the first one is kept for good in .aside/$t.own"; done
  if [ "$now" = "$was" ]; then
    echo "placement: the catalogue the directory reads is unchanged: not restarted"
    directory_answers
  elif ! directory_here; then
    echo "placement: no directory runs here: none to restart"
  elif ! s=$(answers 401 -X POST "$(directory_url)/v1/account/session"); then
    echo "placement: souls-directory.service answered $s, not 401: the previous worldd, ops/, pin and templates go back"
    # nothing creates while they do: the host agent still refuses to (or is stopped again), and the directory is stopped
    [ -n "$KEPT" ] || quiet souls-host.service || true
    # an agent that ran through the pause holds none, and may be down on the new ops/: it is not waited for
    KEPT='' placed || true
    quiet souls-directory.service || true
    unswap
    host_again
    resume
    refuse "release.placement-directory-unhealthy: souls-directory.service answered $s, not 401, on the republished catalogue; the previous one is back"
  else
    echo "placement: souls-directory.service reads the new catalogue and answers 401"
  fi
  # The list goes first: a run stopped here is done again, never undone once it is recorded as done.
  rm -f "$RENAMING"
  touch "$rel/moved/placement"
  echo "placement: new worlds are made on ${h:0:16}…"
}

news() {
  local sha=$1 version=$2 link=$3 date=$4 rel=$DATA/releases/$1 w f=$DATA/news.jsonl
  [ -f "$rel/manifest.json" ] || refuse "release.not-staged: $sha"
  # Only what is live is announced: every world this release moved and none rolled back.
  # A world the move left as it is, not serving before it (#7527), is named, and the release is announced without it.
  for w in $(worlds); do
    [ ! -f "$rel/moved/$w" ] || continue
    if [ -f "$rel/left/$w" ]; then echo "news: $w $(cat "$rel/left/$w")"; continue; fi
    refuse "release.not-live: $w is not on ${sha:0:12}"
  done
  if [ -f "$f" ] && grep -qF "\"link\":\"$link\"" "$f"; then
    echo "news: already has $link"
    return 0
  fi
  { [ ! -f "$f" ] || cat "$f"; printf '{"kind":"release","version":"%s","commit":"%s","date":"%s","link":"%s"}\n' "$version" "$sha" "$date" "$link"; } > "$f.new"
  mv "$f.new" "$f"
  echo "news: one entry, $link"
}

# In a checkout of main whose origin is the repository: each of the three only when it is not there yet.
publish() {
  local version=$1 sha=$2 date=$3 tag=v$1 at shipped f tmp branch compile
  compile=${RELEASE_COMPILE:-$(dirname "$0")/../../../../tools/changelog/compile.mjs}
  git fetch -q origin main "+refs/tags/$tag:refs/tags/$tag" 2> /dev/null || git fetch -q origin main
  at=$(git rev-parse -q --verify "refs/tags/$tag^{commit}" || true)
  if [ -n "$at" ] && [ "$at" != "$sha" ]; then refuse "release.tag-elsewhere: $tag is at ${at:0:12}, not ${sha:0:12}"; fi
  if [ -n "$at" ]; then
    echo "publish: tag $tag already at ${sha:0:12}"
  else
    git tag -a "$tag" "$sha" -m "Souls $version"
    git push -q origin "$tag"
    echo "publish: tagged $tag at ${sha:0:12}"
  fi
  branch=release/changelog-$version
  # Read whole, not piped into grep -q: under pipefail git show, cut off when grep stops at the first match, would fail
  # the test and the changelog would be opened again (#4954).
  if grep -q "^## $version " <<< "$(git show origin/main:CHANGELOG.md 2> /dev/null || true)"; then
    echo "publish: CHANGELOG.md on main already has $version"
  elif [ -n "$(git ls-remote --heads origin "$branch")" ]; then
    echo "publish: the changelog's branch $branch is already there"
  else
    shipped=$(git ls-tree --name-only "$sha" changes/ | grep -vE '^changes/(README|_template)\.md$' | grep -E '\.md$' || true)
    tmp=$(mktemp -d)
    mkdir -p "$tmp/changes"
    for f in $shipped; do git show "$sha:$f" > "$tmp/$f"; done
    git show origin/main:CHANGELOG.md > "$tmp/CHANGELOG.md" 2> /dev/null || true
    node "$compile" --root "$tmp" --version "$version" --date "$date" --notes "$tmp/notes.md" > /dev/null
    git checkout -q -B "$branch" origin/main
    cp "$tmp/CHANGELOG.md" CHANGELOG.md
    for f in $shipped; do git rm -q --ignore-unmatch "$f"; done
    git add CHANGELOG.md
    git commit -q -m "release: changelog for $version" -m "Folds the shipped changes/ fragments into CHANGELOG.md ($tag at ${sha:0:12})."
    git push -q -u origin "$branch"
    echo "publish: the changelog's section for $version on $branch"
    if [ "${RELEASE_GH:-1}" = 1 ]; then
      gh release view "$tag" > /dev/null 2>&1 || gh release create "$tag" --verify-tag --title "Souls $version" --notes-file "$tmp/notes.md"
      GH_TOKEN=${PR_TOKEN:-${GH_TOKEN:-}} gh pr create --base main --head "$branch" --label no-changelog \
        --title "release: changelog for $version" --body "Folds the fragments shipped in $tag (${sha:0:12}) into CHANGELOG.md. Created by release-v2.yml."
    fi
    rm -rf "$tmp"
  fi
}

# What a run prints is public (its log and its summary), so a command `remote` runs on the machine prints through here:
# no world, folder, host, address or port of the machine. A world is `[world]`, a run of them `[3 worlds]`, another id
# `[id]`, a path its last name only. Lines about worlds that then read the same are one line with its count, `(3 worlds)`.
# What a build said on its scratch copy, which a refusal ends with, is left out whole: it may hold a world's words.
# <file>, when given, gets each line as it was (0600, the last 20,000 lines): both are read there, on the machine.
# One line is let through: the front door's install command, for a person to run as docs/release.md writes it.
# The commands themselves are free to name a world: nothing they print reaches the log another way.
public() {
  local keep=/dev/null u=-u id='[0-9a-f]{32}' n e=() end='([^A-Za-z0-9.-]|$)'
  local shown='sudo bash /usr/local/lib/souls/proxy/frontdoor-install.sh'
  if [ -n "${1:-}" ] && (umask 077 && { tail -n 20000 "$1" 2> /dev/null || true; date -u '+== %FT%TZ'; } > "$1.new" && mv "$1.new" "$1") 2> /dev/null; then keep=$1; fi
  sed -u p < /dev/null > /dev/null 2>&1 || u=-l
  e+=(-e 's# \((the copy|it) said: .*\)# (what the copy said is kept on the machine)#')
  # a world's folder under a name of its own, not lineage-zone-generation
  for n in $(every_world); do
    if [ ${#n} -ge 8 ] && [[ $n =~ ^[A-Za-z0-9._-]+$ ]]; then e+=(-e "s#${n//./\\.}#[world]#g"); fi
  done
  e+=(-e "s#$id-$id-[0-9]+#[world]#g" -e "s#[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}#[id]#g")
  # twice: two ids side by side share the character between them
  for n in 1 2; do e+=(-e "s#(^|[^0-9A-Za-z])$id([^0-9A-Za-z]|\$)#\1[id]\2#g"); done
  e+=(-e "s#$shown#<front door install>#g")
  for n in "$ETC" "$LIB" "$DATA" "$WORLDS_ROOT" "$UNITS" "$CADDY_ETC"; do
    if [[ $n =~ ^/[A-Za-z0-9/._-]+$ ]]; then e+=(-e "s#${n//./\\.}/([^][:space:]\"'\`(),;:]+/)*##g" -e "s#${n//./\\.}([^A-Za-z0-9._-]|\$)#${n##*/}\1#g"); fi
  done
  e+=(-e "s#(^|[^][A-Za-z0-9_.<>/-])/(etc|var|usr|srv|opt|home|root|tmp|mnt|media|run|data|proc|private|Users|Volumes)/([^][:space:]\"'\`(),;:/]+/)*#\1#g")
  for n in $(hostname -f 2> /dev/null || true) $(hostname 2> /dev/null || true) $(hostname -s 2> /dev/null || true); do
    if [ ${#n} -ge 3 ] && [ "$n" != localhost ] && [[ $n =~ ^[A-Za-z0-9.-]+$ ]]; then e+=(-e "s#(^|[^A-Za-z0-9.-])${n//./\\.}$end#\1<host>\2#g"); fi
  done
  # addresses (an IPv6 one has `::` or four groups, which a time of day has not), then hosts, then ports
  e+=(-e 's#[0-9]{1,3}(\.[0-9]{1,3}){3}(/[0-9]{1,2})?(:[0-9]+)?#<address>#g'
    -e 's#(^|[^0-9A-Za-z[])\[?([0-9A-Fa-f]{1,4}:){3,7}[0-9A-Fa-f]{1,4}\]?(:[0-9]+)?(/[0-9]{1,3})?#\1<address>#g'
    -e 's#(^|[^0-9A-Za-z[])\[?(([0-9A-Fa-f]{1,4}:)+:([0-9A-Fa-f]{1,4}(:[0-9A-Fa-f]{1,4})*)?|::[0-9A-Fa-f]{1,4}(:[0-9A-Fa-f]{1,4})*)\]?(:[0-9]+)?(/[0-9]{1,3})?#\1<address>#g'
    -e 's#([a-z][a-z0-9+.-]*://)([^@/[:space:]]*@)?[A-Za-z0-9._-]+(:[0-9]+)?#\1<host>#g'
    -e 's#[A-Za-z0-9_.-]+@[A-Za-z0-9-]+(\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}#<host>#g'
    -e "s#[A-Za-z0-9-]+(\.[A-Za-z0-9-]+)+\.(com|net|org|io|dev|art|game|cloud|local|lan|internal|home|localdomain|ts)(:[0-9]+)?$end#<host>\4#g"
    -e "s#[A-Za-z0-9-]+\.(local|lan|internal|home|localdomain)(:[0-9]+)?$end#<host>\3#g"
    -e 's#[A-Za-z][A-Za-z0-9.-]*:[0-9]{2,5}([^0-9]|$)#<host>:<port>\1#g'
    -e 's#([Pp]ort[ =:]+)[0-9]{2,5}#\1<port>#g'
    -e "s#<front door install>#$shown#g")
  # each line hidden, then the same line as it was: how many worlds a hidden line stands for
  tee -a "$keep" | LC_ALL=C sed $u -E -e h "${e[@]}" -e G | LC_ALL=C awk -v kept="$([ "$keep" = /dev/null ] || echo "${keep##*/}")" '
    function flush(  i) {
      for (i = 1; i <= k; i++) print order[i] (c[order[i]] > 1 ? " (" c[order[i]] " worlds)" : "")
      split("", c); split("", seen); k = 0
    }
    function runs(s,  t, m) {
      while (match(s, /\[world\]([ ,]+\[world\])+/)) {
        m = substr(s, RSTART, RLENGTH); t = t substr(s, 1, RSTART - 1)
        s = substr(s, RSTART + RLENGTH); t = t "[" gsub(/\[world\]/, "", m) " worlds]"
      }
      return t s
    }
    NR % 2 { shown = $0; next }
    shown != $0 { hid = 1 }
    index(shown, "[world]") { shown = runs(shown); if (!(shown in c)) order[++k] = shown; if (!((shown, $0) in seen)) c[shown]++; seen[shown, $0] = 1; next }
    { flush(); print shown; fflush() }
    END { flush(); if (hid && kept != "") print "names: hidden here ([world], [id], <host>, <address>); each line as it was is in " kept " on the machine" }'
}

remote() {
  local target=${RELEASE_TARGET:?set RELEASE_TARGET to the machine} cmd
  local ssh=${RELEASE_SSH:-ssh -o BatchMode=yes -o ConnectTimeout=20}
  if [ "$1" = stage ]; then
    [ -f "$2/manifest.json" ] || die "remote stage <bundle>"
    cmd="set -e; d=\$(mktemp -d); trap 'rm -rf \"\$d\"' EXIT; tar -xzf - -C \"\$d\"; RELEASE_LOG=public bash \"\$d/release.sh\" stage \"\$d\""
    # shellcheck disable=SC2086 # RELEASE_SSH is a command with its options
    COPYFILE_DISABLE=1 tar -C "$2" -czf - . | $ssh "$target" "$cmd" 2>&1 | public
  else
    # this file, fed to bash on the machine, which hides its names there (`public`); here ssh's own words are hidden.
    # The front door's choice (#6558) goes with it
    local with=
    if [ -n "${RELEASE_FRONT_DOOR:-}" ]; then
      case $RELEASE_FRONT_DOOR in
        install | compare) with="RELEASE_FRONT_DOOR=$RELEASE_FRONT_DOOR " ;;
        # a mistyped choice never stops the move before anything moves: it compares, and says so
        *)
          echo "warn: release.front-door: RELEASE_FRONT_DOOR is '$RELEASE_FRONT_DOOR', not install or compare: compare" >&2
          with="RELEASE_FRONT_DOOR=compare "
          ;;
      esac
    fi
    # why the release goes on although a unit could not start again (can_read)
    local why
    why=$(tr -s '[:space:]' ' ' <<< "${RELEASE_READS_ANYWAY:-}" | sed 's/^ //; s/ $//')
    [ -z "$why" ] || with+="RELEASE_READS_ANYWAY=$(printf %q "$why") "
    # shellcheck disable=SC2086
    $ssh "$target" "RELEASE_LOG=public ${with}bash -s -- $(printf '%q ' "$@")" < "$0" 2>&1 | public
  fi
}

# alone <command> [args]: a command that changes the worlds or New world holds $WORLDS_ROOT/release.lock from its first
# line to its last, so nothing else on the machine (an operator's archive) works on a world meanwhile: it asks
# `flock -n -s <the file> true`, which exits 1 while a release holds it. A second release is refused, after 5 s.
# `placement check` holds it shared, beside other work of that kind: it uses the folder a run makes its templates in, so
# it is refused while a release is at work, and a release while it is.
# The file is held by a process of its own that ends within half a second of this one, however this one ends, and is
# given to no other: a program that outlives the run (one that hangs, a unit it started) can never hold it.
alone() {
  local me got how=-x
  [ "$1 ${2:-}" != "rollback check" ] || return 0
  case "$1 ${3:-}" in "move "* | "rollback "* | "placement run" | "reseed run" | "reseed-undo run") ;; "placement check") how=-s ;; *) return 0 ;; esac
  command -v flock > /dev/null || return 0
  mkdir -p "$WORLDS_ROOT"
  me=$(exec sh -c 'echo $PPID') # this shell, which is not $$ in a pipe
  read -r got < <(
    trap '' HUP INT TERM PIPE
    { true >> "$WORLDS_ROOT/release.lock"; } 2> /dev/null || { echo shut; exit 0; }
    exec 9>> "$WORLDS_ROOT/release.lock"
    if ! flock "$how" -w 5 9; then echo busy; exit 0; fi
    echo held
    exec < /dev/null > /dev/null 2>&1
    while kill -0 "$me"; do sleep 0.5 9>&-; done
  ) || true
  case $got in
    held) ;;
    busy) refuse "release.running: a release is at work here, or a check or an operator's work on a world: it holds release.lock: nothing changed; run this again when it has ended (who: fuser -v $WORLDS_ROOT/release.lock)" ;;
    *) refuse "release.lock-shut: $WORLDS_ROOT/release.lock cannot be opened or locked: nothing changed" ;;
  esac
}

main() {
  local cmd=${1:-}
  [ $# = 0 ] || alone "$@"
  shift || true
  case $cmd in
    checks | bundle | stage | verify | reads | move | bodies | appearance | stream | mailbox | inbox | rollback | reseed | placement | news | publish | remote) "$cmd" "$@" ;;
    reseed-undo) reseed_undo "$@" ;;
    front-door) front_door "$@" ;;
    eden-alias) eden_alias "$@" ;;
    entries) library "$@" ;;
    *) die "checks|bundle|publish|remote|stage|verify|reads|move|bodies|appearance|stream|mailbox|inbox|eden-alias|front-door|entries|rollback|reseed|reseed-undo|placement|news (see the top of this file)" ;;
  esac
}

# RELEASE_LOG=public (remote): what the command prints goes to a public log
if [ "${RELEASE_LOG:-}" = public ]; then unset RELEASE_LOG; main "$@" 2>&1 | public "$ETC/release-log.txt"; else main "$@"; fi
