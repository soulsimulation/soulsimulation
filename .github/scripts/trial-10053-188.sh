#!/usr/bin/env bash
# TRIAL, never merged (#10053): seed 188 with the ladder on from the start, where three walks never end, recorded; and
# 300 more seeds, to see how often that happens. Main's walk (form 0).
set -uo pipefail
mkdir -p out-188; export OUT=$PWD/out-188 V2=$PWD CARGO_TERM_COLOR=never L2GAP=1 L2V=0 L2LAD=1
T=i9251_a_hundred_seeds_of_the_stair
cargo test --release --locked --no-run -p sim --test turns >"$OUT/build.log" 2>&1 || { grep -E '^error' -A14 "$OUT/build.log"; echo "NOT BUILT"; exit 1; }
B=$V2/$(sed -n 's#.*Executable tests/turns.rs (\(target/[^)]*\)).*#\1#p' "$OUT/build.log" | head -1); [ -x "$B" ] || { echo "no turns"; exit 1; }
sim() { (cd crates/sim && "$B" --ignored --exact $T --nocapture 2>&1); }
for s in 188 44; do L2DUMP=1 L2TICKS=8000 L2FROM=$s L2TO=$s sim | gzip >"$OUT/rec-$s.gz"; zcat "$OUT/rec-$s.gz" | grep -a '^GAP\|panicked'; done
L2FROM=201 L2TO=500 sim >"$OUT/more.txt"; grep -a 'hundred seeds:\|panicked' "$OUT/more.txt"
echo "seeds whose walks never all end:"; grep -a '^GAP' "$OUT/more.txt" | grep -av 'still running 0,' || echo none
echo "longest over 30 s:"; grep -a '^GAP' "$OUT/more.txt" | awk '$5 > 600' | wc -l
