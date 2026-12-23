#!/usr/bin/env bash
# TRIAL, never merged (#9252 on #9719): the deck's restart test, 60 of 60 failing with this walk before #9719's mend,
# 60 times on both together; then the walk's own tests. Ends red by itself on any miss.
set -uo pipefail
mkdir -p out
export OUT=$PWD/out V2=$PWD
bad=0
cargo test --locked --no-run -p worldd -p sim -p skills --test edit_served --test landing_stranger --test acts --test walk_host --lib 2>&1 | tee out/build.log | grep -E '^error|^ +-->'
sed -n 's#.*Executable.*(\(target/[^)]*\)).*#\1#p' out/build.log >out/bins; cat out/bins
bin() { grep "/$1-" "$OUT/bins" | head -1; }
export -f bin
one() { # tag, crate, binary, test, number
  local f="$OUT/$1-$5.log" s=$SECONDS e=ok
  (cd "$V2/crates/$2" && SERVED_ECHO=1 timeout 400 "$V2/$(bin "$3")" --exact "$4" --nocapture) >"$f" 2>&1 || e=FAILED
  [ $e = FAILED ] && ! grep -aq 'panicked at crates/' "$f" && e=BROKEN
  grep -aq '^test result: ok. 1 passed' "$f" || [ $e != ok ] || e=NOT-RUN
  echo "RESULT $1 $5: $e $((SECONDS - s))s $(grep -a 'panicked at' -A1 "$f" | cut -c1-240 | head -2 | tr '\n' ' ')"
  [ $e = ok ] && [ "$5" -gt 1 ] && rm "$f"; true
}
export -f one
D=deck::a_part_cut_off_half_over_a_beam_by_a_restart_does_not_rest_on_that_beam_alone
L=i9719_the_last_ones_leave_waits_with_its_reason_while_places_are_looked_at
R=$("$(bin acts)" --list 2>/dev/null | sed -n 's/^\(.*i9252_a_walker_is_past_a_body_that_closes_the_way_at_a_corner_within_4_s\): test$/\1/p')
{ for i in $(seq 60); do echo "deck worldd edit_served $D $i"; done; for i in $(seq 20); do echo "waits worldd landing_stranger $L $i"; done; for i in 1 2 3; do echo "corner worldd acts $R $i"; done; } >out/list
echo "== served $(date +%T)"
xargs -P 6 -L 1 bash -c 'one "$@"' _ <out/list | tee out/results
want() { local ok; ok=$(grep -c "^RESULT $1 [0-9]*: ok " out/results); if [ "$ok" = "$2" ]; then echo "WANT $1: $ok of $2, as it must"; else echo "WANT $1: $ok, NOT $2 of $2"; bad=1; fi; }
want deck 60; want waits 20; want corner 3
echo "== the walk's own $(date +%T)"
run() { local e=0; (cd "$V2/crates/$1" && timeout 1200 "$V2/$(bin "$2")" "${@:3}") >"out/set-$2.log" 2>&1 || e=$?; echo "SET $2: exit $e, $(grep -a '^test result' "out/set-$2.log")"; [ $e = 0 ] || bad=1; grep -aE '^test .*FAILED' "out/set-$2.log" | head; }
run sim walk_host
run skills skills
echo "== done $(date +%T), bad=$bad"
exit $bad
