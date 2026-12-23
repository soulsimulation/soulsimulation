set -uo pipefail
R=$PWD; rc=0
node v2/tools/import-eden/export/export.ts | cut -c1-200
node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out .local/import-eden/mars-two.facts.json | cut -c1-200
cp worlds/templates/eden-2026.json /tmp/mine.json
(cd v2 && cargo fmt --all -- --check && echo "fmt ok") || rc=1
(cd v2 && cargo clippy -p sim --all-targets --locked -- -D warnings 2>&1 | tail -3; exit ${PIPESTATUS[0]}) || rc=1
cd v2
for t in access last_way chiba_crossings; do echo "== $t"; cargo test --release --locked -p sim --test $t -- --include-ignored --nocapture 2>&1 | tee /tmp/$t.txt | grep -E "^test |test result|panicked|left:|right:|kept, |^error" | cut -c1-260; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $t FAILED"; }; done
cd $R; git fetch -q --depth 1 origin main; git worktree add -q /tmp/main FETCH_HEAD; ln -s $R/node_modules /tmp/main/node_modules
for d in packages/world-compiler packages/generators; do [ -d $R/$d/node_modules ] && ln -s $R/$d/node_modules /tmp/main/$d/node_modules; done
cd /tmp/main; node v2/tools/import-eden/export/export.ts | cut -c1-200; cd v2
CARGO_TARGET_DIR=$R/v2/target cargo test --release --locked -p sim --test last_way eden_keeps -- --ignored --nocapture > /tmp/main.txt 2>&1; grep "test result" /tmp/main.txt
echo "== rows: main (<) against this branch (>)"; diff <(grep "KEPT Eden" /tmp/main.txt | sort) <(grep "KEPT Eden" /tmp/last_way.txt | sort) | cut -c1-240
exit $rc
