#!/usr/bin/env bash
# TRIAL, never merged (#9252): the walk beside main's (L2V=0, the same build). `quick` or `crowd`.
set -uo pipefail
mkdir -p out
export CARGO_TERM_COLOR=never
if [[ $1 == crowd4 ]]; then set -- crowd; export FORMS=4; fi
if [[ $1 == crowd ]]; then
  (cd .. && node v2/tools/import-eden/export/export.ts --map content/worlds/eden/map.json | tail -2)
  cargo test --release --locked -q -p worldd --test acts --no-run 2>&1 | tail -20
  bin=$(cargo test --release --locked -p worldd --test acts --no-run 2>&1 | sed -n 's/.*(\(.*\))$/\1/p' | tail -1)
  export BIN=$PWD/$bin FACTS=$PWD/../.local/import-eden/eden-2026.facts.json OUT=$PWD/out
  unit() { # form scene from
    cd crates/worldd
    L2V=$1 EDEN_FACTS=$FACTS CROWD_GATE_SCENES=$2 CROWD_GATE_SEED_FROM=$3 CROWD_GATE_SEEDS=9 CROWD_GATE_OUT=$OUT/c-$1-$2-$3 \
      "$BIN" crowd_gate::crowd_gate --ignored --nocapture --exact >"$OUT/c-$1-$2-$3.log" 2>&1
    echo "done $1 $2 $3: $?"
  }
  export -f unit
  for s in event-60 gather-50 indoors-12 mingle-24; do for f in 0 9; do for v in ${FORMS:-1}; do echo "$v $s $f"; done; done; done |
    xargs -P 4 -L 1 bash -c 'unit "$@"' _
  python3 ../.github/scripts/trial-9252-crowd.py
  grep -a "^WAYS" out/c-*.log
  exit 0
fi
if [[ $1 == cases ]]; then
  for v in 0 1; do
    echo "== form $v"
    L2V=$v cargo test --release --locked -q -p sim --test walk_host i9252 -- --nocapture --test-threads 1 2>&1 | grep -a "9252\|test result\|panicked"
    L2T=1 L2V=$v cargo test --release --locked -q -p sim --test walk_host i9252_a_walker_goes_round_bodies -- --nocapture --test-threads 1 >"out/side-$v.txt" 2>&1
  done
  for v in 0 1; do for s in 0 1 2 3; do for p in 0 1; do for l in "" 1; do
    if [[ -n $l ]]; then export L2LAD=1; else unset L2LAD; fi
    L2V=$v L2SEED=$s L2PLACE=$p cargo test --release --locked -q -p sim --test walk_host trial_walks -- --nocapture >"out/w-$v-$s-$p-${l:-0}.txt" 2>&1
  done; done; done; done
  echo "== 1 beside main"; python3 ../.github/scripts/trial-9252.py 0 1
  exit 0
fi
(cd .. && node v2/tools/import-eden/export/export.ts | tail -2)
t() { cargo test --release --locked -q "$@"; }
if [[ $1 == meet ]]; then
  for v in 0 1; do
    export L2V=$v
    echo "== form $v: the served corner"
    t -p worldd --test acts round_a_holder -- --nocapture 2>&1 | grep -a "9252\|test result\|panicked"
    echo "== form $v: meetings and landings"
    t -p sim --test stair_meeting -- --ignored --nocapture >"out/meet-$v.txt" 2>&1; grep -a "CLOSE\|test result\|panicked" "out/meet-$v.txt"
    t -p sim --test spiral_landing -- --ignored --nocapture >"out/land-$v.txt" 2>&1; grep -a "CLOSE\|test result\|panicked" "out/land-$v.txt"
  done
fi
if [[ $1 == seeds ]]; then
  for v in 0 1; do
    export L2V=$v
    echo "== form $v: a hundred seeds of the stair"
    t -p sim --test turns -- --ignored --exact i9251_a_hundred_seeds_of_the_stair --nocapture 2>&1 | grep -a "stair, a hundred\|test result"
  done
fi
if [[ $1 == served ]]; then
  for v in 0 1; do
    L2V=$v t -p worldd --test acts trial_served -- --ignored --nocapture >"out/served-$v.txt" 2>&1; tail -3 "out/served-$v.txt"
  done
  paste -d '|' <(grep -a S9252 out/served-0.txt) <(grep -a S9252 out/served-1.txt)
fi
if [[ $1 == bound* ]]; then
  export L2FROM=$((${1#bound} * 400 - 299)) L2N=400 L2V=4
  t -p sim --test turns trial_more_seeds -- --ignored --nocapture 2>&1 | grep -a "SEED\|test result" | sort -k2n >"out/more-4.txt"
  echo "form 4 from $L2FROM: $(awk '/SEED/{a+=$(NF-1);e+=$NF;n++}END{print a, "of", 100*n, "arrive,", e, "by the ends"}' out/more-4.txt)"
fi
if [[ $1 == more* ]]; then
  export L2FROM=$((${1#more} * 200 - 99)) L2N=200
  for v in 0 1; do
    L2V=$v t -p sim --test turns trial_more_seeds -- --ignored --nocapture 2>&1 | grep -a "SEED\|test result" | sort -k2n >"out/more-$v.txt"
    echo "form $v from $L2FROM: $(awk '/SEED/{a+=$(NF-1);e+=$NF;n++}END{print a, "of", 100*n, "arrive,", e, "by the ends"}' "out/more-$v.txt")"
  done
fi
if [[ $1 == vmeet ]]; then
  for v in 0 1 2 3 4 5; do
    export L2V=$v
    echo "== form $v"
    t -p sim --test stair_meeting -- --ignored --nocapture 2>&1 | grep -a "MEET\|CLOSE" | sed 's/^\.*//' | sort >"out/meet-$v.txt"; grep -a "^CLOSE [0-9]" "out/meet-$v.txt"
    diff out/meet-0.txt "out/meet-$v.txt" | grep '^>' || true
    t -p sim --no-fail-fast 2>&1 | grep -a "FAILED\|panicked"
    t -p sim --test spots a2_5_walkers -- --nocapture 2>&1 | grep -a "A2-5 through"
    t -p sim --test walk_host i9252 -- --nocapture --test-threads 1 2>&1 | grep -a "I9252 place" | grep "leaves None" | sed 's/.*offs/offs/; s/ticks.*//' | tr '\n' ';'
    for s in 0 1 2 3; do for p in 0 1; do for l in "" 1; do
      if [[ -n $l ]]; then export L2LAD=1; else unset L2LAD; fi
      L2SEED=$s L2PLACE=$p t -p sim --test walk_host trial_walks -- --nocapture >"out/w-$v-$s-$p-${l:-0}.txt" 2>&1
    done; done; done
    unset L2LAD
    echo; [[ $v == 0 ]] || python3 ../.github/scripts/trial-9252.py 0 $v
  done
fi
if [[ $1 == lost ]]; then
  export L2PLACE=1 L2LAD=1 L2LIM=3000
  for k in 0:corner:110 0:goal:148 0:goal:185 0:goal:207 0:strip:69 1:corner:160 1:goal:77 1:goal:106 1:goal:122 1:strip:198 1:strip:202 2:goal:52 3:corner:4 3:corner:37 3:goal:160 3:strip:60 3:strip:120; do
    for v in 0 1; do
      L2V=$v L2SEED=${k%%:*} L2ONE=${k#*:} t -p sim --test walk_host trial_walks -- --nocapture >"out/lost-$v-${k//:/-}.txt" 2>&1
      echo "$k form $v: $(grep -a '^W ' "out/lost-$v-${k//:/-}.txt") | $(grep -a '^END' "out/lost-$v-${k//:/-}.txt")"
    done
  done
fi
if [[ $1 == m8875 ]]; then
  for v in 1 8; do
    export L2V=$v
    t -p sim --test stair_meeting -- --ignored --nocapture 2>&1 | sed 's/^\.*//' >"out/meet-$v.txt"
    echo "== form $v meetings"; grep -a "^CLOSE\|test result\|panicked" "out/meet-$v.txt"
    grep -a "^MEET" "out/meet-$v.txt" | awk '{split($0,a,"nearest="); split(a[2],b," "); split($0,c,"inside="); split(c[2],d," "); t[$3]++; if (d[1]+0>0) {n[$3]++; if (!($3 in m)||b[1]+0<m[$3]) m[$3]=b[1]+0}; if ($0 !~ /both=\[true, true\]/) s[$3]++} END {for (k in t) print k, t[k], "meetings, close", n[k]+0, "nearest of them", m[k]+0, "not both arrive", s[k]+0}'
    t -p sim --test spiral_landing -- --ignored --nocapture 2>&1 | sed 's/^\.*//' >"out/land-$v.txt"
    echo "== form $v landings"; grep -a "^CLOSE [0-9]\|test result\|panicked" "out/land-$v.txt"
  done
  export L2FROM=1 L2N=100
  t -p sim --test turns trial_more_seeds -- --ignored --nocapture 2>&1 | grep -a "SEED" | sort -k2n >out/more-8.txt
  echo "form 8 seeds 1-100: $(awk '/SEED/{a+=$(NF-1);e+=$NF;n++}END{print a, "of", 100*n, "arrive,", e, "by the ends"}' out/more-8.txt)"
fi
if [[ $1 == vseeds ]]; then
  export L2FROM=1 L2N=100
  for v in 2 3 4 5; do
    L2V=$v t -p sim --test turns trial_more_seeds -- --ignored --nocapture 2>&1 | grep -a "SEED" | sort -k2n >"out/more-$v.txt"
    echo "form $v seeds 1-100: $(awk '/SEED/{a+=$(NF-1);e+=$NF;n++}END{print a, "of", 100*n, "arrive,", e, "by the ends"}' "out/more-$v.txt")"
  done
fi
if [[ $1 == suites ]]; then
  unset L2V
  echo "== the suites, as committed"
  t -p sim -p skills --no-fail-fast 2>&1 | grep -a "test result\|FAILED\|panicked"
  t -p worldd --test acts --no-fail-fast 2>&1 | grep -a "test result\|FAILED\|panicked"
fi
exit 0
