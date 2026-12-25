#!/bin/bash
# TRIAL, never merged: how long the search for a car's way takes, from many stops a little apart (#4932).
# n30car.sh <name> <workers> <busy loops> [--release]
set -u
name=$1; workers=$2; busy=$3; rel=${4:-}
git apply trial/n30car.patch || exit 1
cd v2 || exit 1
export BRAIN_MODE=fake CARGO_INCREMENTAL=0 N30_WORKERS=$workers N30_FROM=${N30_FROM:-13000} N30_STEP=${N30_STEP:-50} N30_COUNT=${N30_COUNT:-60}
cargo test -p worldd --test driven --locked $rel --no-run > /tmp/n30-build.log 2>&1 || { grep -E "^error" -A14 /tmp/n30-build.log | head -60; exit 1; }
echo "=== $name: $(nproc) processors, $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2), $busy busy loops, load before $(cut -d' ' -f1-3 /proc/loadavg)"
pids=()
for i in $(seq "$busy"); do ( while :; do :; done ) & pids+=($!); done
timeout 2400 cargo test -p worldd --test driven --locked $rel -- --nocapture n30_where > /tmp/n30-run.log 2>&1; code=$?
[ ${#pids[@]} -gt 0 ] && kill "${pids[@]}" 2>/dev/null
echo "=== exit $code, load after $(cut -d' ' -f1-3 /proc/loadavg)"
grep -aoE "N30R .*" /tmp/n30-run.log | sort | cut -c1-330
echo "=== searches"
grep -aoE "N30W .*" /tmp/n30-run.log | sort | cut -c1-330
grep -a "^test result" /tmp/n30-run.log
