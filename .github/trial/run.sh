#!/bin/bash
# TRIAL, never merged.
set -uo pipefail
cd v2
MAIN=1f7e982322
export RUSTFLAGS="${RUSTFLAGS:-}"
mkdir -p /tmp/late; a=0
t() { echo "::group::$*"; "$@" 2>&1 | tee -a /tmp/said.txt; [ ${PIPESTATUS[0]} = 0 ] || { a=1; echo "RED $*"; }; echo "::endgroup::"; }
case "$PART" in
  drivesim) t cargo test -p sim --lib courses::driven -- --nocapture ;;
  simtwice) t cargo test -p sim --lib courses::driven -- --nocapture
    python3 - <<'P'
B='crates/sim/src/courses/driven/'
def sub(f, pairs):
    s=open(B+f).read()
    for a,b in pairs:
        assert s.count(a)==1,(a,s.count(a)); s=s.replace(a,b)
    open(B+f,'w').write(s)
sub('ways.rs',[('Found::Taken(None) => Found::Unsure(None),\n            found => found,','found => found,'),('if nearer(p) { p } else { self.from.at }','if nearer(p) || true { p } else { self.from.at }')])
sub('seek.rs',[('self.nearest.into_iter().chain(end.map(','self.nearest.into_iter().take(0).chain(end.map(')])
P
    [ $? = 0 ] || a=1
    echo "WITHOUT THE MENDS (red is right here)"; cargo test -p sim --lib courses::driven::tests::spots -- --nocapture 2>&1 | grep -a "^test \|panicked\|^error\|off before\|no nearer\|places named" | cut -c1-400 | sed 's/^/WITHOUT /' ;;
  hold) (cd ..; npm i -g pnpm@10 >/dev/null 2>&1; pnpm install --frozen-lockfile >/tmp/pnpm.log 2>&1 || { a=1; tail -20 /tmp/pnpm.log; })
    P=tools/walk-gate/src/bin/hold-probe.rs; mkdir -p tools/walk-gate/src/bin; cp ../.github/trial/hold-probe.rs $P
    t cargo build -q --release -p walk-gate --bin hold-probe; cp target/release/hold-probe /tmp/hold-probe
    node ../.github/trial/facts.mjs $(cd ..; pwd) /tmp/facts eden-2026; F=$(ls /tmp/facts/eden-2026.facts.json)
    for y in $(seq 0 30 330); do python3 - $F /tmp/facts/at.json $y <<'PY'
import json,sys
d=json.load(open(sys.argv[1])); y=int(sys.argv[3])*1000
c=json.loads(json.dumps(next(t for t in d['things'] if t.get('name')=='resort-carousel')))
c.update(id='e_0ca0ca01',name='probe-car',pose=[63500,0,0,y],world=[63500,0,0,y],solids=[[0,0,850,1850,0,0,1400,0,0]])
d['things'].append(c); d['entities']+=1; json.dump(d,open(sys.argv[2],'w'))
PY
      for b in 0 200; do echo "== facing $y, $b about"; /tmp/hold-probe /tmp/facts/at.json ../content/kinds 12 6 $b 63.5,0,$y:92,-27.8 63.5,0,$y:72,16.2 63.5,0,$y:53,57.5 2>&1 | grep "HELD\|TOGETHER\|held\|panicked" | cut -c1-260; done; done | tee /tmp/late/hold.txt; grep -q HELD /tmp/late/hold.txt || a=1 ;;
  sim) t cargo test -p sim ;;
  intime) t cargo test -p worldd --test driven in_time -- --nocapture ;;
  driven) t cargo test -p worldd --test driven -- --nocapture ;;
  redtime) git checkout -q $MAIN -- crates/sim/src crates/worldd/src; cargo test -p worldd --test driven in_time -- --nocapture 2>&1 | tee /tmp/said.txt; grep -aq "test result: FAILED" /tmp/said.txt || { a=1; echo "RED it is green without the change"; } ;;
  probe) (cd ..; npm i -g pnpm@10 >/dev/null 2>&1; pnpm install --frozen-lockfile >/tmp/pnpm.log 2>&1 || { a=1; tail -20 /tmp/pnpm.log; })
    P=tools/walk-gate/src/bin/drive-probe.rs; mkdir -p tools/walk-gate/src/bin; cp ../.github/trial/drive-probe.rs $P
    t cargo build -q --release -p walk-gate --bin drive-probe; cp target/release/drive-probe /tmp/probe-new
    git checkout -q $MAIN -- crates/sim/src crates/worldd/src; t cargo build -q --release -p walk-gate --bin drive-probe; cp target/release/drive-probe /tmp/probe-old
    node ../.github/trial/facts.mjs $(cd ..; pwd) /tmp/facts eden-2026; F=$(ls /tmp/facts/eden-2026.facts.json)
    E="63.5,0,0:53,57.5 63.5,0,0:57.5,-26.5 63.5,0,0:24,-7 63.5,0,0:92,-28 63.5,0,0:23,6 63.5,0,0:57,-10 63.5,0,0:57.2,-21.5"
    for n in 0 200; do for k in 1 2 3; do for side in old new; do echo "== $side, $n about, round $k"; t /tmp/probe-$side $F ../content/kinds 1 6 $n $E; done; done; done | tee /tmp/late/probe.txt ;;
  goals) (cd ..; npm i -g pnpm@10 >/dev/null 2>&1; pnpm install --frozen-lockfile >/tmp/pnpm.log 2>&1 || { a=1; tail -20 /tmp/pnpm.log; })
    P=tools/walk-gate/src/bin/drive-probe.rs; K=crates/sim/src/courses/driven/seek.rs; mkdir -p tools/walk-gate/src/bin; cp ../.github/trial/drive-probe.rs $P
    for l in 3 8; do sed -i "s/^const LINES: usize = .*/const LINES: usize = $l;/" $K; grep '^const LINES' $K; t cargo build -q --release -p walk-gate --bin drive-probe; cp target/release/drive-probe /tmp/probe-new$l; done
    git checkout -q $MAIN -- crates/sim/src crates/worldd/src; t cargo build -q --release -p walk-gate --bin drive-probe; cp target/release/drive-probe /tmp/probe-old
    node ../.github/trial/facts.mjs $(cd ..; pwd) /tmp/facts eden-2026; F=$(ls /tmp/facts/eden-2026.facts.json)
    E="63.5,0,0:92,-28 63.5,0,90:92,-28 63.5,0,180:92,-28 63.5,0,270:92,-28 63.5,0,0:72,16.2 63.5,0,90:72,16.2 63.5,0,180:72,16.2 63.5,0,270:72,16.2 63.5,0,0:120,60 63.5,0,90:120,60 63.5,0,180:120,60 63.5,0,270:120,60 63.5,0,90:63.5,-12 63.5,0,90:53,57.5 63.5,0,270:57.5,-26.5"
    for side in old new3 new8; do echo "== $side"; t /tmp/probe-$side $F ../content/kinds 1 6 0 $E; done | tee /tmp/late/probe.txt ;;
  trace) (cd ..; npm i -g pnpm@10 >/dev/null 2>&1; pnpm install --frozen-lockfile >/tmp/pnpm.log 2>&1 || { a=1; tail -20 /tmp/pnpm.log; })
    P=tools/walk-gate/src/bin/drive-probe.rs; mkdir -p tools/walk-gate/src/bin; cp ../.github/trial/drive-probe.rs $P
    t cargo build -q --release -p walk-gate --bin drive-probe; cp target/release/drive-probe /tmp/probe-new
    git checkout -q $MAIN -- crates/sim/src crates/worldd/src; t cargo build -q --release -p walk-gate --bin drive-probe; cp target/release/drive-probe /tmp/probe-old
    node ../.github/trial/facts.mjs $(cd ..; pwd) /tmp/facts eden-2026; F=$(ls /tmp/facts/eden-2026.facts.json)
    for y in $(seq 0 30 330); do python3 - $F /tmp/facts/at.json $y <<'PY'
import json,sys
d=json.load(open(sys.argv[1])); y=int(sys.argv[3])*1000
c=json.loads(json.dumps(next(t for t in d['things'] if t.get('name')=='resort-carousel')))
c.update(id='e_0ca0ca01',name='probe-car',pose=[63500,0,0,y],world=[63500,0,0,y],solids=[[0,0,850,1850,0,0,1400,0,0]])
d['things'].append(c); d['entities']+=1; json.dump(d,open(sys.argv[2],'w'))
PY
      for side in new old; do for near in 0 6; do echo "== $side, near $near, facing $y"; ONE=1 /tmp/probe-$side /tmp/facts/at.json ../content/kinds 1 $near 0 63.5,0,$y:92,-27.8 63.5,0,$y:72,16.2 63.5,0,$y:53,57.5 2>&1 | grep "cpu\|panicked\|faces" | cut -c1-240; done; done; done | tee /tmp/late/probe.txt; grep -q "WAY" /tmp/late/probe.txt || a=1 ;;
  quick) t bash tools/ci.sh quick; t cargo clippy -p worldd -p sim --all-targets -- -D warnings; t cargo fmt --all; git diff | head -3000 | sed 's/^/FMT /'; git diff --quiet || { a=1; echo 'RED format'; } ;;
  edennew) cd ..; bash .github/trial/eden.sh; a=$?; cd v2 ;;
  edenold) git checkout -q $MAIN -- crates; cd ..; bash .github/trial/eden.sh; a=$?; cd v2 ;;
  *) t cargo test -p worldd --test "$PART" ;;
esac
grep -a "^test .*FAILED\|panicked\|^error\|^test result" /tmp/said.txt | head -80
echo "TRIAL $PART result $a"; [ $a = 0 ]
