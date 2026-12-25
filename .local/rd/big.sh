#!/usr/bin/env bash
# big.sh <around|takes>: both builds, one after the other.
set -uo pipefail
if [ "$1" = around ]; then
  for b in base head; do RD_OUT=$PWD/o/$b timeout 1200 t/$b --nocapture --exact rd_big::around > $b.txt 2>&1 & done; wait
  for b in base head; do echo "== around $b $(date +%T)"; grep -aE '^RD|panicked|^test ' -A2 $b.txt | cut -c1-300; done
  for f in around-placed around-fork; do echo "== $f: before and after"; diff -U0 o/base/$f o/head/$f && echo "the same"; echo "-- all of it, after"; cat o/head/$f; done
  exit 0
fi
if [ "$1" = same ]; then
  for b in base head; do echo "== same $b"; RD_OUT=$PWD/o/$b t/same-$b --nocapture 2>&1 | grep -aE '^SAME|panicked' -A1 | cut -c1-200; done
  for f in placed fork faults; do cmp o/base/$f o/head/$f && echo "$f: the same, $(wc -l < o/head/$f) lines"; done
  for b in base head; do echo "== near $b"; timeout 900 t/$b --nocapture --exact rd_big::near 2>&1 | grep -aE '^RD|panicked' -A1 | cut -c1-200; done
  exit 0
fi
for c in own-set-15-12 own-set-15-120 fork-set-15-8 fork-set-15-60 fork-rows-15-12 fork-rows-15-60 fork-rows-15-120 forkblocks-rows-7-60 forkblocks-rows-7-240 forkblocks-rows-15-120; do for b in base head; do
  echo "$b $(RD_CASE=$c timeout 400 t/$b --nocapture --exact rd_big::takes 2>&1 | grep -aE '^RD|panicked' -A2 | cut -c1-300 | head -4)"
done; done
