#!/bin/bash
# TRIAL, never merged. sweep.sh <mended|without>: one build, many places to stand at (#10449).
set -u
git apply trial/sweep2-test.patch trial/trace.patch || exit 1
if [ "$1" = mended ]; then git apply trial/sweep-engine.patch || exit 1; else git apply trial/without.patch || exit 1; fi
cd v2 || exit 1; export SERVED_ECHO=1
cargo test -p worldd --locked --test edit_served --no-run > /tmp/b.log 2>&1 || { grep -aE "^error" -A14 /tmp/b.log | head -80; exit 1; }
while read -r edge high x listed; do
  [ -n "$edge" ] || continue
  N30_EDGE=$edge N30_HIGH=$high N30_X=$x N30_LISTED=$listed N30_ALONG=-1 N30_NO_ASIDE=0 timeout 400 cargo test -p worldd --locked --test edit_served -- --nocapture --test-threads=1 n30_sweep > /tmp/r.log 2>&1; code=$?
  echo "=== $1 edge $edge high $high x $x listed $listed: exit $code, in vain $(grep -ac 'N30V' /tmp/r.log)"
  sed -E 's/^served: //' /tmp/r.log | grep -aE "^sweep: |panicked at|^test result|N30[VT]|tried-again|no-clear-ground" | grep -av 'waits ""$' | awk '{k=$0; sub(/tick -?[0-9]+/,"tick N",k); sub(/N30T [0-9]+ s/,"N30T",k); sub(/[0-9]+ ms$/,"ms",k); if (k!=p1 && k!=p2) print; p2=p1; p1=k}' | cut -c1-260 | head -90
done < ../trial/cases2.txt
