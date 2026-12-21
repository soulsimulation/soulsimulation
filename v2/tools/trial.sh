#!/bin/bash
# TRIAL BRANCH ONLY, never merged (#9207). In v2/: the new test without and with the fix; i9016 20 times on a busy
# runner, on main's code (worldd-rack) and with the fix (worldd-slots).
main=7c61362106 src=crates/worldd/src/answers.rs
export CARGO_TERM_COLOR=never
bin() { cargo test -p worldd --locked --test stage_restart --no-run 2>&1 | tee /dev/stderr | grep -o 'target/debug/deps/stage_restart-[0-9a-f]*' | tail -1; }
new=$(bin) || exit 1; cp "$new" "$RUNNER_TEMP/new"; cp target/debug/worldd "$RUNNER_TEMP/worldd-new"
git show $main:v2/$src > $src || exit 1; old=$(bin); cp "$old" "$RUNNER_TEMP/old"; cp target/debug/worldd "$RUNNER_TEMP/worldd-old"
cmp "$RUNNER_TEMP/worldd-old" "$RUNNER_TEMP/worldd-new" && { echo "the two worlds are the same program"; exit 1; }
put() { cp "$RUNNER_TEMP/worldd-$1" target/debug/worldd; }
one() { # <old|new> <test> <n>
  "$RUNNER_TEMP/$1" "$2" --nocapture > "$RUNNER_TEMP/$1-$2-$3.log" 2>&1; echo "== $1 $2 run $3: rc=$? $(grep -E 'the bowl at|put down while|faults|^test result' "$RUNNER_TEMP/$1-$2-$3.log" | tr '\n' ' ' | cut -c1-330)"; }
cd crates/worldd; T=../..; put() { cp "$RUNNER_TEMP/worldd-$1" $T/target/debug/worldd; }
nproc
if [ "$1" = worldd-slots ]; then
  put old; for i in 1 2 3; do one old i9207 $i; done
  put new; for i in 1 2 3; do one new i9207 $i; done
  grep -h "^#9207\|^#9010 put" "$RUNNER_TEMP"/new-i9207-*.log
  who=new
else put old; who=old; fi
for r in 1 2 3 4; do for k in 1 2 3 4 5; do one $who i9016_a_rise $((r*5-5+k)) & done; wait; uptime; done
grep -c "" /dev/null; echo "$who i9016: $(grep -l 'test result: ok' "$RUNNER_TEMP"/$who-i9016*.log | wc -l) of 20 passed"
