set -uo pipefail
R=$PWD; T=$R/.local-trial; F=$R/.local/import-eden; mkdir -p $F
X="node v2/tools/import-eden/export/export.ts"
gunzip -c $T/t0.json.gz > .local/t0.json
cd v2; rc=0
for v in t0 head; do
  if [ $v = t0 ]; then (cd $R; $X --template .local/t0.json --out .local/import-eden/eden-2026.facts.json | cut -c1-200); else (cd $R; $X | cut -c1-200); fi
  echo "== $v"
  cargo test -p sim --release --locked --test last_way -- --ignored --exact eden_keeps_every_floor_of_every_size --nocapture 2>&1 | grep -E "KEPT|kept|left:|right:|test result|^error|-->|panicked" | cut -c1-300 | tee .local-$v.txt
done
echo "== the difference"; diff <(grep KEPT .local-t0.txt | sort) <(grep KEPT .local-head.txt | sort)
exit $rc
