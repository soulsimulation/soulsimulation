#!/bin/bash
# the page's own tests of the ground, mine beside them, then each new part of the change taken out in turn
set -o pipefail; cd "$GITHUB_WORKSPACE"; mkdir -p out; export BRAIN_MODE=fake
run() { node --import=./tools/test-harness/web-loader.mjs --test --test-reporter=tap "$@" 2>&1; }
T="apps/web/src/WorldEntityLayer.far-ground.test.ts apps/web/src/WorldEntityLayer.ground-time.test.ts apps/web/src/ground-size.test.ts apps/web/src/v2-engine/source/sheet-ground.test.ts apps/web/src/v2-engine/source/stream-scene.test.ts"
MORE=$(ls apps/web/src/v2-engine/*.test.ts apps/web/src/v2-engine/source/*.test.ts apps/web/src/WorldEntityLayer*.test.ts | grep -v rd-land | tr '\n' ' ')
echo "== mine"; run apps/web/src/rd-land.test.ts | grep -E "SAME|OTHER|U5|went|simple|^not ok|^ok|error:|rror" | cut -c1-900
echo "== all page tests of the engine and the layer"; run $MORE > out/all.log; grep -E "^not ok|^# (tests|pass|fail)" out/all.log | cut -c1-200
W=apps/web/src/WorldEntityLayer.ts M=apps/web/src/ground-maker.ts Z=apps/web/src/ground-size.ts S=apps/web/src/v2-engine/source/stream-scene.ts E=apps/web/src/v2-engine/world-state.ts R=apps/web/src/v2-engine/source/worker.ts U=apps/web/src/v2-engine/use-v2-souls.ts
brk() { local name=$1 f=$2; cp "$f" out/keep; F="$3" T2="$4" node -e 'const fs=require("fs"),f=process.argv[1],s=fs.readFileSync(f,"utf8"),n=s.split(process.env.F).length-1; if(n!==1){console.log("NOT FOUND ONCE",n);process.exit(1)} fs.writeFileSync(f,s.replace(process.env.F,()=>process.env.T2))' "$f" || { cp out/keep "$f"; echo "break $name: not made"; return; }; local o; o=$(run $T $EXTRA | grep -E "^not ok" | cut -c1-110 | head -3 | tr '\n' ';'); cp out/keep "$f"; echo "break $name: ${o:-NOT CAUGHT}"; }
EXTRA="$(ls apps/web/src/v2-engine/world-state*.test.ts apps/web/src/v2-engine/source/far-ground-worker.test.ts apps/web/src/v2-engine/source/stream-decode.test.ts 2>/dev/null | tr '\n' ' ')"
echo "== whole first: $(run $T $EXTRA | grep -cE '^not ok') red"
brk "a remade thing is not drawn anew" $E "|| remade(before, n))" ")"
brk "one in a hand is drawn" $E "else if (!this.hidden.has(o)) ids.add(id);" "else ids.add(id);"
brk "a kept thing's new make is lost" $E "else this.stash.set(o, now);" "else void now;"
brk "page opened large is not known as large" $S "this.done = true; this.names = ground.far ?? null;" "this.done = true;"
brk "small again is not told" $S "groundTime.now = tileHeights(n); groundTime.sheets = null;" "groundTime.now = tileHeights(n);"
brk "a waiting small ground outlives small again" $S "this.names = null; groundTime.named = null; groundTime.now" "this.names = null; groundTime.now"
brk "sheets are taken before all are here" $S "if (this.names && this.sheets().has(this.names)) groundTime" "if (this.names) groundTime"
brk "no turn when a sheet comes" $S "this.offer(); if (this.done) this.turn(); }" "this.offer(); }"
brk "bounds after the ground" $S "if (n.farBox) groundTime.box = n.farBox; this.turn(); return;" "this.turn(); return;"
brk "squares outside stay" $M "if (land) for (const k of [...host.sectors.keys()]) if (!inside(k)) host.dropSector(k);" ""
brk "the simple ground keeps its squares" $M "if (land && host.far) host.rebuildTerrain();" ""
brk "the sea stays" $M "if (land) host.rebuildWater();" ""
brk "the horizon stays" $M "if (land || at.some(" "if (at.some("
brk "what was being made goes on" $M "this.job?.steps.return(undefined); this.job = null; this.owed.clear(); }" "}"
brk "bounds the world says are not heard" $Z "if (past >= 0 && past < tileM) return said![i];" "void past;"
brk "a large world's bounds are not followed" $W "this.boxTaken = box; const extent = landIn(box, groundTime.bounds); if" "this.boxTaken = box; const extent = m.ground().extent; if"
brk "no wait for the squares round the camera" $W "sheets.first([[e.x, e.z]], got?.REAL_WITHIN_M ?? 0, LAND_FIRST_MS)" "Promise.resolve(got)"
brk "sheets taken though small again" $W "this.formNext = null; if (groundTime.sheets !== sheets || this.model !== m || !this.active) return;" "this.formNext = null;"
brk "the old simple ground stays" $W "this.groundShown = land ? null : to as Heights; this.dropFar(); }" "this.groundShown = land ? null : to as Heights; }"
brk "things on fresh land are not settled" $W "if (fresh.size) this.settle(fresh);" ""
brk "water and horizon stay in a large world" $W "this.rebuildTerrain(); this.buildHorizon(); this.rebuildWater(); this.groundChanges.count++;" "this.rebuildTerrain(); this.groundChanges.count++;"
brk "the bounds' place is not read" $R "if (f.get(20) === 'eden:extent') rec.bounds = true;" ""
brk "later things have no maker" $U "world.makes = (ids, nodes) => laterScene(ids, nodes as never);" ""
exit 0
