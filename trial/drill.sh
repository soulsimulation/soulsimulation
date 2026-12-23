# drill.sh <checkout> <its target folder> <runbook> <name>: root, a machine with systemd. A throwaway world, made-up words.
set -euo pipefail
src=$1 bin=$2/debug name=$3 here=$(cd "$(dirname "$0")" && pwd)
made=$RUNNER_TEMP/made-$name data=/var/lib/souls lib=/usr/local/lib/souls
W=$(cat "$made/instance") at=$data/worlds/worlds/$W bad=0
test_bin() { DRILL=$1 "$TRIAL_BIN" --ignored --exact "$2" --nocapture --test-threads 1; }
id souls > /dev/null 2>&1 || useradd --system souls
systemctl stop "worldd@$W" 2> /dev/null || true
rm -rf "$data" "$lib" /etc/souls
mkdir -p "$data/worlds/worlds" "$lib" /etc/souls /etc/systemd/system/worldd@.service.d
chown souls:souls "$data" "$data/worlds" "$data/worlds/worlds"
cp "$bin/worldd" "$bin/supervisor" "$lib/"
install -m 640 -g souls "$made/recovery.key" /etc/souls/recovery.key
printf '%s\n' "WORLDD_STORE=folder:$data/bucket/store" "SOULS_BACKUP_URL=folder:$data/bucket/backup" "SOULS_BACKUP_KEY_FILE=/etc/souls/recovery.key" > /etc/souls/secrets.env
chmod 600 /etc/souls/secrets.env
# The release's own unit, but for what starts it: worldd itself in the launcher's place, so no directory is needed.
sed -E "s|^ExecStart=.*|ExecStart=$lib/worldd serve --dir $data/worlds/worlds/%i --machine machine-a|; /^ExecStartPost=|^ExecStopPost=/d; s|^\[Service\]|[Service]\nRuntimeDirectory=tw\nRuntimeDirectoryPreserve=yes\nEnvironment=WORLDD_SOCKET=/run/tw/s|" "$src/v2/tools/ops/units/worldd@.service" > /etc/systemd/system/worldd@.service
cp "$src/v2/tools/ops/units/worldd-install.conf" /etc/systemd/system/worldd@.service.d/10-install.conf
systemctl daemon-reload

fresh() {
  systemctl stop "worldd@$W" 2> /dev/null || true
  systemctl reset-failed "worldd@$W" 2> /dev/null || true
  rm -rf "$at" "$data/bucket"
  mkdir "$data/bucket"
  cp -a "$made/world" "$at"
  cp -a "$made/store" "$made/backup" "$data/bucket/"
  chown -R souls:souls "$at" "$data/bucket"
}
since() { journalctl -u "worldd@$W" -o cat --after-cursor "$cursor"; }
start() { cursor=$(journalctl -n 1 --show-cursor -o cat | sed -n 's/^-- cursor: //p'); systemctl start --no-block "worldd@$W"; }
refused() {
  start
  for _ in $(seq 60); do line=$(since | grep -m1 'text-corrupt' || true); [ -z "$line" ] || break; sleep 1; done
  [ -n "$line" ] || { echo "NO REFUSAL"; since | tail -5; return 1; }
  sleep 4
  echo "journal: $line"
  echo "unit: $(systemctl show -p ActiveState,SubState,NRestarts,ExecMainStatus "worldd@$W" | tr '\n' ' ')"
  file=$(sed -E 's/.*text-corrupt: (text|removed): the record at byte ([0-9]+) .*/\1/' <<< "$line") byte=$(sed -E 's/.*the record at byte ([0-9]+) .*/\1/' <<< "$line")
}
up() {
  for _ in $(seq 90); do [ "$(systemctl show -p SubState --value "worldd@$W")" != running ] || break; sleep 1; done
  [ "$(systemctl show -p SubState --value "worldd@$W")" = running ] || { echo "NOT UP"; journalctl -u "worldd@$W" -o cat -n 15; return 1; }
  echo "up: $(journalctl -u "worldd@$W" -o cat -n 400 | grep 'started at tick' | tail -1)"
}
words() { # what every reference in its log reads as, from a copy of the stopped world
  systemctl stop "worldd@$W"
  rm -rf "$RUNNER_TEMP/look"; cp -a "$at" "$RUNNER_TEMP/look"
  test_bin "$RUNNER_TEMP/look" read | sed -n 's/^.*reads \([0-9]* .*\)$/\1/p' | tee "$RUNNER_TEMP/now.txt"
}
same() { if [ "$(cut -d' ' -f2- "$RUNNER_TEMP/now.txt")" = "$1" ]; then echo "AS EXPECTED: $2"; else echo "NOT AS EXPECTED: $2"; bad=1; fi; }
ops=(--ops "$RUNNER_TEMP/target-main/debug/ops") # main's, for both: an operator's checkout is main's
steps() { # the runbook's one command
  rm -rf "$data"/words-mend.*
  (cd "$here/.." && bash v2/tools/ops/world-words.sh "$W" "${ops[@]}" "$@") 2>&1 | sed 's/^/  | /'
  echo "file: $(stat -c '%U:%G %a %s' "$at/log.text/$file") bytes; the kept one: $(stat -c '%U %a' $data/words-mend.*) $(ls $data/words-mend.* | tr '\n' ' ')"
}
all=$'1 the bread is warm\n(removed)\n3 the well is deep\n(removed)\n5 the lamp is lit\n6 rain is coming\n7 the gate is open\n8 good night'
echo "########## $name: the world as it was"
fresh; start; up; words; same "$all" "undamaged"
echo "########## $name A: a byte of the 3rd sentence, which the backup holds"
fresh; python3 "$here/damage.py" "$at/log.text/text" "3 the well" byte
refused && steps && up && words && same "$all" "nothing lost" || bad=1
echo "########## $name B: the length of the 3rd sentence points past the end"
fresh; python3 "$here/damage.py" "$at/log.text/text" "3 the well" length
if [ "$name" = v0.197 ]; then start; up && words || bad=1; echo "(0.197 starts and says nothing: $(since | grep -c text-corrupt || true) lines)"
else refused && steps && up && words && same "$all" "nothing lost" || bad=1; fi
echo "########## $name C: a byte of the first erasure in the list"
fresh; python3 "$here/damage.py" "$at/log.text/removed" 0 byte
refused && steps && up && words && same "$all" "nothing lost, erased words stay erased" || bad=1
echo "########## $name D: a byte of the 6th sentence, said after the last copy"
fresh; python3 "$here/damage.py" "$at/log.text/text" "6 rain" byte
refused && steps && up && words && same $'1 the bread is warm\n(removed)\n3 the well is deep\n(removed)\n5 the lamp is lit\n(text-unknown)\n(text-unknown)\n(text-unknown)' "lost: the words since the copy" || bad=1
echo "-- and one more sentence is said"
start; up; DRILL_SOCKET=/run/tw/s DRILL_WORDS="9 a later sentence" test_bin "$at" speak | grep -a answer; sleep 3; words
echo "########## $name E: as A, and no copy that reads (--no-copy)"
fresh; python3 "$here/damage.py" "$at/log.text/text" "3 the well" byte
refused && steps --no-copy && up && words && same $'1 the bread is warm\n(removed)\n(text-unknown)\n(text-unknown)\n(text-unknown)\n(text-unknown)\n(text-unknown)\n(text-unknown)' "lost: the words from the damaged one on" || bad=1
echo "########## $name F: what it refuses"
rm -rf "$data"/words-mend.*
no() { if (cd "$here/.." && bash v2/tools/ops/world-words.sh "$@") 2>&1 | sed 's/^/  | /'; then echo "NOT REFUSED: $*"; bad=1; fi; }
start; up; no "$W"                                      # it runs
systemctl stop "worldd@$W"; no "$W"                     # its last start was good
fresh; python3 "$here/damage.py" "$at/log.text/removed" 0 byte; refused || bad=1; sum=$(sha256sum < "$at/log.text/removed"); no "$W" --no-copy
[ "$sum" = "$(sha256sum < "$at/log.text/removed")" ] && echo "AS EXPECTED: the list is untouched" || bad=1
fresh; python3 "$here/damage.py" "$at/log.text/removed" 1 byte; refused || bad=1; sum=$(sha256sum < "$at/log.text/removed"); no "$W" "${ops[@]}" # an entry the copy lacks
[ "$sum" = "$(sha256sum < "$at/log.text/removed")" ] && [ -z "$(ls -d $data/words-mend.* 2> /dev/null)" ] && echo "AS EXPECTED: the list is untouched and no folder is left" || { echo "NOT AS EXPECTED: a folder is left"; bad=1; }
echo "########## $name G: the copy in the bucket does not read"
fresh; python3 "$here/damage.py" "$at/log.text/text" "3 the well" byte; refused || bad=1; sum=$(sha256sum < "$at/log.text/text")
k=$(find "$data/bucket/backup" -name text -type f | head -1); echo "the words' copy: ${k#$data/}"; mv "$k" "$k.away"; head -c 40 "$k.away" > "$k"; no "$W" "${ops[@]}"
[ "$sum" = "$(sha256sum < "$at/log.text/text")" ] && echo "AS EXPECTED: the file is untouched" || bad=1
# With an ops that mends as it opens (#10058's head).
new=(--ops "$RUNNER_TEMP/target-10058/debug/ops")
hurt() { HURT=$1 SOULS_BACKUP_KEY_FILE=/etc/souls/recovery.key DRILL=$data/bucket/backup "$(cat "$RUNNER_TEMP/bin-main")" --ignored --exact hurt --nocapture --test-threads 1 | grep -a 'hurt: '; chown -R souls:souls "$data/bucket"; }
own() { if [ "$1" = text ]; then python3 "$here/damage.py" "$at/log.text/text" "3 the well" byte; else python3 "$here/damage.py" "$at/log.text/removed" 0 byte; fi; }
for f in text removed; do
  echo "########## $name H $f: the copy damaged at the same place"
  for which in main 10058; do
    fresh; own $f; hurt $f; refused || bad=1; sum=$(sha256sum < "$at/log.text/$f"); rm -rf "$data"/words-mend.*
    echo "-- with ${which}'s ops"; no "$W" --ops "$RUNNER_TEMP/target-$which/debug/ops" | tee "$RUNNER_TEMP/no.txt"
    grep -q 'The copy does not read either' "$RUNNER_TEMP/no.txt" && ! grep -q 'NOT REFUSED' "$RUNNER_TEMP/no.txt" && [ "$sum" = "$(sha256sum < "$at/log.text/$f")" ] && [ -z "$(ls -d $data/words-mend.* 2> /dev/null)" ] && echo "AS EXPECTED: refused, the file is untouched, no folder is left" || { echo "NOT AS EXPECTED"; bad=1; }
  done
  echo "-- with 10058's ops, and the check taken out (what it is for)"
  sed '/A filled place that/,/The copy does not read either."$/{/The copy does not read either."$/!d;s/.*/  :/}' "$here/../v2/tools/ops/world-words.sh" > "$here/../v2/tools/ops/world-words-without.sh"
  diff "$here/../v2/tools/ops/world-words.sh" "$here/../v2/tools/ops/world-words-without.sh" || true
  fresh; own $f; hurt $f; refused || bad=1
  (cd "$here/.." && bash v2/tools/ops/world-words-without.sh "$W" "${new[@]}") 2>&1 | sed 's/^/  | /' || true
  words
  echo "########## $name I $f: a whole copy, with 10058's ops"
  fresh; own $f; ops=("${new[@]}"); refused && steps && up && words && same "$all" "nothing lost" || bad=1
done
systemctl stop "worldd@$W"
echo "########## $name: $([ "$bad" = 0 ] && echo "all as expected" || echo "SOMETHING IS NOT AS EXPECTED")"
exit "$bad"
