#!/bin/bash
# TRIAL, never merged. run.sh <leg>: the proofs of #11342, #11380 and #11408's made-up house on a hosted machine.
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
    if grep -qa '^test result: FAILED' "$T/out"; then echo "WORSE $name: red, as it must be. $(grep -a 'panicked' -A1 "$T/out" | tr '\n' ' ' | cut -c1-300)"
    else echo "WORSE $name: NOT RED $(grep -aE '^test result|^error' "$T/out" | head -3 | tr '\n' ' ')"; bad=1; fi
  else echo "WORSE $name: PATCH DOES NOT FIT"; bad=1; fi
  cp "$T/good" "$f"
}
shuts() { worse "$1" "$2" "$3" "$4" -p worldd --lib -- shuts_tests --test-threads 3; }
F=$W/shuts.rs
case $1 in
format) cargo fmt --all; git diff > "$T/fmt.diff"; echo "FORMAT $(wc -l < "$T/fmt.diff") lines of difference"; cat "$T/fmt.diff";;
lint) cargo clippy --locked --workspace --all-targets -- -D warnings || bad=1; echo "PROOF lint: $([ $bad = 0 ] && echo green || echo RED)";;
kinds) green "both tests of the suite" -p worldd --lib -- shuts_tests --nocapture --test-threads 3
  shuts "what moves is not looked at" $F 'moved || near.holds(' 'near.holds('
  shuts "far kinds passed over" $F 'if !by(on, origin, used.far.max(own_far(n.fields()))) {' 'if !by(on, origin, 0) {'
  shuts "no step onto a seat looked at" $F 'walked && crate::places::ground_looked(town, &place, &mut self.boxes).0 != nothing' '{ let _ = nothing; walked }';;
far) green "both tests of the suite" -p worldd --lib -- shuts_tests --nocapture --test-threads 3
  shuts "a senseless length added as it is" $F 'let by = ABOUT.saturating_add(more);' 'let by = ABOUT + more;'
  shuts "and put round a box as it is" $F 'e[2].saturating_add(by),' 'e[2] + by,';;
others) shuts "near boxes only, none of the ground shut" $F 'shut.entry(*node).or_default().push(*e);' 'let _ = (shut.entry(*node).or_default(), e);'
  shuts "only inside the boxes" $F 'let by = ABOUT + more;' 'let by = more;'
  shuts "shut before is said again" $F 'if crate::no_reach::why(&view, thing, at).is_none() {' 'if true || crate::no_reach::why(&view, thing, at).is_none() {'
  shuts "a creator's kinds are not read" $F 'if let Some(used) = was.remove(full).or_else(read) {' 'if let Some(used) = was.remove(full).or_else(read).filter(|_| false) {'
  shuts "doorways left out" $F 'out.links = links_shut(before, after);' 'let _ = links_shut(before, after);'
  shuts "the entry kept where a thing stands on it" $S/walk/town.rs 'if self.map.spot_near(node, at, AT_EDGE).is_some() {
                return Some((node, at));' 'if true {
                return Some((node, at));';;
seeds-*) for s in ${1#seeds-}; do export SHUTS_SEED=$s; green "seed $s" -p worldd --lib -- i11342_an_edit --nocapture --test-threads 3; done;;
served) green "a wall before an upstairs door, a boat on a landing" -p worldd --test edit_served -- i11342 --nocapture --test-threads 3;;
one) green "the room of a place" -p worldd --lib -- i11380 --nocapture --test-threads 3
  green "the auditor" -p sim --test audit; green "its lines" -p worldd --test audit_print
  green "served" -p worldd --test edit_served -- i11380 --nocapture --test-threads 3;;
one-worse) G=$W/slot_room.rs; U="-p worldd --lib -- i11380"
  worse "what stood there is not counted" $G 'stay as u64 + self.put' '(stay as u64 * 0) + self.put' $U
  worse "what the edit takes out makes no room" $G '.filter(|id| !self.stands.contains_key(&Ref::Node(**id)))' '.filter(|_| true)' $U
  worse "a place too full before stays shut for good" $G 'if after < 2 || after <= batch.held(of, k).len() as u64 {' 'if after < 2 {' $U
  worse "the thing's own rows are not read" $G 'let most = listed.and_then(|v| slot_most(v, k)).or_else(entry);' 'let most = listed.filter(|_| false).and_then(|v| slot_most(v, k)).or_else(entry);' $U
  worse "the entry's number is not read" $G 'most.unwrap_or(1).max(1)' 'most.map_or(1, |_| 1)' $U
  worse "a full place is named as free" $G 'let room = || batch.after(of, *n) < batch.most(of, *n, &stated);' 'let room = || batch.after(of, *n) < u64::MAX;' $U
  worse "a standing fault is written every pass" $S/audit/mod.rs 'last.is_none_or(|(p, l)| p.saturating_add(1) < pass || l != *c)' 'last.is_none_or(|(p, l)| p.saturating_add(1) < pass || l != *c || true)' -p sim --test audit
  worse "a fault that comes back is not written" $S/audit/mod.rs 'p.saturating_add(1) < pass || l != *c' '{ let _ = p; l != *c }' -p sim --test audit
  worse "the edit is not asked" $W/answers.rs 'crate::slot_room::within(&c.edit, &physical, copy.tree())' 'Ok::<(), Refused>(())' -p worldd --test edit_served -- i11380;;
lib-worldd) green "all library tests of worldd" -p worldd --lib;;
all-sim) green "all tests of sim" -p sim;;
hollow) cp "$P"/{cut,balcony}_probe.rs crates/sim/tests/; mkdir -p "$T/cut"; cd ..
  node v2/tools/import-eden/export/export.ts --map content/worlds/eden/map.json --out "$T/eden.json" | tail -3
  C=$T/cut; one() { python3 -I "$P/cutout.py" "$T/eden.json" "$2" "$3" "$4" "$C/$1.json"; }
  one cottage -222 -107 26; one shop1082 143.7 56.5 13; one shop2579 124.5 56.5 13; one shop1344 153.3 56.5 13
  h() { python3 -I "$P/hollow.py" "$@"; }
  h "$C/cottage.json" e_01a8ab9f "$C/hcottage" 0 250 1081; h "$C/shop1082.json" e_8a2d1c90 "$C/hshop" 0 929 1099 1114; h "$C/shop1344.json" e_d33a795f "$C/hplain" 1099
  cd v2; cargo test --locked -p sim --test balcony_probe -- --nocapture 2>&1 | grep -aE "BALCONY|^error|panicked|test result" || bad=1
  CUT=$(ls "$C"/h*.json | paste -sd, -) cargo test --locked -p sim --test cut_probe -- --nocapture 2>&1 | grep -aE "CUT|^error|panicked|test result" || bad=1;;
walk) cat "$P/walk_probe.rs" >> crates/sim/src/forms/tests.rs
  for how in "" --release; do cargo test --locked $how -p sim --lib -- l18_walk_probe --nocapture 2>&1 | grep -aE "WALK|^error|panicked|test result" -A2 | head -20; done;;
*) echo "no leg $1"; bad=1;;
esac
echo "LEG $1 END bad=$bad"; exit $bad
