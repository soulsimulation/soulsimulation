#!/bin/bash
# the added cases, one at a time, each with its time; then the same with the history's rows (another branch's two files)
cd "$GITHUB_WORKSPACE"; H=node
one() { local s=$SECONDS; timeout 420 node --import=./tools/test-harness/web-loader.mjs --test --test-reporter=tap --test-name-pattern="^$1 " apps/web/src/rd-land.test.ts > out.txt 2>&1; echo "== $1 exit $? after $((SECONDS - s)) s"; grep -E "SAME|OTHER|U5|went|simple|^not ok|error:|rror" out.txt | grep -v "RD OTHER" | cut -c1-900 | head -40; }
for t in U1 U2 U3 U4 U5; do one $t; done
git fetch -q --depth 1 origin 823eb65022f365fdde48dccb66c59c84056943de && git checkout -q FETCH_HEAD -- apps/web/src/v2-engine/ground-versions.ts apps/web/src/v2-engine/history-worker.ts apps/web/src/v2-engine/ground-versions.test.ts && echo "== with the history's rows"
for t in U4 U6; do one $t; done
exit 0
