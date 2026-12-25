cd "$(dirname "$0")/../.."
{ for i in 1 2 3; do for f in fm-time-old fm-time; do node apps/web/src/gen-mesh/$f.ts 2>&1 | grep -E "TIME|Error"; done; done
node --test --test-reporter=tap apps/web/src/gen-mesh/scenery.test.ts apps/web/src/gen-mesh/scenery-phone.test.ts apps/web/src/atmosphere/sky-depth.test.ts apps/web/src/rendering/look/ground.test.ts apps/web/src/mars-fork.test.ts apps/web/src/rendering/look/sky/sky.test.ts $(ls apps/web/src/daylight*.test.ts 2>/dev/null) apps/web/src/WorldEntityLayer.far-ground.test.ts > /tmp/fm-tap.$$ 2>&1
grep -E "^# (tests|pass|fail|skipped)" /tmp/fm-tap.$$; grep -A14 -E "^ *not ok" /tmp/fm-tap.$$ | head -60; rm -f /tmp/fm-tap.$$
(cd apps/web && npx tsc --noEmit -p . > "$LOOKS_OUT/tsc.txt" 2>&1; echo "TSC $?"; grep -v fm- "$LOOKS_OUT/tsc.txt" | head -20); } | tee "$LOOKS_OUT/check.txt"
