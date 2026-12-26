#!/usr/bin/env bash
# Brings back a world of release 0.197 or before whose start ends with `text-corrupt`: the file of its words
# (`log.text/text`), or the list of the hidden and erased ones (`log.text/removed`), is damaged. A later release mends
# such files by itself (#9986). Both files only grow and a record keeps its place, so the backup's copy is an earlier
# beginning of the same file: the whole file is that copy, and after it what the world's own file has beyond the copy's
# end. The damaged file is kept. Runbook: v2/docs/runbook/world-restarting.md ("Words that do not read"), which says
# what is lost.
#
#   cargo build --release -p ops        (in v2)
#   bash v2/tools/ops/world-words.sh <world> [--no-copy] [--ops <path>]
#
# As root on the world's machine. It takes the file and the byte from the world's journal, stops the world, reads the
# copy from the bucket (`ops world-restore` into a new folder; the bucket is only read), joins the two and starts it.
#   --no-copy   the copy does not read either: the words from the damaged one on are left out. Never for the list.
#   --ops       another `ops` than this checkout's v2/target/release/ops
. "$(dirname "$0")/world-lib.sh"
world_arg "${1:-}" "mend its damaged file of words from the backup, and start it"
shift
die() { echo "world-words: $*" >&2; exit 1; }
COPY=1 OPS=$HERE/../../target/release/ops
while [ $# -gt 0 ]; do
  case "$1" in
    --no-copy) COPY=''; shift ;;
    --ops) OPS=${2:?--ops <path>}; shift 2 ;;
    *) die "unknown argument $1" ;;
  esac
done
UNIT=worldd@$WORLD AT=$WORLDS_ROOT/worlds/$WORLD
[ "$(id -u)" = 0 ] || die "run it as root"
[ -d "$AT/log.text" ] || die "no words of $WORLD on this machine"
systemctl is-active -q "$UNIT" && die "the world runs: nothing to mend"

# What the world said as it ended, since it last came up: an older line may be about a file mended since.
last() { journalctl -u "$UNIT" -o cat -n 5000 | awk '/^Started /{said=""} /^worldd serve: /{said=$0} END{print said}'; }
damage='text-corrupt: (text|removed): (the )?record at byte ([0-9]+)'
[[ "$(last)" =~ $damage ]] || die "its last start did not end with text-corrupt: nothing changed"
FILE=${BASH_REMATCH[1]} BYTE=${BASH_REMATCH[3]}
echo "damaged: log.text/$FILE at byte $BYTE of $(stat -c %s "$AT/log.text/$FILE")"
AGAIN="words that were erased or hidden would be read again"
[ -n "$COPY" ] || [ "$FILE" = text ] || die "never without a copy for the list: $AGAIN"
[ -z "$COPY" ] || [ -x "$OPS" ] || die "no ops program here: cargo build --release -p ops, or --ops <path>"
[ "${SOULS_OPS_DRY:-}" != 1 ] || { echo "would stop the world, read the backup's copy, join the two and start it"; exit 0; }

# Root's alone, for it holds people's words; beside the worlds, so the last step is a rename.
MEND=$(mktemp -d "${WORLDS_ROOT%/worlds}/words-mend.XXXXXX")
stopped() { rm -rf "$MEND"; die "$* Nothing changed; the world stays stopped."; }
# The places of lost words or lost entries in a file, which an `ops` that mends as it opens leaves (#10058).
filled() { { LC_ALL=C grep -aobF 'souls/text/lost!' "$1" || true; } | sort; }
bash "$HERE/world-stop.sh" "$WORLD" > /dev/null
SIZE=0
if [ -n "$COPY" ]; then
  # With the settings the world's own unit reads, in its order.
  systemd-run --quiet --wait --pipe --collect -p "EnvironmentFile=-$ETC/directory.env" -p "EnvironmentFile=-$ETC/secrets.env" \
    "$OPS" world-restore "$WORLD" --to "$MEND/copy" --from "$AT" > "$MEND/said" 2>&1 || {
    tail -3 "$MEND/said" >&2
    grep -q text-corrupt "$MEND/said" && stopped "The copy does not read either."
    stopped "The world could not be read from the bucket."
  }
  # A filled place that the world's own file doesn't have: the copy was damaged there.
  [ -z "$(comm -23 <(filled "$MEND/copy/log.text/$FILE") <(filled "$AT/log.text/$FILE"))" ] ||
    stopped "The copy does not read either."
  SIZE=$(stat -c %s "$MEND/copy/log.text/$FILE")
fi
cp -p "$AT/log.text/$FILE" "$MEND/damaged"
if [ "$BYTE" -lt "$SIZE" ]; then
  { cat "$MEND/copy/log.text/$FILE"; tail -c "+$((SIZE + 1))" "$MEND/damaged"; } > "$MEND/whole"
  LOST="nothing: the backup's copy reaches to byte $SIZE"
else
  [ "$FILE" = text ] || stopped "The damaged place is past the copy's end ($SIZE bytes): $AGAIN."
  head -c "$BYTE" "$MEND/damaged" > "$MEND/whole"
  LOST="what was written from byte $BYTE on"
  [ -z "$COPY" ] || LOST="$LOST, after the last copy ($SIZE bytes)"
fi
chown --reference="$MEND/damaged" "$MEND/whole"
chmod --reference="$MEND/damaged" "$MEND/whole"
sync "$MEND/whole"
mv "$MEND/whole" "$AT/log.text/$FILE"
rm -rf "$MEND/copy"
echo "mended: log.text/$FILE; lost: $LOST"
echo "the damaged file is $MEND/damaged"
bash "$HERE/world-start.sh" "$WORLD" > /dev/null || true
for _ in $(seq 120); do
  ! systemctl is-active -q "$UNIT" || { echo "the world runs"; exit 0; }
  sleep 1
done
echo "world-words: the world is not up after two minutes; its last start: $(last)" >&2
die "if that names another byte, run this again"
