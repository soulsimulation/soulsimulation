#!/bin/bash
# TRIAL, never merged: the same crowd in the same Eden on two versions, in turn on one machine. Run from the repository's root.
set -eo pipefail
O=${O:-/data/gene/n9}; BASE=1d19f9766a3027cbc17fd64b425faf953908cb30; HERE=$PWD; W=$O/work/live; R=$O/runs/versions; mkdir -p "$O/work" "$R"
T() { echo "== $1 $(date -u +%T) load $(cut -d' ' -f1 /proc/loadavg)"; }
rm -rf "$W"; git worktree add -q --detach "$W" HEAD; git -C "$W" checkout -q $BASE -- v2/crates/sim/src/walk/town.rs v2/crates/sim/src/routes/mod.rs; git -C "$W" status --short
trap 'cd "$HERE"; git worktree remove --force "$W"' EXIT
F=$O/facts-live; mkdir -p "$F"
if [ ! -f "$F/eden.spots.json" ]; then
  (cd "$W" && pnpm install --frozen-lockfile --ignore-scripts --store-dir "$O/pnpm-store" --reporter=append-only 2>&1 | tail -2
   node v2/tools/bench/act-cost/facts.mjs --template worlds/templates/eden-2026.json --map content/worlds/eden/map.json --out "$F/eden.json" --spots "$F/eden.spots.json")
fi
T build
build() { (cd "$1/v2" && CARGO_TARGET_DIR=$2 CARGO_BUILD_BUILD_DIR=$2 CARGO_PROFILE_RELEASE_DEBUG=line-tables-only cargo build --release -p worldd -p bench --bin worldd --bin act-cost 2>&1 | grep -v "^warning\|Compiling" | tail -40); sha256sum "$2/release/worldd" | cut -c1-16; }
build "$W" "$O/target-live"; build "$HERE" "$CARGO_TARGET_DIR"
[ "$(sha256sum < "$O/target-live/release/worldd")" != "$(sha256sum < "$CARGO_TARGET_DIR/release/worldd")" ] || { echo "RED one program twice"; exit 9; }
n=0
for arm in ${ORDER:-before after after before}; do n=$((n+1))
  case $arm in before) D=$W B=$O/target-live/release ;; after) D=$HERE B=$CARGO_TARGET_DIR/release ;; esac
  T "$arm $n"; rm -rf "$R/$arm-$n"; mkdir -p "$R/$arm-$n"
  "$B/act-cost" "$F/eden.json" "$F/eden.spots.json" "$D/content/kinds" "$R/$arm-$n/out" --secs 20 --souls "${SOULS:-20,100}" --phases "${PHASES:-rest,carry,walk}" --stock "$W/content/worlds/eden/stock.json" 2>&1 | tee "$R/$arm-$n/said.txt" || { echo "RED $arm"; tail -20 "$R/$arm-$n/out/worldd.log"; }
  rm -rf "$R/$arm-$n/out/w"
done
T done
