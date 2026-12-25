#!/bin/bash
# TRIAL, never merged. sweep.sh <mended|without>: one build, many places to stand at (#10449).
set -u
git apply trial/sweep-test.patch || exit 1
if [ "$1" = mended ]; then git apply trial/sweep-engine.patch || exit 1; else git apply trial/without.patch || exit 1; fi
cd v2 || exit 1; export SERVED_ECHO=1
cargo test -p worldd --locked --test edit_served --no-run > /tmp/b.log 2>&1 || { grep -aE "^error" -A14 /tmp/b.log | head -80; exit 1; }
while read -r along turns off aside; do
  [ -n "$along" ] || continue
  N30_ALONG=$along N30_TURNS=$turns N30_OFF=$off N30_NO_ASIDE=$aside timeout 400 cargo test -p worldd --locked --test edit_served -- --nocapture --test-threads=1 n30_sweep > /tmp/r.log 2>&1; code=$?
  echo "=== $1 along $along turns $turns off $off no_aside $aside: exit $code, in vain $(grep -ac 'N30V' /tmp/r.log)"
  sed -E 's/^served: //' /tmp/r.log | grep -aE "^sweep: |panicked at|^test result|N30V|tried-again|no-clear-ground" | grep -av 'waits ""$' | awk '{k=$0; sub(/tick -?[0-9]+/,"tick N",k); sub(/[0-9]+ ms$/,"ms",k); if (k!=p1 && k!=p2) print; p2=p1; p1=k}' | cut -c1-260 | head -110
done < ../trial/cases.txt
