#!/bin/bash
# the added cases, one at a time; then with the simple ground made anew whenever its land's edge is another
cd "$GITHUB_WORKSPACE"
one() { local s=$SECONDS; timeout 420 node --import=./tools/test-harness/web-loader.mjs --test --test-reporter=tap --test-name-pattern="^$1 " apps/web/src/rd-land.test.ts > out.txt 2>&1; echo "== $1 exit $? after $((SECONDS - s)) s"; grep -E "SAME|OTHER|U5|U6|went|simple|^not ok|error:|rror" out.txt | grep -v "RD OTHER" | cut -c1-900 | head -40; }
for t in U1 U2 U3; do one $t; done
F='had.nz === now.nz;' T='had.nz === now.nz && String(this.tileRange()) === String((this.far as unknown as { tiles: number[] }).tiles);' node -e 'const fs=require("fs"),f="apps/web/src/WorldEntityLayer.ts",s=fs.readFileSync(f,"utf8");if(s.split(process.env.F).length!==2)throw 1;fs.writeFileSync(f,s.replace(process.env.F,()=>process.env.T))' && echo "== with it made anew when the edge moves"
for t in U2 U3 U5; do one $t; done
TS=$(ls apps/web/src/WorldEntityLayer*.test.ts apps/web/src/ground-size.test.ts apps/web/src/FarGround*.test.ts | tr "\n" " "); node --import=./tools/test-harness/web-loader.mjs --test --test-reporter=tap $TS > all.txt 2>&1; grep -E "^not ok|^# (tests|pass|fail)" all.txt | cut -c1-200
exit 0
