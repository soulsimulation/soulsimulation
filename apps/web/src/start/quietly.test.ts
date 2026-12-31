// A part loaded alone notes its error for the page's rule (phased-entry.test.ts has the rule itself).
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/start/quietly.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { ALONE } from './app-cdn.ts';
import { loadAlone } from './quietly.ts';

test('a part loaded alone that does not come: its asker is told, and its error is noted before a timer set at the failure runs', async () => {
  const noted = () => (globalThis as unknown as Record<string, WeakSet<object> | undefined>)[ALONE];
  assert.equal(await loadAlone(async () => 'here'), 'here'); assert.equal(noted(), undefined);
  const error = Error('gone'); let seen: boolean | undefined;
  // as the build's import does: the event (where the page's rule sets its timer), then the same error to the asker
  await assert.rejects(loadAlone(async () => { await null; setTimeout(() => { seen = noted()?.has(error); }, 0); throw error; }), /gone/);
  await new Promise((ok) => setTimeout(ok, 5)); assert.equal(seen, true);
  assert.equal(noted()!.has(Error('gone')), false, 'only that one');
});

test('Broadcast\'s camera planner does not come the first time: it is asked for once more, comes, and the page is not loaded anew', async () => {
  const noted = () => (globalThis as unknown as Record<string, WeakSet<object> | undefined>)[ALONE], errors: Error[] = [];
  const hook = registerHooks({ resolve(at, ctx, next) { if (at.endsWith('/broadcast-page.ts') && !errors.length) { errors.push(Error('not there')); throw errors[0]; }
    return at.endsWith('/broadcast-page.ts') ? { url: 'data:text/javascript,export class BroadcastStage {}', shortCircuit: true } : next(at, ctx); } });   // a stand-in: the planner itself wants a browser
  const { WorldBroadcast } = await import('../camera/WorldBroadcast.ts'), b = new WorldBroadcast({ retryMs: 5, views: () => new Promise(() => {}) }, 1) as unknown as { stage: object | null };
  for (let i = 0; i < 400 && !b.stage; i++) await new Promise((ok) => setTimeout(ok, 10));
  hook.deregister();
  assert.equal(errors.length, 1); assert.equal(noted()?.has(errors[0]), true, 'the page\'s rule leaves it alone'); assert.ok(b.stage, 'the planner is here');
});

// #11100: what the page fetches late, by file: how many of its parts are loaded alone, how many reload a page that takes its code from the CDN
// when they do not come, and why those do. A new one has to choose: alone, if nobody asked for it and the page goes on without it.
const ASKED = 'somebody pressed for it, or its place in the page is empty without it', PICTURE = 'the picture is wrong without it, from the start', WORLD = 'the page has no world, or cannot act in it, without it';
const TOOL = 'only by a word in the address', BODY = 'a body is drawn plainer without it; not loaded alone yet (this list did not read these files before #12300)';
const LATE: Record<string, readonly [alone: number, reloads: number, why?: string]> = {
  'hud/GodPanel.tsx': [0, 3, ASKED], 'account/OldWorldApprovals.tsx': [0, 2, ASKED], 'hud/Shell.tsx': [0, 8, ASKED], 'souls/SoulHome.tsx': [0, 1, ASKED],
  'god-ui/HomeSoulCards.tsx': [0, 1, ASKED], 'god-ui/HomeSouls.tsx': [1, 1, ASKED], 'god-ui/OfferCard.tsx': [0, 1, ASKED], 'god-ui/god-panel-part.tsx': [0, 1, ASKED],
  'start/main.tsx': [1, 3, ASKED], 'hud/time-panel-part.tsx': [1, 0], 'god-ui/BuildBar.tsx': [1, 0], 'god-ui/V2PairDialog.tsx': [1, 0], 'god-ui/GodButton.tsx': [1, 0], 'god-ui/god-early.ts': [1, 0], 'god-ui/home-portraits.ts': [1, 0],
  'world/LiveWorld.tsx': [2, 6, `${ASKED}; its kits: ${PICTURE}`], 'camera/WorldBroadcast.ts': [3, 0], 'camera/WorldRtsCamera.ts': [0, 1, ASKED], 'camera/broadcast-page.ts': [3, 0], 'camera/heart-load.ts': [1, 0], 'camera/space-map/client.ts': [1, 0], 'places/place-names.ts': [1, 0],
  'people/WorldBodyModels.ts': [0, 2, PICTURE], 'things/build-sites-late.ts': [0, 1, PICTURE], 'creatures/looks.ts': [0, 1, PICTURE], 'gen-mesh/animals.mesh.ts': [0, 1, PICTURE], 'gen-mesh/gltf-assets.ts': [0, 1, PICTURE],
  'rendering/look/first-load.ts': [0, 1, PICTURE], 'rendering/look/sky/moons.ts': [0, 1, PICTURE], 'rendering/look/still-sun.ts': [1, 0], 'rendering/look/town-shade.ts': [1, 0], 'v2-engine/take-bodies.ts': [0, 1, PICTURE],
  'fx/given-off-late.ts': [1, 0], 'world/WorldEntityLayer.ts': [3, 1, WORLD], 'things/WorldMovedBodies.ts': [1, 0], 'things/moved-looks.ts': [1, 0],
  'gen-mesh/music.ts': [6, 0], 'gen-mesh/sound-start.ts': [1, 0], 'gen-mesh/sound.ts': [1, 0], 'gen-mesh/struck-swing.ts': [2, 0],
  'camera/scenes-load.ts': [0, 1, 'none: it is loaded alone too, by the name `from`'], 'camera/interior-load.ts': [0, 1, 'none: it is loaded alone too, by the name `from`'],
  'score/playlist/engine.mjs': [0, 45, 'none: each piece is loaded alone, by gen-mesh/music.ts fetchPiece'],
  'ground/WorldGeometry.ts': [0, 1, PICTURE], 'light/WorldAtmosphere.ts': [1, 0],
  'start/early-entry.ts': [0, 1, WORLD], 'god-ui/god-api.ts': [0, 1, ASKED], 'god-ui/edit-preview-part.ts': [0, 1, 'none: it is loaded alone too, by the name `load`'], 'god-ui/join-api.ts': [0, 2, ASKED], 'humanoid/lab.ts': [0, 1, TOOL],
  'v2-engine/bridge.ts': [2, 0], 'v2-engine/creator-catalogue.ts': [0, 1, ASKED], 'v2-engine/creator-socket.ts': [0, 1, ASKED], 'v2-engine/history.ts': [5, 0], 'v2-engine/kind-entries.ts': [0, 1, 'only in a development build'], 'v2-engine/owner-mailbox.ts': [1, 5, ASKED],
  'v2-engine/replica-served.ts': [0, 1, WORLD], 'v2-engine/use-v2-souls.ts': [0, 4, WORLD],
  'people/activity-poses.ts': [0, 1, BODY], 'people/floaters.ts': [0, 1, BODY], 'people/human-appearance.ts': [0, 3, PICTURE], 'people/humans.ts': [0, 6, BODY], 'people/lie-in.ts': [0, 1, BODY], 'replay/take-replay.ts': [0, 2, BODY],
};
test('#11100: every part the page fetches late has chosen whether its failure reloads the page', () => {
  const src = new URL('../', import.meta.url), found: Record<string, number[]> = {};
  for (const f of readdirSync(src, { recursive: true }) as string[]) { if (!/(?<!\.test)\.(tsx?|mjs)$/.test(f) || /^old-worlds\/content\/.*-check\.mjs$/.test(f)) continue;
    const code = readFileSync(new URL(f, src), 'utf8').split('\n').filter((l) => !/^\s*(\/\/|\*|\/\*)/.test(l)).join('\n');
    const all = code.match(/(?<!typeof )\bimport\((?:\/\*.*?\*\/ ?)?['"\w][^()]*\)(?!\.[A-Z])/g)?.length ?? 0, alone = code.match(/loadAlone\(\(\) ?=> ?import\(/g)?.length ?? 0;
    if (all) found[f] = [alone, all - alone]; }
  assert.deepEqual(found, Object.fromEntries(Object.entries(LATE).map(([f, [alone, reloads]]) => [f, [alone, reloads]])), 'a new late part: loadAlone (quietly.ts), or a word here on why its failure reloads the page');
  for (const [f, [, reloads, why]] of Object.entries(LATE)) assert.equal(!!why, reloads > 0, f);
});
