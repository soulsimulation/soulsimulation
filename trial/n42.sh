#!/bin/bash
# TRIAL, never merged: n42.sh campus|wall ...  Every step runs; the exit code is red if one was.
set -uo pipefail
cd "$(dirname "$0")/.."
[ -d node_modules ] || pnpm install --frozen-lockfile 2>&1 | tail -2
f=.local/import-eden/mars-two.facts.json
red=0
t(){ (cd v2; cargo test -p worldd --release --locked "$@" 2>&1) | grep -vE '^ +(Compiling|Downloaded|Downloading)' || red=1; }
for w in "$@"; do echo "== $w"; case $w in
  campus) [ -s $f ] || node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out $f | tail -2
    t --test first_walk the_first_soul_born_on_the_mars_campus_walks -- --ignored --exact --nocapture;;
  wall) t --test carry_served walk_goal::walk_goal_a_point_by_a_wall -- --nocapture;;
  goals) t --test carry_served walk_goal -- --nocapture;;
  *) t $w;;
esac; done
echo "RED=$red"; exit $red
