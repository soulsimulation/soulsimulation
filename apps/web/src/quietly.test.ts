// A part loaded alone notes its error for the page's rule (phased-entry.test.ts has the rule itself).
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/quietly.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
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

// #11100: what the page fetches late, by file: how many of its parts are loaded alone, how many reload a page that takes its code from the CDN
// when they do not come, and why those do. A new one has to choose: alone, if nobody asked for it and the page goes on without it.
const ASKED = 'somebody pressed for it, or its place in the page is empty without it', PICTURE = 'the picture is wrong without it, from the start', WORLD = 'the page has no world, or cannot act in it, without it';
const TOOL = 'only by a word in the address', CAMERA = 'the camera session\'s file: to be asked';
const LATE: Record<string, readonly [alone: number, reloads: number, why?: string]> = {
  'GodPanel.tsx': [0, 3, ASKED], 'OldWorldApprovals.tsx': [0, 2, ASKED], 'Shell.tsx': [0, 8, ASKED], 'SoulHome.tsx': [0, 1, ASKED],
  'god-ui/HomeSoulCards.tsx': [0, 1, ASKED], 'god-ui/HomeSouls.tsx': [1, 1, ASKED], 'god-ui/OfferCard.tsx': [0, 1, ASKED], 'god-ui/god-panel-part.tsx': [0, 1, ASKED],
  'main.tsx': [1, 3, ASKED], 'time-panel-part.tsx': [1, 0], 'god-ui/GodButton.tsx': [1, 0], 'god-ui/home-portraits.ts': [1, 0],
  'LiveWorld.tsx': [0, 9, `${CAMERA}; its kits are ${PICTURE}`], 'WorldBroadcast.ts': [0, 2, CAMERA], 'WorldRtsCamera.ts': [0, 1, CAMERA], 'camera/broadcast-page.ts': [0, 2, CAMERA], 'place-names.ts': [0, 1, CAMERA],
  'WorldBodyModels.ts': [0, 2, PICTURE], 'build-sites-late.ts': [0, 1, PICTURE], 'creatures/looks.ts': [0, 1, PICTURE], 'gen-mesh/animals.mesh.ts': [0, 1, PICTURE], 'gen-mesh/gltf-assets.ts': [0, 1, PICTURE],
  'rendering/look/first-load.ts': [0, 1, PICTURE], 'rendering/look/sky/moons.ts': [0, 1, PICTURE], 'v2-engine/take-bodies.ts': [0, 1, PICTURE],
  'WorldEntityLayer.ts': [2, 1, WORLD], 'WorldMovedBodies.ts': [1, 0], 'moved-looks.ts': [1, 0],
  'gen-mesh/music.ts': [6, 0], 'gen-mesh/sound-start.ts': [1, 0], 'gen-mesh/sound.ts': [1, 0],
  'early-entry.ts': [0, 1, WORLD], 'god-ui/god-api.ts': [0, 1, ASKED], 'god-ui/join-api.ts': [0, 2, ASKED], 'humanoid/lab.ts': [0, 1, TOOL],
  'v2-engine/creator-catalogue.ts': [0, 1, ASKED], 'v2-engine/creator-socket.ts': [0, 1, ASKED], 'v2-engine/history.ts': [4, 0], 'v2-engine/owner-mailbox.ts': [1, 5, ASKED],
  'v2-engine/replica-served.ts': [0, 1, WORLD], 'v2-engine/use-v2-souls.ts': [0, 4, WORLD],
};
test('#11100: every part the page fetches late has chosen whether its failure reloads the page', () => {
  const src = new URL('./', import.meta.url), found: Record<string, number[]> = {};
  for (const f of readdirSync(src, { recursive: true }) as string[]) { if (!/(?<!\.test)\.tsx?$/.test(f)) continue;
    const code = readFileSync(new URL(f, src), 'utf8').split('\n').filter((l) => !/^\s*(\/\/|\*|\/\*)/.test(l)).join('\n');
    const all = code.match(/(?<!typeof )\bimport\((?:\/\*.*?\*\/ ?)?['"\w][^()]*\)(?!\.[A-Z])/g)?.length ?? 0, alone = code.match(/loadAlone\(\(\) ?=> ?import\(/g)?.length ?? 0;
    if (all) found[f] = [alone, all - alone]; }
  assert.deepEqual(found, Object.fromEntries(Object.entries(LATE).map(([f, [alone, reloads]]) => [f, [alone, reloads]])), 'a new late part: loadAlone (quietly.ts), or a word here on why its failure reloads the page');
  for (const [f, [, reloads, why]] of Object.entries(LATE)) assert.equal(!!why, reloads > 0, f);
});
