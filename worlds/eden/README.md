# The first Eden's data

What the page and its tests still read of the first Eden. Today's Eden is made from `worlds/templates/eden-2026.json`.

| File | Read by |
| --- | --- |
| `places.v1.json` | the source of `apps/web/src/places/eden-place-names.ts` and `WorldEdenPlaceData.ts`; tests hold them together |
| `activity-spots.v1.json` | page tests (`apps/web/test/world-activity-poses.test.ts`, `world-platform-floor.test.ts`) |
| `rides/balloon-ride.v1.json` | mirrored in `apps/web/src/things/WorldBalloonRide.ts`; a test holds them together |
| `assets/fixtures/shore-dock-proposal.v1.json` | a page test (`apps/web/src/old-worlds/WorldShore.test.ts`); its bytes are pinned in `packages/engine-contract/src/shore-scene.ts` |
| `world.json` | no program |
