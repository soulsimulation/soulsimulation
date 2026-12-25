cd "$(dirname "$0")/../.."
{ for i in 1 2 3; do node apps/web/src/gen-mesh/fm-time.ts 2>&1 | grep -v Warning; done
git show HEAD~1:apps/web/src/gen-mesh/scenery.mesh.ts > /dev/null 2>&1
node --test apps/web/src/gen-mesh/scenery.test.ts apps/web/src/gen-mesh/scenery-phone.test.ts apps/web/src/atmosphere/sky-depth.test.ts apps/web/src/rendering/look/ground.test.ts apps/web/src/mars-fork.test.ts apps/web/src/WorldEntityLayer.far-ground.test.ts 2>&1 | grep -E "^(✖|not ok|ℹ|  )|Error|error" | head -80
(cd apps/web && npx tsc --noEmit -p . 2>&1 | head -30; echo "TSC ${PIPESTATUS[0]}"); } | tee "$LOOKS_OUT/check.txt"
