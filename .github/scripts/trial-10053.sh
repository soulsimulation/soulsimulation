#!/usr/bin/env bash
# TRIAL, never merged (#10053): the standstill at a stair's top, with the world's ladder on. And #9252's new unit test,
# green with the walk that goes in (9) and red without its condition (5).
set -uo pipefail
[ -e out-place/built ] || { echo "not built"; exit 1; }
NEW=$(cat out-place/new 2>/dev/null || echo 9)
mkdir -p out-10053; export OUT=$PWD/out-10053 V2=$PWD CARGO_TERM_COLOR=never L2GAP=1
T=i9251_a_hundred_seeds_of_the_stair bad=0
cargo test --release --locked --no-run -p skills -p sim --lib --test turns 2>&1 | tee out-10053/build.log | grep -E '^error' -A12 && exit 1
bin() { ls "$V2"/target/release/deps/"$1"-* | grep -v '\.d$\|\.r' | head -1; }
for v in $NEW 5; do L2V=$v "$(bin skills)" route::tests::i9252 >out-10053/unit-$v.txt 2>&1; grep -a '^test ' out-10053/unit-$v.txt | sed "s/^/form $v: /"; done
grep -aq '^test result: ok. 2 passed' out-10053/unit-$NEW.txt || { echo "MISSED unit $NEW"; bad=1; }
grep -aq 'only ... FAILED' out-10053/unit-5.txt || { echo "MISSED unit 5 is not red"; bad=1; }
sim() { (cd crates/sim && "$(bin turns)" --ignored --exact $T --nocapture 2>&1); }
echo "== the ladder on once nobody has come onto the stair for 22 s"
for q in "0 70" "5 5" "$NEW 5" "$NEW 70"; do set -- $q
  L2V=$1 L2DUMP=1 L2TICKS=16000 L2LADGAP=440 L2FROM=$2 L2TO=$2 sim | gzip >out-10053/lad-$2-$1.gz; echo "form $1 $(zcat out-10053/lad-$2-$1.gz | grep -a '^GAP\|panicked')"
done
echo "== the same in main's other standstills"
for s in 121 157 180 201 208 222 276 307 374 376 378 415 423 483 496; do L2V=0 L2TICKS=16000 L2LADGAP=440 L2FROM=$s L2TO=$s sim | grep -a '^GAP\|panicked'; done | tee out-10053/others.txt
echo "== the ladder on from the start, 200 seeds; without it, a hundred"
for v in 0 $NEW; do L2V=$v L2LAD=1 L2FROM=1 L2TO=200 sim >out-10053/all-$v.txt; grep -a 'a hundred seeds:\|panicked' out-10053/all-$v.txt; date +%T; done
L2V=0 L2FROM=1 L2TO=100 sim >out-10053/without-0.txt
for f in all-0 all-$NEW without-0; do python3 - out-10053/$f.txt <<'PY'
import re, sys
g = [(int(m[1]), int(m[2]), int(m[3]), int(m[4]), int(m[5])) for m in re.finditer(r"GAP seed (\d+) longest (\d+) ticks from (\d+) .*by name (\d+), still running (\d+)", open(sys.argv[1], errors="replace").read())]
print(sys.argv[1], len(g), "seeds; longest while somebody waits and nobody comes on, s:", sorted((x[1] / 20 for x in g), reverse=True)[:12], "over 30 s:", [x for x in g if x[1] > 600][:20], "ended by name", sum(x[3] for x in g), "still running", sum(x[4] for x in g))
PY
done
exit $bad
