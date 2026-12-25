#!/bin/bash
# only the added cases, one at a time, each with its time
cd "$GITHUB_WORKSPACE"; for t in U1 U2 U3 U4 U5; do s=$SECONDS; timeout 420 node --import=./tools/test-harness/web-loader.mjs --test --test-reporter=tap --test-name-pattern="^$t " apps/web/src/rd-land.test.ts > out.txt 2>&1; echo "== $t exit $? after $((SECONDS - s)) s"; grep -E "SAME|OTHER|U5|went|simple|^not ok|error:|rror" out.txt | grep -v "RD OTHER" | cut -c1-1000 | head -40; done; exit 0
