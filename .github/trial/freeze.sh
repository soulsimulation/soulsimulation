#!/bin/bash
# TRIAL, never merged: once the world listens, its disk doesn't answer for 2, 5 and 8 s; where the clock's thread stands meanwhile.
disk=$1 log=$2 exe=$3 out=$4
until grep -aq "TRIAL" "$log" 2>/dev/null; do sleep 0.5; done
pid=$(for p in /proc/[0-9]*; do [ "$(readlink "$p/exe" 2>/dev/null)" = "$exe" ] && grep -qz '^serve$' "$p/cmdline" && basename "$p"; done | head -1)
tid=$(for t in /proc/"$pid"/task/*; do [ "$(cat "$t/comm")" = clock ] && basename "$t"; done | head -1)
echo "world $pid clock $tid" > "$out/froze"
sleep 15
for s in 2 5 8; do
  t0=$(date +%s.%N); fsfreeze -f "$disk"; t1=$(date +%s.%N)
  for ((i = 0; i < s * 10; i++)); do
    st=$(sed 's/.*) //' "/proc/$pid/task/$tid/stat" | cut -c1)
    [ "$st" = D ] && echo "D $(awk '{sub(/\+.*/, "", $2); printf "%s < ", $2}' "/proc/$pid/task/$tid/stack")" || echo "$st"
    sleep 0.1
  done > "$out/clock-$s"
  fsfreeze -u "$disk"; t2=$(date +%s.%N)
  echo "froze ${s} s: asked $(date -d @"$t0" +%T.%3N), closed $(date -d @"$t1" +%T.%3N), open $(date -d @"$t2" +%T.%3N); the clock: $(sort "$out/clock-$s" | uniq -c | sort -rn | head -3 | paste -s -d'|' | cut -c1-600)" >> "$out/froze"
  sleep 12
done
