#!/bin/bash
# the added cases, one at a time; then with the simple ground made anew whenever its land's edge is another
cd "$GITHUB_WORKSPACE"
one() { local s=$SECONDS; timeout 420 node --import=./tools/test-harness/web-loader.mjs --test --test-reporter=tap --test-name-pattern="^$1 " apps/web/src/rd-land.test.ts > out.txt 2>&1; echo "== $1 exit $? after $((SECONDS - s)) s"; grep -E "SAME|OTHER|U5|U6|went|simple|^not ok|error:|rror" out.txt | grep -v "RD OTHER" | cut -c1-900 | head -40; }
for t in U2 U3 U5 U7; do one $t; done
exit 0
