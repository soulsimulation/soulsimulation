#!/bin/bash
# the added cases, one at a time, each with its time; then the same with the history's rows (another branch's two files)
cd "$GITHUB_WORKSPACE"; H=node
one() { local s=$SECONDS; timeout 420 node --import=./tools/test-harness/web-loader.mjs --test --test-reporter=tap --test-name-pattern="^$1 " apps/web/src/rd-land.test.ts > out.txt 2>&1; echo "== $1 exit $? after $((SECONDS - s)) s"; grep -E "SAME|OTHER|U5|U6|went|simple|^not ok|error:|rror" out.txt | grep -v "RD OTHER" | cut -c1-900 | head -40; }
git fetch -q --depth 1 origin 823eb65022f365fdde48dccb66c59c84056943de && git checkout -q FETCH_HEAD -- apps/web/src/LiveWorld.tsx apps/web/src/WorldCameraSpeed.ts apps/web/src/WorldNavigation.ts apps/web/src/WorldRtsCamera.ts apps/web/src/v2-engine/ground-time.test.ts apps/web/src/v2-engine/ground-versions.ts apps/web/src/v2-engine/history-worker.ts && echo "== with the history's rows: $(grep -c groundsOf apps/web/src/v2-engine/ground-versions.ts) lines name them"
for t in U4 U6; do one $t; done
TS=$(ls apps/web/src/v2-engine/*.test.ts apps/web/src/v2-engine/source/*.test.ts apps/web/src/WorldEntityLayer*.test.ts apps/web/src/ground-size.test.ts | tr "\n" " "); node --import=./tools/test-harness/web-loader.mjs --test --test-reporter=tap $TS > all.txt 2>&1; grep -E "^not ok|^# (tests|pass|fail)" all.txt | cut -c1-200
exit 0
