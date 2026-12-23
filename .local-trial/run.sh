set -uo pipefail
R=$PWD; F=$R/.local/import-eden; mkdir -p $F; rc=0
cd v2; cargo fmt --all -- --check | head -40; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== FMT FAILED"; }; cd ..
bash v2/tools/ci.sh quick 2>&1 | tail -3
for m in "" "--map content/worlds/eden/map.json"; do
  echo "== export $m"
  node v2/tools/import-eden/export/export.ts $m | cut -c1-200
  (cd v2; cargo test --release --locked -p sim --test rebuild eden_an_edit -- --ignored --nocapture 2>&1 | grep -E "#3276|A1|A2|left:|right:|panicked|test result|^error"; exit ${PIPESTATUS[0]}) || { rc=1; echo "== FAILED"; }
done
cd v2; echo "== the rest of the file"; cargo test --release --locked -p sim --test rebuild 2>&1 | grep -E "^test |test result"; [ ${PIPESTATUS[0]} = 0 ] || rc=1
echo "== clippy"; cargo clippy -p sim --all-targets --locked -- -D warnings 2>&1 | tail -4; [ ${PIPESTATUS[0]} = 0 ] || rc=1
echo "== exit $rc"; exit $rc
