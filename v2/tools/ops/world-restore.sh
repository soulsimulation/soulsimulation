#!/usr/bin/env bash
# A placed world's folder rebuilt from the bucket alone (#6590), the operator's step: finds the world's instance for its
# slug in the restored world list, makes the support files the release's bundle gives it, and runs
# `ops world-restore`, which writes <data root>/worlds/<instance>/ from the bucket (read only) and starts nothing.
# Runbook: v2/docs/runbook/restore.md ("The one command"); the drill on a blank machine is #6533, a cold move #6542.
#
#   bash world-restore.sh <slug> --to <data root> [--instance <instance> --support <folder>] [--store <store>]
#                         [--worldd <path>] [--templates <dir>] [--ops <path>]
#
#   <data root>   the machine's worlds root (WORLDS_ROOT, /var/lib/souls/worlds): the world list is read from its
#                 restored directory/world-list (restore-stores.md first), else from the directory's store
#                 (`supervisor directory-get world-list`); the world is written to <data root>/worlds/<instance>/.
#   a created world (a row of the list): its support is `worldd fork` of its template (<templates>/<template>, default
#                 /usr/local/lib/souls/templates) under its own lineage and creator, by --worldd (default
#                 /usr/local/lib/souls/worldd), which must be the build the directory pins for it: the restore says
#                 that build, and this refuses when they differ, naming <data root>/builds/<pinned>/worldd (a fork's
#                 `boot` and `header` are its pinned build's). The template must be the one the world was made from
#                 (#9562): a release can have changed it since. Those tried are <templates>/<template>, then the
#                 previous ones a release keeps (<templates>/.aside/<template>*), and the one taken is the one whose
#                 `boot` names the world's own facts and kinds (restore-support.mjs). With none, or when the bucket
#                 holds no facts of the world's to tell by, it refuses and leaves nothing: it never guesses.
#   an imported world (Eden, not in the list): --instance and --support, a seed on its build of the facts.json the
#                 bucket holds (#7797; restore.md step 5), with its `generation` file when the world has one.
#   --store       the world's store, else $WORLDD_STORE or $DIRECTORY_STORE_URL; a read-only key is enough.
#   --ops         the release's `ops` (not in the install bundle): default this checkout's v2/target/release/ops,
#                 from `cargo build -p ops --release` at the release's commit.
#
# Who claims is decided by how the folder is started, not here: `worldd serve --dir <folder>` with no store is a drill
# copy that claims and ships nothing; started by its unit with the store, it takes the next epoch and the store refuses
# the old writer. Never run this against production's folder or with a key that can write production's bucket in a
# drill. The folder is left for the operator to place (its owner, its units: place-world.sh --resume --data-only).
set -euo pipefail

die() {
  echo "world-restore: $*" >&2
  exit 2
}
usage() { sed -n '2,32s/^# \{0,1\}//p' "$0"; }

[ "${1:-}" != --help ] && [ "${1:-}" != -h ] || { usage; exit 0; }
SLUG=${1:-}
[ -n "$SLUG" ] && [ "${SLUG#-}" = "$SLUG" ] || { usage >&2; exit 2; }
shift
LIB=/usr/local/lib/souls
OUT=''
ROOT='' INSTANCE='' SUPPORT='' STORE='' WORLDD=$LIB/worldd TEMPLATES=$LIB/templates OPS=$(cd "$(dirname "$0")/../.." && pwd)/target/release/ops
while [ $# -gt 0 ]; do
  case "$1" in
    --to) ROOT=$2; shift 2 ;;
    --instance) INSTANCE=$2; shift 2 ;;
    --support) SUPPORT=$2; shift 2 ;;
    --store) STORE=$2; shift 2 ;;
    --worldd) WORLDD=$2; shift 2 ;;
    --templates) TEMPLATES=$2; shift 2 ;;
    --ops) OPS=$2; shift 2 ;;
    --help | -h) usage; exit 0 ;;
    *) die "unknown argument $1" ;;
  esac
done
[ -n "$ROOT" ] || die "--to <data root> is needed"
[[ "$SLUG" =~ ^[a-z0-9][a-z0-9-]{0,62}$ ]] || die "not a world's slug: $SLUG"
[ -n "$STORE" ] || STORE=${WORLDD_STORE:-${DIRECTORY_STORE_URL:-}}
[ -n "$STORE" ] || die "no store: --store, \$WORLDD_STORE or \$DIRECTORY_STORE_URL"
[ -x "$OPS" ] || die "no ops program at $OPS (--ops)"

ROW=''
if [ -z "$SUPPORT" ]; then
  LIST=$(cat "$ROOT/directory/world-list" 2> /dev/null || "$LIB/supervisor" directory-get world-list) ||
    die "no world list: restore the directory's stores first (restore-stores.md)"
  # name lineage zone creator template of the slug's row.
  ROW=$(printf '%s' "$LIST" | node -e '
    let t = ""; process.stdin.on("data", (d) => (t += d)).on("end", () => {
      const r = (JSON.parse(t).worlds ?? []).find((w) => w.name === process.argv[1]);
      if (r) console.log([r.lineage, r.zone, r.creator, r.template].join(" "));
    });' "$SLUG")
  [ -n "$ROW" ] || die "$SLUG is not in the world list: an imported world takes --instance and --support"
fi

SCRATCH=''
trap '[ -z "$SCRATCH" ] || rm -rf "$SCRATCH"' EXIT
if [ -n "$ROW" ]; then
  read -r LINEAGE ZONE CREATOR TEMPLATE <<< "$ROW"
  INSTANCE=$LINEAGE-${ZONE/:/-}
  [[ "$TEMPLATE" =~ ^[a-z0-9][a-z0-9-]*$ ]] || die "not a template's name: $TEMPLATE"
  [ -x "$WORLDD" ] || die "no worldd at $WORLDD (--worldd)"
  SCRATCH=$(mktemp -d "${TMPDIR:-/tmp}/world-restore.XXXXXX")
fi
[[ "$INSTANCE" =~ ^[0-9a-f]{32}-[0-9a-f]{32}-[0-9]+$ ]] || die "no valid world instance: --instance"
[ -n "$ROW" ] || [ -d "$SUPPORT" ] || die "no support folder: $SUPPORT"
TO=$ROOT/worlds/$INSTANCE
[ ! -e "$TO" ] || [ -z "$(ls -A "$TO")" ] || die "$TO is not empty: a restore never writes over a world"

# Written beside its place and moved in only once checked, so a refused restore leaves nothing to clear.
STAGE=$ROOT/worlds/.restoring-$INSTANCE
[ ! -e "$STAGE" ] || die "$STAGE is there: a restore is running, or one stopped; remove it to run again"
restore() {
  OUT=$("$OPS" world-restore "$INSTANCE" --to "$STAGE" --from "$1" --store "$STORE") || {
    printf '%s\n' "$OUT" >&2
    die "ops world-restore refused"
  }
}
if [ -z "$ROW" ]; then
  restore "$SUPPORT"
  printf '%s\n' "$OUT"
else
  # The template the world was made from (#9562): each tried in turn, a restore kept only when its support is the world's.
  TRIED='' FOUND='' N=0
  for T in "$TEMPLATES/$TEMPLATE" "$TEMPLATES/.aside/$TEMPLATE" "$TEMPLATES/.aside/$TEMPLATE".*; do
    [ -f "$T/template" ] || continue
    N=$((N + 1)) SUPPORT=$SCRATCH/fork.$N
    if ! WHY=$("$WORLDD" fork --from "$T/ckpt" --template "$T" --to "$SUPPORT" --through "$CREATOR" --scope "$LINEAGE" 2>&1 > /dev/null); then
      TRIED+="; $T: this worldd does not fork it ($(tail -1 <<< "$WHY"))"
      continue
    fi
    restore "$SUPPORT"
    # a copy that held no file brought none back: the folder's facts.json is then the fork's own, which fits itself
    if ! grep -Eq '^store facts: [1-9][0-9]* files' <<< "$OUT"; then
      rm -rf "$STAGE"
      die "the bucket holds no facts.json of $SLUG's own, so nothing says which $TEMPLATE it was made from: give its support by hand (--instance $INSTANCE --support <folder>)"
    fi
    PINNED=$(printf '%s\n' "$OUT" | sed -n 's/^world-restore: .*, build \([0-9a-f]*\)$/\1/p')
    USED=1220$( (command -v sha256sum > /dev/null && sha256sum "$WORLDD" || shasum -a 256 "$WORLDD") | cut -c1-64)
    if [ "$PINNED" != "$USED" ]; then
      rm -rf "$STAGE"
      die "the directory pins build $PINNED and the fork used $USED: run again with --worldd $ROOT/builds/$PINNED/worldd"
    fi
    if WHY=$(node "$(dirname "$0")/restore-support.mjs" "$STAGE" "$SUPPORT"); then
      FOUND=$T
      break
    fi
    TRIED+="; $T: ${WHY:-not checked}"
    rm -rf "$STAGE" "$SUPPORT"
  done
  if [ -z "$FOUND" ]; then
    die "missing: the $TEMPLATE that $SLUG was made from (its facts and its kinds) is not in $TEMPLATES or its .aside as one that $WORLDD can fork (it must be the build the directory pins for the world: --worldd); tried${TRIED:- none}"
  fi
  printf '%s\n' "$OUT"
  echo "world-restore: its support is a fork of $FOUND"
fi
[ ! -e "$TO" ] || rmdir "$TO" || die "$TO is not empty: a restore never writes over a world"
mv "$STAGE" "$TO"
echo "world-restore: $SLUG restored to $TO; start it with no store for a drill copy, or by its unit to take it over"
