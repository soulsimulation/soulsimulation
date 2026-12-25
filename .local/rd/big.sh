#!/usr/bin/env bash
# big.sh <around|takes>: both builds, one after the other.
set -uo pipefail
if [ "$1" = around ]; then
  for t in around near; do for b in base head; do
    echo "== $t $b $(date +%T)"; RD_OUT=$PWD/o/$b timeout 900 t/$b --nocapture --exact rd_big::$t 2>&1 | grep -aE '^RD|panicked|^test ' -A2 | cut -c1-300
  done; done
  for f in around-placed around-fork; do echo "== $f: before and after"; diff -U0 o/base/$f o/head/$f && echo "the same"; echo "-- all of it, after"; cat o/head/$f; done
  exit 0
fi
for c in own-set-15-12 own-set-15-60 own-set-15-120 fork-set-15-8 fork-set-15-60 fork-rows-15-12 fork-rows-15-30 fork-rows-15-60 fork-rows-15-120; do for b in base head; do
  echo "$b $(RD_CASE=$c timeout 400 t/$b --nocapture --exact rd_big::takes 2>&1 | grep -aE '^RD|panicked' -A2 | cut -c1-300 | head -4)"
done; done
