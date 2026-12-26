#!/bin/bash
# TRIAL, never merged: the tests and types of the change, then its new test once more with the one line in `signed` taken back (it must fail).
out="$LOOKS_OUT/check.txt"; bad=0
W=apps/web; T="$W/src/gen-mesh/kits/work.test.ts $W/src/gen-mesh/kits/painting-easel-media.test.ts $W/src/v2-engine/sign-words.test.ts $W/src/v2-engine/creator-kinds.test.ts $W/src/v2-engine/things-then.test.ts $W/test/thing-card.test.tsx"
run() { node --import=./tools/test-harness/web-loader.mjs --test --test-concurrency=2 "$@"; }
run $T > "$out" 2>&1 || bad=1
grep -E "^(ℹ|# )|✖|not ok" "$out" | head -40
(cd $W && npx tsc --noEmit -p .) > "$LOOKS_OUT/types.txt" 2>&1; echo "types: $? ($(grep -c error "$LOOKS_OUT/types.txt") errors)"; head -8 "$LOOKS_OUT/types.txt"
D=$W/src/v2-engine; trap 'rm -f $D/l4-without.ts $D/l4-without.test.ts' EXIT
sed "s/typeof entry === 'string' ? borrowedSign(this.followOf(entry)) : own/own/" $D/creator-kinds.ts > $D/l4-without.ts
sed "s#'./creator-kinds.ts'#'./l4-without.ts'#" $D/sign-words.test.ts > $D/l4-without.test.ts
cmp -s $D/creator-kinds.ts $D/l4-without.ts && echo 'the line was not found'
run $D/l4-without.test.ts > "$LOOKS_OUT/without.txt" 2>&1; echo "without the line: $? (1 is right)"; grep "^✖" "$LOOKS_OUT/without.txt" | head -4
exit $bad
