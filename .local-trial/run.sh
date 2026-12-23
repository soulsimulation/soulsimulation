set -uo pipefail
node v2/tools/import-eden/export/export.ts | cut -c1-200
cd v2; cargo test --release --locked -p sim --test last_way eden_keeps -- --ignored --nocapture 2>&1 | grep -E "KEPT|kept, |test result" | cut -c1-260; exit ${PIPESTATUS[0]}
