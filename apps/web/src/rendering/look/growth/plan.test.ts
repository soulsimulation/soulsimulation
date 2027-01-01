import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { SEATS, seat } from '../worker-seats.ts';
import { GrowAway } from './away.ts';
import { grow, packed, measure, plan, ruleFor, whole, type GrownKind, type Packed, type Shape } from './plan.ts';
import { Curve } from './curve.ts';
import { dice, painted, partOf, shapesOf, unitOf, unpacked } from './shapes.ts';

/** A made-up kind: a flower of two rings and a heart, a stem with a bud, a cap on a trunk, and a glass ball. */
const args = { v: 2, shapes: [
  { kind: 'sphere', at: [0, 0.14, 0], r: 0.4, scale: [0.4, 0.2, 1], color: '#9b4f4a', material: 'ceramic', radial: { n: 9, r: 0.26 } },
  { kind: 'sphere', at: [0, 0.25, 0], r: 0.27, scale: [0.4, 0.2, 1], color: '#b9725f', material: 'ceramic', radial: { n: 7, r: 0.13 } },
  { kind: 'sphere', at: [0, 0.31, 0], r: 0.12, color: '#c98a6e', material: 'ceramic' },
  { kind: 'sweep', path: [[1, 0, 0], [1.1, 0.6, 0.1], [1, 1.2, 0]], r: 0.04, color: '#a8b994', material: 'ceramic' },
  { kind: 'capsule', at: [1, 1.3, 0], r: 0.06, h: 0.12, color: '#a8636e', material: 'ceramic' },
  { kind: 'cyl', at: [-2, 0.9, 0], r: 0.4, r2: 0.3, h: 1.8, color: '#5a4731', material: 'ceramic' },
  { kind: 'sphere', at: [-2, 2, 0], r: 1.2, scale: [1, 0.3, 1], color: '#86a271', material: 'ceramic' },
  { kind: 'sphere', at: [-2, 3, 0], r: 0.4, color: '#9fe6dc', material: 'glass', glow: 0.35 },
] };
const kind: GrownKind = { of: 'made-up', part: 'kit:ceramic:0*', variants: 3, lean: 2, stray: 0.05, size: 0.1, rules: [
  { from: { kind: 'sphere', radial: true }, as: 'rosette' }, { from: { kind: 'sphere', r: [1, 9] }, as: 'crown' }, { from: { kind: 'sweep' }, as: 'stem' },
  { from: { kind: 'capsule' }, as: 'bud' }, { from: { kind: 'cyl' }, as: 'trunk' }, { from: { kind: 'sphere' }, as: 'none' } ] };
const UNIT = unitOf(shapesOf(args)!);
/** The places, kept as fractions of the unit, as metres. */
const metres = (g: THREE.BufferGeometry) => { const p = g.attributes.position, a = new Float32Array(p.count * 3); for (let i = 0; i < p.count; i++) for (let k = 0; k < 3; k++) a[i * 3 + k] = p.getComponent(i, k) * UNIT; g.setAttribute('position', new THREE.BufferAttribute(a, 3)); g.boundingBox = g.boundingSphere = null; };
const made = (variant: number, fine: number) => plan(shapesOf(args)!, kind, variant).map((g): [string, THREE.BufferGeometry] => { const made = unpacked(whole(grow(g, fine, UNIT))); assert.ok(made.index!.count <= whole(measure(g, fine)).corners); metres(made); return [g.name, made]; });
const numbers = (g: THREE.BufferGeometry, name: string) => [...(g.attributes[name] as THREE.BufferAttribute).array];

void test('a shape goes to the first rule that fits it, and its part has the name the page gives it', () => {
  const [ring, , heart, , , , cap, ball] = shapesOf(args)!;
  assert.deepEqual([ring, heart, cap].map((s) => ruleFor(s, kind.rules)?.as), ['rosette', 'none', 'crown']);
  assert.equal(partOf(ring), 'kit:ceramic:0'); assert.equal(partOf(ball), 'kit:glass:2');
  assert.equal(ruleFor({ kind: 'torus', at: [0, 0, 0] } as Shape, kind.rules), null);
});
void test('a kind whose shapes are worked out from a thing\'s own values is left as published', () => {
  assert.equal(shapesOf({ shapes: [{ kind: 'sphere', at: [0, 0, 0], r: '$size' }] }), null);
  assert.equal(shapesOf({ shapes: [{ kind: 'sphere', at: [0, 0, 0], r: 1, when: '@open' }] }), null); assert.equal(shapesOf(null), null);
});
void test('the same plant every time, another one for another variant', () => {
  const a = made(1, 0.5), b = made(1, 0.5), c = made(2, 0.5);
  assert.deepEqual(a.map(([n]) => n), ['crown', 'stems']);
  a.forEach(([, g], i) => { assert.deepEqual(numbers(g, 'position'), numbers(b[i][1], 'position')); assert.notDeepEqual(numbers(g, 'position').slice(0, 300), numbers(c[i][1], 'position').slice(0, 300)); });
});
void test('finite numbers, normals that point out, coarser levels with fewer triangles in the same bounds', () => {
  const levels = [1, 0.5, 0.25].map((f) => made(0, f));
  for (let k = 0; k < 2; k++) {
    const [fine, half, far] = levels.map((l) => l[k][1]);
    assert.ok(half.index!.count < fine.index!.count * 0.4 && far.index!.count < half.index!.count * 0.7, `${fine.index!.count} ${half.index!.count} ${far.index!.count}`);
    for (const g of [fine, half, far]) {
      for (const name of ['position', 'normal', 'color', 'grain', 'leaf']) assert.ok(numbers(g, name).every(Number.isFinite), name);
      g.computeBoundingBox(); fine.computeBoundingBox();
      for (const at of ['x', 'y', 'z'] as const) assert.ok(Math.abs(g.boundingBox!.min[at] - fine.boundingBox!.min[at]) < 0.2 && Math.abs(g.boundingBox!.max[at] - fine.boundingBox!.max[at]) < 0.2, `${at} ${g.boundingBox!.max.toArray()} ${fine.boundingBox!.max.toArray()}`);
      // enclosed volume by the divergence theorem: positive only when the faces look outward
      const p = g.attributes.position, i = g.index!; let volume = 0;
      for (let t = 0; t < i.count; t += 3) { const [a, b, c] = [i.getX(t), i.getX(t + 1), i.getX(t + 2)]; volume += (p.getX(a) * (p.getY(b) * p.getZ(c) - p.getZ(b) * p.getY(c)) + p.getY(a) * (p.getZ(b) * p.getX(c) - p.getX(b) * p.getZ(c)) + p.getZ(a) * (p.getX(b) * p.getY(c) - p.getY(b) * p.getX(c))) / 6; }
      assert.ok(volume > 0, `volume ${volume}`);
    }
  }
});
void test('what grows stays near what is published', () => {
  for (let v = 0; v < 3; v++) for (const [, g] of made(v, 0.5)) { g.computeBoundingBox(); const { min, max } = g.boundingBox!; assert.ok(min.x > -3.6 && max.x < 1.4 && max.y < 2.36 + 1.2 / 4 /* the cap's top, and a quarter of its radius for its youngest leaves */ && min.y > -0.8 && max.z < 1.6, `${min.toArray()} ${max.toArray()}`); }
});
void test('a stem that ends close under a crown goes on into it; a root that runs along the ground below one does not', () => {
  const pad = { kind: 'sphere', at: [0, 5, 0], r: 1.2, scale: [1, 0.3, 1], material: 'ceramic' }, sweep = (path: number[][]) => ({ kind: 'sweep', path, r: 0.1, material: 'ceramic' });
  const top = (path: number[][]) => { const [stems] = plan(shapesOf({ shapes: [pad, sweep(path)] })!, { ...kind, rules: [{ from: { kind: 'sweep' }, as: 'stem' }, { from: { kind: 'sphere' }, as: 'crown', extra: 0 }] }, 0).filter((g) => g.name === 'stems'); const unit = unitOf([pad as unknown as Shape]), made = unpacked(whole(grow(stems, 1, unit))); return made.boundingBox!.max.y * unit; };
  assert.ok(top([[0.5, 0, 0], [0.6, 2, 0], [0.7, 4, 0], [0.8, 4.5, 0]]) > 4.7);
  assert.ok(top([[0.1, 0.6, 0], [0.4, 0.3, 0], [0.7, 0.1, 0], [1, 0.05, 0]]) < 1);
});
void test('a stem with roots is closed: no gap where its last column meets its first', () => {
  const only: GrownKind = { ...kind, rules: [{ from: { kind: 'sweep' }, as: 'stem' }] }, sweep = shapesOf(args)!.filter((s) => s.kind === 'sweep');
  for (let v = 0; v < 3; v++) for (const fine of [0.8, 0.34, 0.13]) {
    const [group] = plan(sweep, only, v), g = unpacked(whole(grow(group, fine, UNIT))), p = g.attributes.position, i = g.index!, open = new Map<string, number>(), key = (n: number) => [p.getX(n), p.getY(n), p.getZ(n)].map((x) => Math.round(x * 32767)).join();
    for (let t = 0; t < i.count; t += 3) for (const [a, b] of [[0, 1], [1, 2], [2, 0]]) { const [x, y] = [key(i.getX(t + a)), key(i.getX(t + b))]; if (x === y) continue; open.set(`${x}|${y}`, (open.get(`${x}|${y}`) ?? 0) + 1); open.set(`${y}|${x}`, (open.get(`${y}|${x}`) ?? 0) - 1); }
    // its lower end lies open under the ground
    const above = [...open].filter(([k, n]) => n !== 0 && Number(k.split('|')[0].split(',')[1]) > 0); assert.deepEqual(above, [], `variant ${v}, fineness ${fine}`);
  }
});
void test('a bud that is far away, its body alone, faces outward', () => {
  const [group] = plan(shapesOf(args)!.filter((s) => s.kind === 'capsule'), { ...kind, rules: [{ from: { kind: 'capsule' }, as: 'bud' }] }, 0), g = unpacked(whole(grow(group, 0.13, UNIT))), p = g.attributes.position, n = g.attributes.normal;
  g.computeBoundingBox(); const c = g.boundingBox!.getCenter(new THREE.Vector3()), at = new THREE.Vector3(), way = new THREE.Vector3(); let out = 0;
  for (let i = 0; i < p.count; i++) if (way.fromBufferAttribute(n, i).dot(at.fromBufferAttribute(p, i).sub(c)) > 0) out++;
  assert.ok(out > p.count * 0.95, `${out} of ${p.count}`);
});

void test('what a worker hands over is the plant the page would have grown', () => {
  const levels = [0.8, 0.2], all = structuredClone(packed(args, kind, levels)!); assert.equal(all.length, kind.variants);
  all.forEach((groups, v) => plan(shapesOf(args)!, kind, v).forEach((group, k) => { assert.equal(groups[k].error, group.error); assert.equal(groups[k].sooner, group.sooner); levels.forEach((fine, n) => {
    const here = unpacked(whole(grow(group, fine, UNIT))), there = unpacked(groups[k].levels[n]); assert.deepEqual(Object.keys(there.attributes), Object.keys(here.attributes));
    for (const name of Object.keys(here.attributes)) { assert.deepEqual(numbers(there, name), numbers(here, name)); assert.equal(there.attributes[name].normalized, here.attributes[name].normalized); }
    assert.deepEqual([...there.index!.array], [...here.index!.array]); assert.ok(there.boundingSphere!.equals(here.boundingSphere!));
  }); }));
  assert.equal(packed({ shapes: [{ kind: 'sphere', at: ['x'] }] }, kind, levels), null);
});
void test('each kind has a worker for as long as it needs one; a failure gives the kind back', async () => {
  const made: { onmessage?: (e: unknown) => void; onerror?: () => void; ended: boolean; asked: unknown }[] = [], away = new GrowAway(() => { const w = { ended: false, asked: null as unknown, terminate() { w.ended = true; }, postMessage(m: unknown) { w.asked = m; } }; made.push(w); return w as unknown as Worker; });
  const plants: Packed[][] = [], jobs = Array.from({ length: 9 }, () => away.grow(args, kind, [1])); const at = made.length; assert.ok(at >= 1 && at <= SEATS);
  made[0].onmessage!({ data: { plants } }); assert.equal(await jobs[0], plants); assert.ok(made[0].ended); assert.equal(made.length, at + 1);
  made.at(-1)!.onerror!(); assert.equal(await jobs[at], null); assert.equal(made.length, at + 2);
  // whoever else of the look wants a worker waits for the same seats
  let sat = 0; const free: (() => void)[] = []; seat((leave) => { sat++; free.push(leave); }); assert.equal(sat, 0);
  away.dispose(); assert.ok(made.every((w) => w.ended)); assert.equal(sat, 1); assert.equal(made.length, at + 2, 'what nobody waits for is not begun'); free[0](); free[0]();
  const taken: (() => void)[] = []; for (let i = 0; i < 9; i++) seat((leave) => taken.push(leave)); assert.equal(taken.length, at); for (const leave of taken) leave(); for (const leave of taken) leave();
  assert.equal(await new GrowAway(() => { throw Error('none'); }).grow(args, kind, [1]), null);
});
void test('what was begun early is handed over once, to who asks for the same', async () => {
  const made: { onmessage?: (e: unknown) => void; terminate(): void; postMessage(): void }[] = [], away = new GrowAway(() => { const w = { terminate() {}, postMessage() {} }; made.push(w); return w as unknown as Worker; }), plants: Packed[][] = [];
  away.begin(args, kind, [1]); away.begin(structuredClone(args), kind, [1]); assert.equal(made.length, 1); made[0].onmessage!({ data: { plants } });
  assert.equal(await away.grow(structuredClone(args), kind, [1]), plants); assert.equal(made.length, 1);
  void away.grow(args, kind, [1]); assert.equal(made.length, 2); made[1].onmessage!({ data: { plants } });
  away.begin(args, kind, [2]); void away.grow(args, kind, [1]); assert.equal(made.length, 4); away.forget(); made[2].onmessage!({ data: { plants } }); void away.grow(args, kind, [2]); assert.equal(made.length, 5); away.dispose();
});

void test("a stem's curve is three's own to the last bit: places, ways and lengths, with points that lie on one another, too", () => {
  const d = dice('curve');
  for (let k = 0; k < 40; k++) {
    const points = Array.from({ length: 2 + (k % 6) }, () => new THREE.Vector3(d.between(-3, 3), d.between(0, 9), d.between(-3, 3))); if (k % 5 === 4) points.splice(1, 0, points[0].clone()); if (k % 7 === 6) points.push(points.at(-1)!.clone());
    const ours = new Curve(points), its = new THREE.CatmullRomCurve3(points); assert.equal(ours.getLength(), its.getLength());
    for (let n = 0; n <= 50; n++) { const t = n === 50 ? 1 : n / 50 + 0.003; assert.deepEqual(ours.getPoint(t).toArray(), its.getPoint(t).toArray()); assert.deepEqual(ours.getPointAt(t).toArray(), its.getPointAt(t).toArray()); assert.deepEqual(ours.getTangentAt(t).toArray(), its.getTangentAt(t).toArray()); }
  }
});

void test('balls grow as one crown of small leaves: fewer from level to level, the room of the balls kept; a turned cylinder is its branch', () => {
  const tree = { shapes: [
    { kind: 'cyl', at: [0, 1, 0], r: 0.2, r2: 0.12, h: 2, tint: 'bark' }, { kind: 'cyl', at: [0.4, 2, 0], r: 0.08, h: 1.2, tint: 'bark', pitch: 0.6, yaw: 1.4 },
    { kind: 'sphere', at: [0, 3, 0], r: 1.4, tint: 'leaf' }, { kind: 'sphere', at: [0.9, 2.7, 0.2], r: 0.9, tint: 'leaf' } ] };
  assert.equal(painted(tree, {}), tree); const shapes = shapesOf(painted(tree, { bark: '#503010', leaf: '#4f8a3e' }))!; assert.equal(shapes[2].color, '#4f8a3e');
  const rule: GrownKind = { of: 'tree', part: 'kit:paint:0*', variants: 1, lean: 0, stray: 0.05, size: 0.1, rules: [{ from: { kind: 'sphere' }, as: 'foliage' }, { from: { kind: 'cyl' }, as: 'stem' }] };
  // a part a ball, each with its own distance for its finer levels, about the same one in the middle: no crown gets all its leaves in one picture
  const groups = plan(shapes, rule, 0), balls = groups.filter((g) => g.name === 'crown'), unit = unitOf(shapes); assert.deepEqual(groups.map((g) => g.name), ['crown', 'crown', 'stems']);
  const sooner = balls.map((g) => g.sooner).sort((x, y) => x - y); assert.ok(sooner[1] / sooner[0] > 1.8 && Math.abs(sooner[0] * sooner[1] - 1) < 1e-9, `${sooner}`); assert.equal(balls[0].error, balls[1].error); assert.equal(groups[2].sooner, 1);
  let before = Infinity; for (const fine of [0.8, 0.52, 0.34, 0.22, 0.13]) {
    const grown = balls.map((g) => whole(grow(g, fine, unit))), n = grown.reduce((sum, g) => sum + g.index.length / 3, 0); assert.ok(n < before * 0.8, `${fine}: ${n} after ${before}`); before = n;
    const high = [0, 1].map((k) => Math.max(...grown.map((g) => g.high[k])) * unit), low = Math.min(...grown.map((g) => g.low[1])) * unit; assert.ok(high[1] < 5 && high[1] > 4 && low > 1.2 && high[0] < 2.3, `${fine}: ${low} ${high}`);
  }
  assert.ok(before < 400, `${before}`);
});

void test('a crown with gaps has fewer tufts close by, and keeps its outline; tall tufts stay within the balls, and leaves can stand up', () => {
  const shapes = shapesOf({ shapes: [{ kind: 'sphere', at: [0, 3, 0], r: 0.8, scale: [1, 1.8, 1], color: '#5d8f3c' }] })!, unit = unitOf(shapes), of = (look: object) => plan(shapes, { of: 'tree', part: '*', variants: 1, lean: 0, stray: 0, size: 0, rules: [{ from: { kind: 'sphere' }, as: 'foliage', ...look }] }, 0)[0];
  const grown = (look: object, fine: number) => whole(grow(of(look), fine, unit)), leaves = (g: ReturnType<typeof grown>) => g.index.length / 3;
  assert.deepEqual([...grown({}, 0.34).index], [...grown({ gaps: 0, tall: 1, hang: 0.35 }, 0.34).index], 'what a crown was before these values');
  for (const fine of [0.8, 0.52]) assert.ok(leaves(grown({ gaps: 0.4 }, fine)) < leaves(grown({}, fine)) * 0.9, `${fine}`);   // they close with the distance
  assert.equal(leaves(grown({ gaps: 0.4 }, 0.13)), leaves(grown({}, 0.13)));
  const trunk = (girth: object) => { const g = whole(grow(plan(shapesOf({ shapes: [{ kind: 'cyl', at: [0, 2, 0], r: 0.2, h: 4, color: '#ffffff' }] })!, { of: 'tree', part: '*', variants: 1, lean: 0, stray: 0, size: 0, rules: [{ from: { kind: 'cyl' }, as: 'trunk', rib: 0, knots: 0, uneven: 0, ...girth }] }, 0)[0], 0.8, 4)); return g.high[0]; };
  assert.ok(Math.abs(trunk({ girth: 1.5 }) / trunk({}) - 1.5) < 0.05, `${trunk({ girth: 1.5 })} ${trunk({})}`);
  for (const look of [{}, { gaps: 0.4 }, { tall: 1.9, hang: -1.3 }]) for (const fine of [0.8, 0.34, 0.13]) { const g = grown(look, fine); assert.ok(g.high[1] * unit > 4 && g.high[1] * unit < 5.2 && g.low[1] * unit > 0.8 && g.low[1] * unit < 2.2 && g.high[0] * unit < 1.35, `${JSON.stringify(look)} ${fine}: ${g.low.map((x) => x * unit)} ${g.high.map((x) => x * unit)}`); }
});
