import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { CHARACTER_CLIPS, CHARACTER_WIRE } from './character-wire.ts';
import { handUnder } from './hands-under.ts';
import { HumanViews, setHumanGround, type SampledHuman } from './humans.ts';
import { templateFromGltf } from './people.ts';
import { plateAt, underOf, type Under } from '../things/plate-thing.ts';

const dir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
async function template(name: 'woman' | 'casual') {
  const loader = new GLTFLoader(), wire = CHARACTER_WIRE[name];
  const load = async (file: string, hash: string) => { const b = await readFile(`${dir}/${file}`); assert.equal(createHash('sha256').update(b).digest('hex'), hash); return loader.parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer, ''); };
  const mesh = await load(wire.mesh, wire.meshSHA256); mesh.animations = (await load(wire.clips, CHARACTER_CLIPS[wire.clips].sha256)).animations; return templateFromGltf(name, mesh);
}
const V = (x: number, y: number, z: number) => new THREE.Vector3(x, y, z), FRONT = V(1, 0, 0);
const under = (y: number, tilt = 0): Under => ({ at: [.4, y, 0], down: [Math.sin(tilt), -Math.cos(tilt), 0], k: 1 });

test('a hand lies flat under a thing by the thing and the hand together: level, and over the shoulder', () => {
  const w = (u: Under) => handUnder(u, V(0, 1.45, 0), FRONT)?.w ?? 0;
  assert.equal(w(under(2.03)), 1);
  assert.equal(w(under(1)), 0, 'at the hip it is held as it was');
  assert.equal(w(under(1.45)), 0);
  assert.equal(w(under(2.03, Math.PI / 2)), 0, 'one that stands is held as it was');
  assert.equal(w({ ...under(2.03), k: 0 }), 0);
  let last = 0, most = 0; for (let y = 1.2; y < 2.1; y += .005) { const now = w(under(y)); assert.ok(now >= last); most = Math.max(most, now - last); last = now; }
  assert.ok(most < .05, `it eases in as the thing goes up: ${most} in 5 mm`);
});

const figures = async () => { const templates = await Promise.all((['woman', 'casual'] as const).map(template)), v = new HumanViews(); v.setTemplates(templates); v.setBodyTemplates(new Map(templates.map((t) => [t.name, t]))); return v; };

test('a table, a sheet, a crate and a tray carried at the hip are held exactly as before, by their own entries', async () => {
  const v = await figures(); setHumanGround(() => 0); let flat = 0;
  try {
    for (const file of ['furniture/long_table.json', 'construction/plywood_sheet.json', 'storage/crate.json', 'marks/pigment_tray.json']) {
      const e = JSON.parse(await readFile(new URL(`../../../../content/kinds/${file}`, import.meta.url), 'utf8')) as { points: Record<string, { role?: string; at_mm: number[] }>; looks: { shape: { shapes: { at: number[]; size?: number[] }[] } } };
      for (const p of [...Object.values(e.points).filter((q) => q.role === 'grip').map((q) => q.at_mm), [0, e.looks.shape.shapes[0].at[1], 0]]) for (const model of ['woman', 'casual']) {
        // the thing's own point is .35 m before the body, .95 m up
        const plate = plateAt(e.looks.shape.shapes, p), u = plate && underOf(plate, (q) => [.35 + (q[0] - p[0]) / 1000, .95 + (q[1] - p[1]) / 1000, (q[2] - p[2]) / 1000]); if (u) flat++;
        const [without, withIt] = [undefined, { left: u, right: u }].map((under) => {
          v.setFrame([{ id: 'one', p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, activity: 'idle', bodyModel: model, hands: { left: [.35, .95, -.1], right: [.35, .95, .1] }, carryWeight: 1, ...(under ? { under } : {}) } as SampledHuman], 100); v.render(1); return v.meshPoints('one', 5);
        });
        assert.deepEqual(withIt, without, `${file} at ${p}`);
      }
    }
    assert.ok(flat > 0, 'at least the sheet is a flat piece there, so the rule was asked');
  } finally { v.clear(); setHumanGround(null); }
});

test('drawn, no part of a hand comes through a sheet held up from below, and at the hip the hands are where they were', async () => {
  const v = await figures(); setHumanGround(() => 0);
  const TOP = .0185, HALF = .00925; // a sheet of 18.5 mm, its near edge at x .3: its middle as the world gives a hand's point
  let n = 0;
  const draw = (model: string, y: number, flat: boolean) => {
    const at = (z: number): [number, number, number] => [.3, y, z], u = (z: number): Under => ({ at: [.39, y - HALF, z], down: [0, -1, 0], k: 1 }), id = `b${n++}`;
    v.setFrame([{ id, p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, activity: 'idle', bodyModel: model, hands: { left: at(-.1), right: at(.1) }, carryWeight: 1, ...(flat ? { under: { left: u(-.1), right: u(.1) } } : {}) } as SampledHuman], 100); v.render(1);
    return v.meshPoints(id, 1).filter((q) => /hand/i.test(q.part) && Math.abs(q.p[2]) < .4);
  };
  try {
    for (const model of ['woman', 'casual']) {
      const y = 1.95, over = (points: { p: number[] }[]) => Math.max(...points.filter((q) => q.p[0] > .3).map((q) => q.p[1])) - (y - HALF);
      const before = over(draw(model, y, false)), after = over(draw(model, y, true));
      assert.ok(before > TOP, `${model}: the fault is there without it (${before})`);
      assert.ok(after < TOP / 2, `${model}: ${after} m into the sheet from below`); assert.ok(after > -.03, `${model}: ${-after} m short of it`);
      const low = draw(model, 1, false).map((q) => q.p), same = draw(model, 1, true).map((q) => q.p);
      assert.deepEqual(same, low, `${model}: at the hip nothing changes`);
    }
  } finally { v.clear(); setHumanGround(null); }
});

test('the fingers open and shut with the weight of the carry: nothing springs on its first or its last picture', async () => {
  const u = (z: number): Under => ({ at: [.39, 1.94, z], down: [0, -1, 0], k: 1 }), hands = { left: [.3, 1.95, -.1], right: [.3, 1.95, .1] };
  // each picture by views of their own, the same body at the same time, so that nothing but the carry differs
  const draw = async (model: string, t: number, carry: object) => { const v = await figures(); try { v.setFrame([{ id: 'one', p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, activity: 'idle', bodyModel: model, ...carry } as SampledHuman], t); v.render(1); return v.meshPoints('one', 1).filter((q) => /hand/i.test(q.part)).map((q) => q.p); } finally { v.clear(); } };
  const apart = (a: number[][], b: number[][]) => Math.max(...a.map((p, i) => Math.hypot(...p.map((x, k) => x - b[i][k]))));
  setHumanGround(() => 0);
  try {
    for (const model of ['woman', 'casual']) for (const t of [0, 4.6, 6.9, 9.2]) { // among them pictures with curled resting fingers
      const rest = await draw(model, t, {}), first = await draw(model, t, { hands, carryWeight: .009, under: { left: u(-.1), right: u(.1) } });
      const held = await draw(model, t, { hands, carryWeight: 1, under: { left: u(-.1), right: u(.1) } });
      assert.ok(apart(rest, first) < .06, `${model} at ${t}: ${apart(rest, first)} m in the first picture`); assert.ok(apart(rest, held) > .3, 'the hands do go up there');
    }
  } finally { setHumanGround(null); }
});

test('a hand never turns over to the other side in one picture, through a lift of 0.6 s and down again', async () => {
  const v = await figures(); setHumanGround(() => 0); const N = 72;
  // how much further the hand as drawn turns in one picture than in both pictures beside it, m at its farthest point (its way through the air left out)
  const jump = (model: string, start: number, Y: number, steps: (i: number) => { carryWeight: number; k: number }) => {
    let last: number[][][] | null = null; const turns: number[] = [], id = 'one';
    for (let i = 0; i <= N; i++) {
      const { carryWeight, k } = steps(i), u = (z: number): Under => ({ at: [.39, Y - .00925, z], down: [0, -1, 0], k });
      v.setFrame([{ id, p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, activity: 'idle', bodyModel: model, hands: { left: [.3, Y, -.1], right: [.3, Y, .1] }, carryWeight, under: { left: u(-.1), right: u(.1) } } as SampledHuman], start + i / 60); v.render(1);
      const by = new Map<string, number[][]>(); for (const q of v.meshPoints(id, 1)) if (/hand/i.test(q.part)) by.set(q.part, [...by.get(q.part) ?? [], q.p]);
      const now = [...by.values()].map((ps) => { const c = [0, 1, 2].map((x) => ps.reduce((n, p) => n + p[x], 0) / ps.length); return ps.map((p) => p.map((x, y) => x - c[y])); });
      if (last) turns.push(Math.max(...now.flatMap((ps, h) => ps.map((p, m) => Math.hypot(...p.map((x, y) => x - last![h][m][y])))))); last = now;
    }
    return Math.max(...turns.slice(1, -1).map((t, i) => t - Math.max(turns[i], turns[i + 2])));
  };
  const STARTS = [['woman', 101.3, 1.75], ['woman', 107.8, 1.75], ['woman', 111.7, 1.75], ['woman', 111.7, 1.85], ['casual', 104, 1.8]] as const; // the first three turned over by 16 cm
  const lift = (i: number) => ({ carryWeight: Math.sin(i / N * Math.PI) ** 2, k: 1 });
  try {
    for (const [model, start, Y] of STARTS) { const j = jump(model, start, Y, lift); assert.ok(j < .03, `${model} from ${start} at ${Y}: ${j} m in one picture`); }
    // half held, as the load begins to count for the hand: that beginning is no step either
    const begins = jump('woman', 111.7, 1.8, (i) => ({ carryWeight: .5, k: i < 5 ? 0 : (i - 5) / N * .05 })); assert.ok(begins < .02, `${begins} m in one picture as it begins`);
  } finally { v.clear(); setHumanGround(null); }
});
