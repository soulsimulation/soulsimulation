#!/usr/bin/env bash
# TRIAL, never merged (#9252): every step of main's walk (0) and of form 5 past one, two and three bodies.
set -uo pipefail
mkdir -p out; export V2=$PWD
cargo test --release --locked --no-run -p sim --test walk_host 2>&1 | tee out/build.log | grep -E '^error|^ +-->'
B=$V2/$(sed -n 's#.*Executable.*(\(target/[^)]*\)).*#\1#p' out/build.log | head -1); [ -x "$B" ] || exit 1
for v in 0 5; do
  (cd crates/sim && L2V=$v L2TRACE=1 "$B" --exact l2_table_past_bodies_side_by_side --nocapture) >out/trace-$v.txt 2>&1 || exit 1
  grep -ac ^TRACE out/trace-$v.txt; grep -a '^T ' out/trace-$v.txt
done
