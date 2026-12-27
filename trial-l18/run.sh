#!/bin/bash
# TRIAL, never merged. run.sh <leg>: the proofs of #11142, #11282 and #11327 on a hosted machine.
set -uo pipefail
R=$(cd "$(dirname "$0")/.." && pwd); P=$R/trial-l18; T=${RUNNER_TEMP:-/tmp}; cd "$R/v2" || exit 9
bad=0; W=crates/worldd/src; S=crates/sim/src
green() { # name, cargo test's arguments: has to pass
  local name=$1; shift
  echo "::group::$name"; cargo test --locked "$@" 2>&1 | tee "$T/out" | tail -400; local s=${PIPESTATUS[0]}; echo "::endgroup::"
  echo "PROOF $name: $([ "$s" = 0 ] && echo green || echo RED) $(grep -a '^test result' "$T/out" | tr '\n' ' ' | cut -c1-400)"
  [ "$s" = 0 ] || { bad=1; grep -aE "panicked|^error|FAILED|failed$" -A6 "$T/out" | head -60; }
}
worse() { # name, file, old, new, cargo test's arguments: a test has to fail
  local name=$1 f=$2 old=$3 new=$4; shift 4; cp "$f" "$T/good"
  if python3 -I -c 'import sys
p,a,b=sys.argv[1:]; s=open(p).read()
assert s.count(a)==1, s.count(a)
open(p,"w").write(s.replace(a,b))' "$f" "$old" "$new"; then
    echo "::group::worse: $name"; cargo test --locked "$@" 2>&1 | tee "$T/out" | tail -120; echo "::endgroup::"
    if grep -qa '^test result: FAILED' "$T/out"; then echo "RED TESTS of $name: $(grep -aoE '^test [^ ]+ \.\.\. FAILED' "$T/out" | awk '{print $2}' | sed 's/.*:://' | sort -u | tr '\n' ' ')"; echo "WORSE $name: red, as it must be. $(grep -a 'panicked' -A1 "$T/out" | tr '\n' ' ' | cut -c1-300)"
    else echo "WORSE $name: NOT RED $(grep -aE '^test result|^error' "$T/out" | head -3 | tr '\n' ' ')"; bad=1; fi
  else echo "WORSE $name: PATCH DOES NOT FIT"; bad=1; fi
  cp "$T/good" "$f"
}
case $1 in
format) cargo fmt --all; git diff > "$T/fmt.diff"; echo "FORMAT $(wc -l < "$T/fmt.diff") lines of difference"; cat "$T/fmt.diff"; [ -s "$T/fmt.diff" ] && bad=1;;
lint) cargo clippy --locked --workspace --all-targets -- -D warnings || bad=1; echo "PROOF lint: $([ $bad = 0 ] && echo green || echo RED)";;
lib-sim) green "all library tests of sim" -p sim --lib;;
lib-worldd) green "all library tests of worldd" -p worldd --lib;;
landing) green "the served set-downs" -p worldd --test landing_stranger -- --test-threads 3;;
acts) green "all acts" -p worldd --test acts -- --test-threads 3;;
gateway) green "the gateway's tests" -p gatewayd --lib --bins --tests
  G=crates/gatewayd/src/inbox_store.rs; U="-p gatewayd --lib -- i11282"
  worse "what they say is not asked" $G '*id == own && said.is_none_or(|said| said == says)' '*id == own' $U
  echo "both of its tests red: $(grep -ac '^test .*i11282.* FAILED' "$T/out") of 2"
  worse "its id is as long as its parts" $G 'format!("i_{}", to_hex(&sha256(of.as_bytes())))' 'of' $U
  worse "it keeps the other one's id" $G 'item.id = if same_time { apart(&own, says) } else { own };' 'item.id = if same_time { let _ = apart(&own, says); item.id.clone() } else { own };' $U
  worse "what they said is not read back" $G 'seen.2 = u64::try_from(*n).ok();' 'let _ = (&seen, n);' $U
  worse "one noted by an older gateway is another" $G 'said.is_none_or(|said| said == says)' 'said.is_some_and(|said| said == says)' $U;;
world) green "lines said, and a world put back" -p worldd --test converse
  worse "handed on before the disk has it" $W/answers.rs 'durable_part = Some(bytes.clone());' 'if let Some(v) = &served { v.record_with(bytes.clone(), None); }' -p worldd --test converse -- i11282
  green "twenty times over" -p worldd --test converse -- i11282
  for i in $(seq 20); do cargo test --locked -p worldd --test converse -- i11282 2>&1 | grep -aE '^test result|panicked' ; done;;
sixty) (cd .. && git apply trial-l18/moment.patch) || bad=1; python3 "$P/diag.py" crates/gatewayd/src || bad=1; mkdir -p "$T/p"; cp "$P"/*.py "$P"/loop.sh "$T/p/"
  export RUNNER_TEMP=$T T=i9515_a_gateway_after_a_world_back_from_an_older_state_is_told; cargo test -p worldd --locked --test words_over_restart --no-run
  WORDS_IN_FLIGHT=1 bash "$P/loop.sh" mended 60 | tee "$RUNNER_TEMP/loop.txt"; grep -q '^TABLE 60 runs, 0 red; 0 lines' "$RUNNER_TEMP/loop.txt" || bad=1;;
restarts) cargo test -p worldd --locked --test words_over_restart --no-run; good=0
  for i in $(seq 40); do if cargo test -p worldd --locked --test words_over_restart -- --skip switch > "$T/r.log" 2>&1; then good=$((good+1)); else echo "-- round $i"; grep -aE "panicked|LOST|FAILED" -A3 "$T/r.log" | tail -40; fi; done
  echo "RESTARTS $good of 40 rounds of $(grep -ac '^test i9515' "$T/r.log") tests green"; [ $good = 40 ] || bad=1;;
switch-back) (cd .. && bash v2/tools/ops/release/inbox-switch-back.sh v0.201) || bad=1; echo "SWITCH BACK bad=$bad";;
count) F=$W/views/served.rs; H=$W/views/subscription.rs; U="-p worldd --lib -- --nocapture a1_committed_parts_feed"; cp $F "$T/main.rs"
  put() { cp "$T/main.rs" $F; python3 -I "$P/edit.py" $F $1 || bad=1; }
  answers() { echo "ANSWERS $(grep -a '^ANSWER' "$T/out" | sed -E 's/^ANSWER [0-9]+ //' | sort | uniq -c | tr '\n' ';')"; grep -a "count, from a committed" "$T/out"; }
  put show; cargo test --locked $U > "$T/out" 2>&1; echo "OLD TEST as it is: $(grep -a '^test result' "$T/out")"; answers
  put late; cargo test --locked $U > "$T/out" 2>&1; echo "OLD TEST, subscribed 0.3 s late: $(grep -a '^test result' "$T/out")"; answers
  put new; cargo fmt --all; git diff -- $F > "$T/new.diff"; cp $F "$T/new.rs"; python3 -I "$P/edit.py" "$T/main.rs" new; diff "$T/main.rs" "$T/new.rs" > "$T/f"; echo "FORMAT of the new test: $(wc -l < "$T/f") lines"; cat "$T/f"
  green "the new test" $U
  python3 -I -c 'import sys
p=sys.argv[1]; s=open(p).read(); a="std::thread::spawn(move || serve(&feed, 1, ours));"
open(p,"w").write(s.replace(a,"std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(300)); serve(&feed, 1, ours) });",1))' $F; green "the new test, subscribed 0.3 s late" $U; cp "$T/new.rs" $F
  worse "every count is held back" $H 'Level::Counts => counts,' 'Level::Counts => Vec::new(),' $U
  worse "a record goes to the hub after its answers" $W/answers.rs 'v.record_with(r, t.placed);' '{ let (v, p) = (v.clone(), t.placed); std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(200)); v.record_with(r, p) }); }' $U
  cargo clippy --locked -p worldd --all-targets -- -D warnings || bad=1
  B=$(cargo test --locked -p worldd --lib --no-run 2>&1 | sed -nE 's/.*\((.*)\)$/\1/p' | tail -1); B=$(realpath "$B" 2>/dev/null || realpath "../$B"); cd crates/worldd
  for i in $(seq $(( $(nproc) * 3 ))); do yes > /dev/null & done; good=0; red=0
  for i in $(seq 50); do for k in 1 2 3 4; do "$B" a1_committed_parts_feed > "$T/n$k" 2>&1 & w[$k]=$!; done; for k in 1 2 3 4; do if wait ${w[$k]}; then good=$((good+1)); else red=$((red+1)); grep -a "panicked" -A3 "$T/n$k"; fi; done; done
  echo "REPEATS of the new test on a busy machine: $good green, $red red; load $(cut -d' ' -f1 /proc/loadavg) on $(nproc) processors"; kill $(jobs -p) 2>/dev/null; [ $red = 0 ] && [ $good = 200 ] || bad=1;;
*) echo "no leg $1"; bad=1;;
esac
echo "LEG $1 END bad=$bad"; exit $bad
