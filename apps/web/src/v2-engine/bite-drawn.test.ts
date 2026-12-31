// #10373: a bite of a held thing or a sip from it, from the world's records through the page's own bridge, takes and people
// onto a real rig, window after window, as the live page draws them. No kind is named in the code under test.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { V2Bridge } from './bridge.ts';
import { seededLooksReady } from './take-bodies.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { CHARACTER_WIRE } from '../../../../mars/viewer/app/engine-view/character-wire.ts';
import { HumanViews, setHumanGround } from '../../../../mars/viewer/app/engine-view/humans.ts';
import { templateFromGltf } from '../../../../mars/viewer/app/engine-view/people.ts';
import { TakePeople } from '../../../../mars/viewer/app/engine-view/take-replay.ts';

await seededLooksReady();
const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, FRAME = 1_000_000 / 30, S = T0 + 6_000_000;
const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
async function template(name: string) {
  const loader = new GLTFLoader();
  loader.register(() => ({ name: 'bite-drawn-material', loadMaterial: async () => new THREE.MeshStandardMaterial() }));
  const read = async (file: string) => { const b = await readFile(rigDir + '/' + file); return loader.parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), ''); };
  const wire = CHARACTER_WIRE[name as keyof typeof CHARACTER_WIRE], mesh = await read(wire.mesh);
  mesh.animations = (await read(wire.clips)).animations;
  return templateFromGltf(name, mesh);
}
const BODY = 'souls:humanoid@1', family = { kind: BODY, resources: [{ name: 'souls:hand-left', class: 2 as const, slot: 1 }, { name: 'souls:hand-right', class: 2 as const, slot: 2 }] };
/** `drawn`: the page has a picture of the thing itself; without one its hand is held as an older carried thing's is.
 *  How high the palms are at each moment from 1 s before the move to 4 s after it began, m. */
function play(tpl: Awaited<ReturnType<typeof template>>, slot: 1 | 2, kind: string, drawn: boolean) {
  const b = new V2Bridge({ rulesVersion: 'bite-drawn/1' }), hand = slot === 1 ? 'souls:hand-left' : 'souls:hand-right';
  const node = (id: string, parent: string | null, kind: string, extra = {}) => ({ id, parent, kind, pos: [0, 0, 0] as [number, number, number], slot: null as number | null, rot: [Q, 0, 0, 0] as [number, number, number, number], at: null, ...extra });
  b.receive({ t: 'snapshot', s: { nodes: [node('w.0', null, 'souls:place@1', { family }), node('b.7', 'w.0', BODY, { soul: 'fixture-soul', at: T0 }), node('c.1', 'b.7', kind, { slot })], removed: [] } as never });
  const move = { body: 'b.7', name: 'souls:consume', target: 'c.1', limbs: [hand, 'souls:voice'], contact: 'rim', run: 'r1', start: S, ends: [S + 800_000, S + 2_000_000, S + 2_600_000] };
  for (let n = 0; n < 26; n++) {
    const from = T0 + n * PART, to = from + PART, here = (t: number) => t >= from && t < to;
    b.receive({ t: 'part', p: { number: n, from, to, removed: [], samples: [], nodes: [], moves: here(S) ? [move] : [], runEnds: here(S + 2_600_000) ? [{ body: 'b.7', run: 'r1', at: S + 2_600_000, how: 'done' }] : [] } } as never);
  }
  const takes = b.view.takes.chunks.map((c) => c.take as unknown as Take).sort((x, y) => x.startTick - y.startTick);
  const picture = () => { if (!drawn) return null; const object = new THREE.Mesh(new THREE.BoxGeometry(.08, .08, .08), new THREE.MeshBasicMaterial()); return { object, grip: [0, .04, 0] as [number, number, number], bounds: { min: [-.04, 0, -.04] as [number, number, number], max: [.04, .08, .04] as [number, number, number] }, dispose() { object.geometry.dispose(); } }; };
  const people = new TakePeople(takes[0], { heldPicture: picture as never }), views = (people as unknown as { humans: HumanViews }).humans, out: { s: number; left: number; right: number }[] = [];
  const setFrame = views.setFrame.bind(views); views.setFrame = (s, ...more) => setFrame(s.map(({ bodyModel: _, ...p }) => p as never), ...more);
  people.setTemplates([tpl]);
  try {
    for (let t = S - 1_000_000; t < S + 4_000_000; t += FRAME) {
      const tick = t / 50_000, take = takes.find((x) => x.startTick <= tick && tick < x.startTick + x.ticks)!;
      people.setTake(take); people.setWaterHistory(takes.filter((x) => x.startTick <= take.startTick && x.startTick + x.ticks >= tick - 80));
      people.show((tick - take.startTick) * 0.05, t / 1e6); people.heldAgain();
      const arms = (Object.values(views.bones())[0] as unknown as { arms: { side: 'left' | 'right'; palm: number[] }[] }).arms, y = (side: string) => arms.find((a) => a.side === side)!.palm[1];
      out.push({ s: (t - S) / 1e6, left: y('left'), right: y('right') });
    }
  } finally { people.dispose(); }
  return out;
}

test('a bite or a sip is drawn with the hand its record names, up by its first end and down by its last', async () => {
  setHumanGround(() => 0);
  try {
    const tpl = await template(Object.keys(CHARACTER_WIRE)[0]);
    for (const slot of [1, 2] as const) for (const [kind, drawn] of [['fixture:thing@1', true], ['eden:apple@1', false], ['eden:cup_of_coffee@1', false]] as const) {
      const way = play(tpl, slot, kind, drawn), side = slot === 1 ? 'left' : 'right', at = (s: number) => way.find((f) => f.s >= s)!, say = `${side}, ${kind}, ${drawn ? 'with' : 'without'} a picture of its own`;
      for (const s of [1, 1.5, 1.9]) assert.ok(at(s)[side] - at(-.5)[side] > .15, `${say}: at the mouth at ${s} s: ${at(s)[side]} m, held at ${at(-.5)[side]} m`);
      for (const s of [0, 2.9, 3.5]) assert.ok(Math.abs(at(s)[side] - at(-.5)[side]) < .05, `${say}: held as before at ${s} s`);
    }
  } finally { setHumanGround(null); }
});
