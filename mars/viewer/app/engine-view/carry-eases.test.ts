// A carry by several, drawn picture by picture from the first hand on it to the last one off: no hand and no elbow goes further in one
// picture than an arm swings, and from the moment the world says a hand holds the thing until it lets go, it is there. The carriers come
// and go a tick or three apart, and while the thing goes up or down every hand moves on it, so the crew has a record for each tick.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { carryPageAt } from '../../../../apps/web/src/v2-engine/carry-page.ts';
import type { CarryGrips } from '../../../../apps/web/src/v2-engine/source/carry-record.ts';
import type { NodeRec, PartRec } from '../../../../apps/web/src/v2-engine/source/source.ts';
import { bundledEntries, CarriedParts } from '../../../../apps/web/src/v2-engine/take-parts.ts';
import { CHARACTER_CLIPS, CHARACTER_WIRE } from './character-wire.ts';
import { HumanViews, setHumanGround, type SampledHuman } from './humans.ts';
import { templateFromGltf } from './people.ts';

const dir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../public/modular/environment/', import.meta.url));
async function template(name: 'woman' | 'casual') {
  const loader = new GLTFLoader(), wire = CHARACTER_WIRE[name];
  const load = async (file: string, hash: string) => { const b = await readFile(`${dir}/${file}`); assert.equal(createHash('sha256').update(b).digest('hex'), hash); return loader.parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer, ''); };
  const mesh = await load(wire.mesh, wire.meshSHA256); mesh.animations = (await load(wire.clips, CHARACTER_CLIPS[wire.clips].sha256)).animations; return templateFromGltf(name, mesh);
}

/** The elbow of that arm (the arms are in the order `bones` has them). */
const elbowOf = (v: HumanViews, id: string, side: 'left' | 'right') => (v as unknown as { views: Map<string, { arms: { lower: THREE.Object3D }[] }> }).views.get(id)!
  .arms[v.bones(id)[id].arms.findIndex((a) => a.side === side)].lower.getWorldPosition(new THREE.Vector3());

const Q = 2 ** 30, T0 = 100_000_000, TICK = 50_000, PICTURE = 1e6 / 60, I: [number, number, number, number] = [Q, 0, 0, 0];
/** Who holds the table (its top at `y` m) from when to when, ms: c takes a's place while b and d go on. */
const HOLDS: Record<string, [number, number][]> = { a: [[0, 1450]], b: [[100, 3150]], c: [[1500, 3200]], d: [[150, 3000]] };
const END = 3200, SLIDES = (ms: number) => ms < 800 || ms > 1200 && ms < 1700 || ms > 2700; // while the hands move on it
/** Where each stands and holds: two at each end, facing one another. */
const SPOT: Record<string, { x: number; z: number; yaw: number }> = { a: { x: -.35, z: -.3, yaw: 0 }, b: { x: -.35, z: .3, yaw: 0 }, c: { x: -.35, z: -.3, yaw: 0 }, d: { x: 2.35, z: 0, yaw: Math.PI } };

for (const [how, top] of [['at the hip', .95], ['over the head', 1.9]] as const) test(`four carry a table ${how}, one in another's place: no arm jumps, and each hand is on it while the world says so`, async () => {
  const parts = new CarriedParts({ apply: () => {} }, bundledEntries({ table: { kind: 'fixture:table', points: { g: { at_mm: [0, 0, 0] } }, geometry: { bounds_mm: [2000, 40, 900] } } }));
  const n = (id: string, parent: string | null, extra: Partial<NodeRec> = {}): NodeRec => ({ id, parent, kind: 'fixture:table', slot: null, pos: [0, 0, 0], rot: I, at: null, ...extra }), ids = Object.keys(HOLDS);
  const um = (m: number) => Math.round(m * 1e6), turned = (yaw: number): [number, number, number, number] => [Math.round(Math.cos(yaw / 2) * Q), 0, Math.round(-Math.sin(yaw / 2) * Q), 0];
  parts.receive({ t: 'snapshot', s: { nodes: [n('ground', null), n('crew', 'ground'), n('table', 'ground', { pos: [0, um(top), 0] }), ...ids.map((b) => n(b, 'ground', { kind: 'souls:body', soul: 's-' + b, pos: [um(SPOT[b].x), 0, um(SPOT[b].z)], rot: turned(SPOT[b].yaw) }))], removed: [] } });
  const holding = (ms: number) => ids.filter((b) => HOLDS[b].some(([from, to]) => from <= ms && ms < to));
  const grips = (ms: number, bodies: string[], phase = 'souls:carry'): CarryGrips => ({ crew: 'crew', load: 'table', phase, sinceUs: T0 + ms * 1000, holds: bodies.map((b) => {
    const s = SPOT[b], at = s.yaw ? 2 : 0, slide = .01 * Math.sin(ms / 400) * (SLIDES(ms) ? 1 : 0), side = s.yaw ? -1 : 1;
    return { body: b, grip: 'point:' + b, gripUm: [um(at), 0, um(s.z)], handsUm: [[um(at + slide), 0, um(s.z - .15 * side)], [um(at + slide), 0, um(s.z + .15 * side)]] }; }) });
  const changes: { at: number; node: string; grips?: CarryGrips; members?: { body: string; role: string; soul: string; link: string; intent: string }[] }[] = []; let was = '';
  for (let ms = 0; ms <= END; ms += 50) {
    const bodies = holding(ms), key = bodies.join();
    if (key !== was) changes.push({ at: T0 + ms * 1000, node: 'crew', members: bodies.map((body) => ({ body, role: 'souls:side', soul: 's-' + body, link: 'l', intent: 'i' })) });
    if (key !== was || SLIDES(ms)) changes.push({ at: T0 + ms * 1000, node: 'crew', grips: bodies.length ? grips(ms, bodies) : grips(ms, holding(ms - 50), 'souls:released') });
    was = key;
  }
  parts.receive({ t: 'part', p: { number: 1, from: T0 - 1e6, to: T0 + 5e6, nodes: [], removed: [], samples: [], hash: true, carryChanges: changes } as PartRec });

  const templates = await Promise.all((['woman', 'casual'] as const).map(template)), v = new HumanViews(); v.setTemplates(templates); v.setBodyTemplates(new Map(templates.map((t) => [t.name, t]))); setHumanGround(() => 0);
  const byBody = new Map(ids.map((b) => [b, 'draw-' + b])), last = new Map<string, THREE.Vector3>(); let far = { by: 0, what: '' }, off = { by: 0, what: '' };
  try {
    for (let k = -30; k * PICTURE < (END + 500) * 1000; k++) {
      const at = Math.round(T0 + k * PICTURE), page = carryPageAt(at, byBody, parts)!, ms = (at - T0) / 1000;
      assert.deepEqual(page.errors, [], `${ms} ms`);
      v.setFrame(ids.map((b, i) => { const c = page.bodies['draw-' + b], s = SPOT[b]; return { id: 'draw-' + b, p: [s.x, 0, s.z], yaw: s.yaw, walk: 0, walkDist: 0, restAge: 10, activity: 'idle', bodyModel: i % 2 ? 'casual' : 'woman', ...(c ? { hands: c.hands, carryWeight: c.weight } : {}) } as SampledHuman; }), 100 + k / 60); v.render(1);
      for (const b of ids) for (const side of ['left', 'right'] as const) {
        const palm = new THREE.Vector3(); assert.ok(v.palmOf('draw-' + b, side, palm)); const elbow = elbowOf(v, 'draw-' + b, side);
        for (const [name, p] of [['hand', palm], ['elbow', elbow]] as const) {
          const key = `${b}'s ${side} ${name}`, before = last.get(key); if (before && before.distanceTo(p) > far.by) far = { by: before.distanceTo(p), what: `${key} at ${ms.toFixed(0)} ms` }; last.set(key, p.clone());
        }
        if (holding(Math.floor(ms / 50) * 50).includes(b)) { const t = page.bodies['draw-' + b].hands[side], by = palm.distanceTo(new THREE.Vector3(...t)); if (by > off.by) off = { by, what: `${b}'s ${side} hand at ${ms.toFixed(0)} ms` }; }
      }
    }
  } finally { v.clear(); setHumanGround(null); }
  assert.ok(far.by < .16, `${far.what}: ${far.by.toFixed(2)} m in one picture`);
  assert.ok(off.by < .05, `${off.what}: ${off.by.toFixed(2)} m from where the world has it`);
});
