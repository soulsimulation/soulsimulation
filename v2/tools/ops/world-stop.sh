#!/usr/bin/env bash
# A planned stop: the world's process ends, its data stays, no alert is sent (a stopped world is healthy).
# The stop is final until world-start.sh (#6377, #9931): the alarm daemon is told before and after it, so its record
# holds no line that says the world is asleep, and neither an act at the world's gateway nor an alarm starts it again.
# After too: a world that set its alarm between the first word and its end would be held asleep again. The daemon alone
# writes its record, so a daemon that is away is waited for (SOULS_STOP_WAIT_S, 10 s: its unit starts it again at
# once); if it does not take the word nothing is stopped, and this says so and what to do. A daemon that is there but
# cannot write its record is left alone: it tries again by itself, and one started anew needs its store to start. A
# machine with no alarm daemon has no sleeping worlds.
. "$(dirname "$0")/world-lib.sh"
world_arg "${1:-}" "stop the world's process; its data stays"
ALARMS=souls-alarms.service
WAIT_S=${SOULS_STOP_WAIT_S:-10}
# Tells the daemon until it has taken the word and written it down; its last answer is in $why.
tell() {
  if [[ "${SOULS_OPS_DRY:-}" == 1 ]]; then run "$LIB/supervisor" stopped "$WORLD"; return; fi
  local by=$((SECONDS + WAIT_S))
  while ! why=$("$LIB/supervisor" stopped "$WORLD" 2>&1); do
    [ "$(systemctl show -p LoadState --value "$ALARMS" 2> /dev/null)" != not-found ] || return 0
    [ "$SECONDS" -lt "$by" ] || return 1
    sleep 0.5
  done
}
# <what became of the process>: the daemon's answer was that it has the stop and cannot write it yet.
not_written() {
  [[ "$why" == *"no not-written" ]] || return 0
  cat >&2 << EOF
stop.not-written: the alarm daemon has the stop of $WORLD but cannot write its record yet ($why). $1
Leave the daemon as it is: it tries again each second. Once its store answers, run this again.
To undo it: bash v2/tools/ops/world-start.sh $WORLD
EOF
  exit 1
}
if ! tell; then
  not_written "The world's process was not stopped; if it is asleep, nothing wakes it now."
  cat >&2 << EOF
stop.daemon-away: nothing was stopped. The alarm daemon did not take the stop within $WAIT_S s ($why), so an act could start $WORLD again.
Bring the daemon back (systemctl start $ALARMS; journalctl -u $ALARMS), then run this again.
Must the process end now: systemctl stop worldd@$WORLD, and run this again once the daemon is back.
EOF
  exit 1
fi
run systemctl stop "worldd@$WORLD"
undo "bash v2/tools/ops/world-start.sh $WORLD"
if ! tell; then
  not_written "The world's process is stopped."
  cat >&2 << EOF
stop.not-final: $WORLD is stopped, but the alarm daemon went away meanwhile ($why), and an act may start it again.
Bring the daemon back (systemctl start $ALARMS; journalctl -u $ALARMS), then run this again: it stops nothing twice.
EOF
  exit 1
fi
