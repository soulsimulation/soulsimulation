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
#                 `boot` and `header` are its pinned build's). That fork is used only for a world whose own support
#                 is not in the bucket (#9580: a world ships its `boot`, `entries/` and the rest with its stores from
#                 its first start on a build that does, and the restore then takes those and needs no template). A
#                 release may have changed the template since the world was made: `ops world-restore` checks the
#                 fork as the world's start does (its `boot` names the world's own facts, kinds and files) and
#                 refuses, leaving nothing. The way back then is that world's support given by hand, as below.
#   by hand:      --instance and --support, for any world: the support folder is used as given, and the bucket's
#                 copy of the world's support is left alone (a created world's is still checked as its start does).
#   an imported world (Eden, not in the list): --instance and --support, the folder a first `ops world-restore
#                 <instance> --to <scratch>` with no --from writes: it has the world's own support from the bucket, its
#                 kept entries with it. A seed only when the bucket holds none (restore.md, "An imported world").
#   --store       the world's store, else $WORLDD_STORE or $DIRECTORY_STORE_URL; a read-only key is enough.
#   --ops         the release's `ops` (not in the install bundle): default this checkout's v2/target/release/ops,
#                 from `cargo build -p ops --release` at the release's commit.
#
# Who claims is decided by how the folder is started, not here: `env -u SOULS_BACKUP_URL -u WORLDD_STORE -u
# DIRECTORY_STORE_URL worldd serve --dir <folder>` is a drill copy that claims and ships nothing (with SOULS_BACKUP_URL
# left set it ships its stores over a running world's: restore.md); started by its unit with the store, it takes the
# next epoch and the store refuses the old writer. Never run this against production's folder or with a key that can
# write production's bucket in a drill. The folder is left for the operator to place (its owner, its units:
# place-world.sh --resume --data-only).
set -euo pipefail

die() {
  echo "world-restore: $*" >&2
  exit 2
}
usage() { sed -n '2,37s/^# \{0,1\}//p' "$0"; }

[ "${1:-}" != --help ] && [ "${1:-}" != -h ] || { usage; exit 0; }
SLUG=${1:-}
[ -n "$SLUG" ] && [ "${SLUG#-}" = "$SLUG" ] || { usage >&2; exit 2; }
shift
LIB=/usr/local/lib/souls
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
  SCRATCH=$(mktemp -d "${TMPDIR:-/tmp}/world-restore.XXXXXX")
  # The template's fork, for a world whose own support is not in the bucket (#9580). Without one (no template, no
  # worldd, or this worldd does not fork it) the restore runs on the bucket alone and says below what it lacks.
  NOFORK=''
  if [ ! -d "$TEMPLATES/$TEMPLATE" ]; then
    NOFORK="no template $TEMPLATE in $TEMPLATES"
  elif [ ! -x "$WORLDD" ]; then
    NOFORK="no worldd at $WORLDD (--worldd)"
  elif "$WORLDD" fork --from "$TEMPLATES/$TEMPLATE/ckpt" --template "$TEMPLATES/$TEMPLATE" --to "$SCRATCH/fork" \
    --through "$CREATOR" --scope "$LINEAGE" > /dev/null; then
    SUPPORT=$SCRATCH/fork
  else
    NOFORK="the template's fork failed"
  fi
fi
[[ "$INSTANCE" =~ ^[0-9a-f]{32}-[0-9a-f]{32}-[0-9]+$ ]] || die "no valid world instance: --instance"
[ -n "$ROW" ] || [ -d "$SUPPORT" ] || die "no support folder: $SUPPORT"
TO=$ROOT/worlds/$INSTANCE
[ ! -e "$TO" ] || [ -z "$(ls -A "$TO")" ] || die "$TO is not empty: a restore never writes over a world"

# Written beside its place and moved in only once checked, so a refused restore leaves nothing to clear.
STAGE=$ROOT/worlds/.restoring-$INSTANCE
[ ! -e "$STAGE" ] || die "$STAGE is there: a restore is running, or one was cut off. If none is running, move it aside (mv $STAGE $STAGE.cut-off), run this again, and leave it until the world runs"
# Whether the stage is another restore's by now: this one's was moved aside, and the mark is of the one that writes there.
other_stage() { [ -e "$STAGE/restore-unfinished" ]; }
# A support given by hand is used as given (--from-only); a created world's fork only when the bucket holds no support
# of the world's own, and then only if it fits (ops world-restore checks it as the world's start does, #9580).
FROM=()
if [ -n "$ROW" ]; then
  [ -z "$SUPPORT" ] || FROM=(--from "$SUPPORT")
else
  FROM=(--from "$SUPPORT" --from-only)
fi
OUT=$("$OPS" world-restore "$INSTANCE" --to "$STAGE" ${FROM[@]+"${FROM[@]}"} --store "$STORE" 2>&1) || {
  # What it wrote it has taken away itself, and only that.
  printf '%s\n' "$OUT" >&2
  [ -z "${NOFORK:-}" ] || echo "world-restore: $NOFORK" >&2
  if grep -q 'restore-support-mismatch' <<< "$OUT" && [ -n "$ROW" ]; then
    WHY="there is no fork of $TEMPLATE to use instead"
    if [ -n "$SUPPORT" ]; then
      # A fork by another build than the world's is not its support either: say that first, as before.
      PINNED=$(printf '%s\n' "$OUT" | sed -n 's/.*the directory pins build \([0-9a-f]*\).*/\1/p' | head -1)
      USED=1220$( (command -v sha256sum > /dev/null && sha256sum "$WORLDD" || shasum -a 256 "$WORLDD") | cut -c1-64)
      [ -z "$PINNED" ] || [ "$PINNED" = "$USED" ] ||
        die "the directory pins build $PINNED and the fork used $USED: run again with --worldd $ROOT/builds/$PINNED/worldd"
      WHY="the $TEMPLATE in $TEMPLATES is not the one $SLUG was made from"
    fi
    die "$WHY, and the bucket holds no support of its own that fits: nothing is restored. Give its support by hand: a fork of $TEMPLATE as its release made it, by that release's worldd (worldd fork --from <template>/ckpt --template <template> --to <folder> --through $CREATOR --scope $LINEAGE), then --instance $INSTANCE --support <folder>. If the template its release made does not fit either, the world's facts or header in the bucket are what is wrong"
  fi
  die "ops world-restore refused"
}
printf '%s\n' "$OUT"
# The world's own support came back from its stores: the template's fork was not used, and no build made it.
OWN=''
! grep -q "^support: the world's own" <<< "$OUT" || OWN=1
if [ -n "$ROW" ] && [ -z "$OWN" ] && [ -z "$SUPPORT" ]; then
  other_stage || rm -rf "$STAGE"
  die "the bucket holds no support of $SLUG's own (it has not started on a build that ships it), and $NOFORK"
fi
if [ -n "$ROW" ] && [ -z "$OWN" ]; then
  PINNED=$(printf '%s\n' "$OUT" | sed -n 's/^world-restore: .*, build \([0-9a-f]*\)$/\1/p')
  USED=1220$( (command -v sha256sum > /dev/null && sha256sum "$WORLDD" || shasum -a 256 "$WORLDD") | cut -c1-64)
  if [ "$PINNED" != "$USED" ]; then
    other_stage || rm -rf "$STAGE"
    die "the directory pins build $PINNED and the fork used $USED: run again with --worldd $ROOT/builds/$PINNED/worldd"
  fi
fi
! other_stage || die "$STAGE is another restore's by now: this one's folder was moved aside. Wait for that one to end"
[ ! -e "$TO" ] || rmdir "$TO" || die "$TO is not empty: a restore never writes over a world"
mv "$STAGE" "$TO"
echo "world-restore: $SLUG restored to $TO; start it by its unit to take it over, or as a drill copy that ships nothing: env -u SOULS_BACKUP_URL -u WORLDD_STORE -u DIRECTORY_STORE_URL worldd serve --dir $TO"
