// L3 mesh halves build without a browser for a small world (node --test): every terrain-kit def
// draws something (or deliberately nothing), within triangle budgets, and the picture follows the
// ground (road setts sit on the graded terrain; river water at its frozen levels).
//   node --test apps/web/src/gen-mesh/l3-meshes.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import * as THREE from 'three';
import { centreLine, prepareFor, queryOf, railLine } from '@souls/generators';
import { CORE_KIT, WorldModel, applyBatch, type DefInput } from '@souls/world-compiler';
import terrainKit from '../../../../packages/world-compiler/src/core-kit/terrain.json' with { type: 'json' };
import { meshFor, type MeshCtx } from './registry.ts';
import { MaterialLib } from './materials.ts';
import { Soup, drapeAreaSteps } from './soup.ts';
import './roads.mesh.ts';
import './water.mesh.ts';
import './areas.mesh.ts';
import './ecology.mesh.ts';
import './boundaries.mesh.ts';

function world() {
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'mesh' });
  const have = new Set(CORE_KIT.map((d) => d.name));
  for (const d of [...CORE_KIT, ...(terrainKit as unknown as DefInput[]).filter((d) => !have.has(d.name))]) w.defineDef(d, 'core', 0);
  return w;
}
const lib = new MaterialLib();
function draw(w: WorldModel, name: string): THREE.Object3D | null {
  const e = w.get(name)!; const def = w.resolvedDef(e.def)!; const b = meshFor(def);
  assert.ok(b, `mesh half for ${def.ref}`);
  const params = Object.fromEntries(Object.entries(def.params).filter(([, f]) => (f as { default?: unknown }).default !== undefined).map(([k, f]) => [k, (f as { default: unknown }).default]));
  const ctx: MeshCtx = { def, entity: e, params: { ...params, ...(e.params ?? {}) } as never, args: {}, baked: w.bake(def, e.params ?? {}, e.seed ?? 0, e.shape), model: w, materials: lib, tint: (_k, f) => f };
  return b!.build(ctx);
}
function tris(o: THREE.Object3D | null): number {
  let n = 0; o?.traverse((c) => { const m = c as THREE.Mesh; if (!m.isMesh) return; const g = m.geometry; const k = g.index ? g.index.count / 3 : g.attributes.position.count / 3; n += (m as unknown as THREE.InstancedMesh).isInstancedMesh ? k * (m as unknown as THREE.InstancedMesh).count : k; }); return n;
}
const placeP = (w: WorldModel, def: string, name: string, shape: { path?: [number, number][]; area?: [number, number][] }, params: Record<string, unknown> = {}) => {
  const d = w.resolvedDef(def)!; const gen = d.make.kind === 'gen' ? d.make.gen : '';
  const p = prepareFor(gen, queryOf(w), shape, params as never);
  const r = applyBatch(w, { ops: [{ op: 'place', def, name, shape: p?.path ? { ...shape, path: p.path } : shape, params: { ...params, ...(p?.params ?? {}) } as never }] }, 'god', 1);
  assert.equal(r.result.accepted, true, JSON.stringify(r.result));
};

test('every L3 def draws within budget on a small world', () => {
  const w = world();
  applyBatch(w, { ops: [
    { op: 'place', def: 'core/hill@1', name: 'hill', p: [0, -40], params: { height: 10, radius: 40 } },
    { op: 'place', def: 'core/lake@1', name: 'lake', shape: { area: [[-80, -20], [-50, -20], [-50, 10], [-80, 10]] }, params: { level: -0.3 } },
  ] }, 'god', 0);
  placeP(w, 'core/road@1', 'road', { path: [[-10, -90], [0, -40], [5, 30]] });
  placeP(w, 'core/street@1', 'street', { path: [[0, 0], [60, 4]] });
  placeP(w, 'core/footpath@1', 'path', { path: [[20, 10], [30, 30]] });
  placeP(w, 'core/railway@1', 'railway', { path: [[0, 60], [60, 60], [100, 80]] });
  placeP(w, 'core/river@1', 'river', { path: [[-55, -5], [-20, 10], [40, 20]] }, { width: 5 });
  placeP(w, 'core/shore@1', 'shore', { area: [[-80, -20], [-50, -20], [-50, 10], [-80, 10]] });
  placeP(w, 'core/bridge@1', 'bridge', { path: [[60, 30], [70, 30]] });
  placeP(w, 'core/pier@1', 'pier', { path: [[-65, 14], [-65, -6]] });
  placeP(w, 'core/deck@1', 'deck', { area: [[80, 0], [88, 0], [88, 6], [80, 6]] });
  placeP(w, 'core/garden-wall@1', 'wall', { path: [[30, -20], [50, -20]] }, { gates: [{ at: 10, width: 2 }] });
  placeP(w, 'core/fence@1', 'fence', { path: [[30, -30], [50, -30]] });
  placeP(w, 'core/hedge@1', 'hedge', { path: [[30, -35], [50, -35]] }, { flowers: true });
  placeP(w, 'core/power-line@1', 'power', { path: [[30, -60], [120, -60]] });
  placeP(w, 'core/plaza@1', 'plaza', { area: [[100, -20], [120, -20], [120, 0], [100, 0]] }, { pattern: 'herringbone' });
  placeP(w, 'core/lawn@1', 'lawn', { area: [[100, 10], [120, 10], [120, 30], [100, 30]] }, { stripes: true });
  placeP(w, 'core/football-pitch@1', 'pitch', { area: [[130, -40], [230, -40], [230, 24], [130, 24]] });
  for (const [i, sport] of ['tennis', 'basketball', 'petanque', 'volleyball'].entries()) placeP(w, 'core/pitch@1', `court-${sport}`, { area: [[130 + i * 40, 40], [166 + i * 40, 40], [166 + i * 40, 58], [130 + i * 40, 58]] }, { sport });
  placeP(w, 'core/parking@1', 'parking', { area: [[240, 0], [260, 0], [260, 14], [240, 14]] });
  placeP(w, 'core/garden-bed@1', 'bed', { area: [[240, 20], [246, 20], [246, 23], [240, 23]] });
  placeP(w, 'core/orchard@1', 'orchard', { area: [[250, 30], [270, 30], [270, 50], [250, 50]] });
  placeP(w, 'core/woodland@1', 'wood', { area: [[-100, -100], [-40, -100], [-40, -30], [-100, -30]] });
  placeP(w, 'core/reedbed@1', 'reeds', { area: [[-86, -26], [-44, -26], [-44, 16], [-86, 16]] });
  const budget: Record<string, number> = { road: 40000, street: 12000, path: 4000, railway: 6000, river: 20000, shore: 12000, bridge: 8000, pier: 8000, deck: 6000, wall: 6000, fence: 6000, hedge: 8000, power: 6000, plaza: 14000, lawn: 1500, pitch: 12000, parking: 2000, bed: 4000, orchard: 20000, wood: 120000, reeds: 60000 };
  const counts: Record<string, number> = {};
  for (const name of Object.keys(budget)) { const o = draw(w, name); assert.ok(o, `${name} draws`); counts[name] = tris(o); assert.ok(counts[name] > 0 && counts[name] <= budget[name], `${name}: ${counts[name]} tris (budget ${budget[name]})`); }
  for (const sport of ['tennis', 'basketball', 'petanque', 'volleyball']) assert.ok(tris(draw(w, `court-${sport}`)) > 50, sport);
  console.log(JSON.stringify(counts));
});

test('#11141: a gap a creator opened in a wall is drawn with its pillars and nothing hung in it', () => {
  const w = world(), wall = (id: string, z: number, gates: object[]) => { placeP(w, 'core/garden-wall@1', id, { path: [[0, z], [20, z]] }, { gates }); return tris(draw(w, id)); };
  const gate = wall('gate', 0, [{ at: 10, width: 2 }]), gap = wall('gap', 10, [{ at: 10, width: 2, leaf: false }]), whole = wall('whole', 20, []);
  assert.ok(gap < gate, `${gap} against ${gate}: no leaf`); assert.notEqual(gap, whole);
});

test('#11141: a hedge, a wall and a fence are drawn where the world has their boxes: along the line as laid, with the whole gap free', () => {
  const ring: [number, number][] = [[0, 0], [20, 0], [20, 20], [0, 20], [0, 0]], v = new THREE.Vector3();
  for (const [def, thick, free] of [['core/hedge@1', .5, 1.6], ['core/garden-wall@1', .32, 1.85], ['core/fence@1', .12, 1.8]] as const) for (const [at, width] of [[50, 2], [50.4, 2], [51, 2]]) {
    const w = world(); placeP(w, def, 'x', { path: ring }, { gates: [{ at, width, leaf: false }] });
    const o = draw(w, 'x')!, mid = 20 - (at - 40); let near = Infinity; o.updateMatrixWorld(true); // the third side runs from x 20 to 0 at z 20
    o.traverse((c) => { const m = c as THREE.Mesh; if (!m.isMesh) return; const p = m.geometry.attributes.position; for (let i = 0; i < p.count; i++) { v.fromBufferAttribute(p, i).applyMatrix4(m.matrixWorld);
      assert.ok(Math.max(-v.x, v.x - 20, -v.z, v.z - 20) <= thick, `${def}: ${v.x.toFixed(2)}, ${v.z.toFixed(2)} lies off its line`); if (v.z > 19) near = Math.min(near, Math.abs(v.x - mid)); } });
    assert.ok(2 * near >= free, `${def}, a gap of ${width} m at ${at}: ${(2 * near).toFixed(2)} m free`); assert.ok(2 * near <= width + .7, `${def}: it ends ${near.toFixed(2)} m from the middle of its gap`);
  }
});

test('#10101: a football goal is drawn at its solid posts, on a long pitch, a short one and a turned one', () => {
  const w = world(), post = new THREE.Color('#f4f4f0');
  const areas: [number, number][][] = [[[-50, -32], [50, -32], [50, 32], [-50, 32]], [[100, 0], [150, 0], [150, 30], [100, 30]], [[-60, 60], [-20, 90], [-38, 114], [-78, 84]]];
  for (const [i, area] of areas.entries()) {
    placeP(w, 'core/football-pitch@1', `goal-${i}`, { area });
    const e = w.get(`goal-${i}`)!, solid = w.bake(w.resolvedDef(e.def)!, e.params ?? {}, e.seed ?? 0, e.shape).colliders.filter((c) => c.tag === 'goal-post');
    assert.equal(solid.length, 4);
    // the post-coloured corners near the ground belong to a post; the crossbar is up at the top
    const feet = new Set<number>(); let top = 0;
    draw(w, `goal-${i}`)!.traverse((o) => {
      const g = (o as THREE.Mesh).geometry; if (!g) return; const p = g.attributes.position, c = g.attributes.color;
      for (let v = 0; v < p.count; v++) {
        if (Math.abs(c.getX(v) - post.r) + Math.abs(c.getY(v) - post.g) + Math.abs(c.getZ(v) - post.b) > 0.01) continue;
        const near = solid.findIndex((q) => Math.hypot(p.getX(v) - q.c[0], p.getZ(v) - q.c[1]) < q.half[0] * 1.5);
        if (p.getY(v) < 0.5) { assert.ok(near >= 0, `a post is drawn at ${p.getX(v).toFixed(2)}, ${p.getZ(v).toFixed(2)}, where none is solid`); feet.add(near); }
        top = Math.max(top, p.getY(v));
      }
    });
    assert.equal(feet.size, 4, 'each solid post is drawn');
    assert.ok(Math.abs(top - solid[0].y1) < 0.1, `drawn ${top.toFixed(2)} m high, solid ${solid[0].y1}`);
  }
});

test('#10182: a railway keeps its gauge and its height over the graded ground, through a bend and over a hill', () => {
  const w = world(), steel = new THREE.Color('#6e6a66');
  applyBatch(w, { ops: [{ op: 'place', def: 'core/hill@1', name: 'hill', p: [0, 0], params: { height: 5, radius: 60 } }] }, 'god', 0);
  const path: [number, number][] = [[-80, 0], [70, 0], [70, 90]];
  placeP(w, 'core/railway@1', 'railway', { path });
  const c = railLine(path), g = (draw(w, 'railway') as THREE.Mesh).geometry, p = g.attributes.position, col = g.attributes.color;
  const off = (x: number, z: number) => Math.min(...c.slice(1).map((b, i) => { const a = c[i], vx = b[0] - a[0], vz = b[1] - a[1], k = Math.max(0, Math.min(1, ((x - a[0]) * vx + (z - a[1]) * vz) / (vx * vx + vz * vz))); return Math.hypot(x - a[0] - vx * k, z - a[1] - vz * k); }));
  // As near the corner as a train goes by it that turns on a circle of 24 m (`sim/src/courses/lines/tests.rs`, `one_that_hauls_keeps_to_the_middle_of_its_way`).
  assert.ok(Math.abs(Math.min(...c.map(([x, z]) => Math.hypot(x - 70, z))) - 9.941) < 0.08); // its points are 2 m apart
  const high = Math.max(...Array.from({ length: p.count }, (_, v) => p.getY(v)));
  assert.ok(high > 1, 'it climbs the hill');
  let rails = 0;
  for (let v = 0; v < p.count; v++) {
    const tone = col.getX(v) / steel.r; // its sides are a shade darker
    if (tone < 0.8 || tone > 1.05 || Math.abs(col.getZ(v) / steel.b - tone) > 0.01) continue;
    const x = p.getX(v), z = p.getZ(v), over = p.getY(v) - w.terrain.sample(x, z);
    assert.ok(Math.abs(off(x, z) - 0.72) < 0.06, `a rail ${off(x, z).toFixed(2)} m from the middle at ${x.toFixed(2)}, ${z.toFixed(2)}`);
    assert.ok(over > -0.02 && over < 0.2, `a rail ${over.toFixed(2)} m over the ground at ${x.toFixed(1)}, ${z.toFixed(1)}`);
    rails++;
  }
  assert.ok(rails > 1000, `${rails} corners of rail`);
});

test('the road picture sits on the graded ground; river water at its frozen levels', () => {
  const w = world();
  applyBatch(w, { ops: [{ op: 'place', def: 'core/hill@1', name: 'hill', p: [0, 0], params: { height: 14, radius: 45 } }] }, 'god', 0);
  placeP(w, 'core/road@1', 'road', { path: [[-70, 0], [70, 0]] });
  const o = draw(w, 'road')!; const pos = (o as THREE.Mesh).geometry.attributes.position as THREE.BufferAttribute;
  let worst = 0; for (let i = 0; i < pos.count; i += 7) { const d = pos.getY(i) - w.terrain.sample(pos.getX(i), pos.getZ(i)); if (Math.abs(d) > 0.6) worst++; }
  assert.ok(worst / (pos.count / 7) < 0.02, `vertices off the ground: ${worst}`);
  placeP(w, 'core/river@1', 'river', { path: [[-60, 30], [60, 30]] });
  const r = draw(w, 'river')!; const water = r.getObjectByName('river-water') as THREE.Mesh;
  const flow = w.get('river')!.params!.flow as { levels: number[] };
  assert.ok(water && Math.abs((water.geometry.attributes.position as THREE.BufferAttribute).getY(0) - flow.levels[0]) < 1e-6);
});

/** Square metres in `box` that lie under a path of `whole` and that none of `names` draws (`bare`), and that one draws beside all of `whole` (`loose`). */
function paving(w: WorldModel, names: string[], box: [number, number, number, number], whole = names): { bare: number; loose: number } {
  const step = 0.1, tri: [number, number][][] = [];
  const roads = whole.map((n) => { const e = w.get(n)!; return { c: centreLine(e.shape!), half: Number(e.params!.width) / 2 }; });
  for (const n of names) {
    draw(w, n)?.traverse((o) => {
      const m = o as THREE.Mesh; if (!m.isMesh) return;
      const at = m.geometry.attributes.position, ix = m.geometry.index, count = ix ? ix.count : at.count;
      for (let i = 0; i < count; i += 3) tri.push([0, 1, 2].map((k) => { const v = ix ? ix.getX(i + k) : i + k; return [at.getX(v), at.getZ(v)] as [number, number]; }));
    });
  }
  const side = (a: [number, number], b: [number, number], x: number, z: number) => (b[0] - a[0]) * (z - a[1]) - (b[1] - a[1]) * (x - a[0]);
  let bare = 0, loose = 0;
  for (let x = box[0] + step / 2; x < box[2]; x += step) for (let z = box[1] + step / 2; z < box[3]; z += step) {
    let under = false, beside = true;
    for (const { c, half } of roads) for (let i = 1; i < c.length; i++) {
      const [ax, az] = c[i - 1], vx = c[i][0] - ax, vz = c[i][1] - az, len = Math.hypot(vx, vz), along = ((x - ax) * vx + (z - az) * vz) / len, k = Math.max(0, Math.min(len, along));
      const d = Math.hypot(x - ax - (vx / len) * k, z - az - (vz / len) * k);
      if (d < half - 0.12 && along > 0.12 && along < len - 0.12) under = true;
      if (d < half + 0.12) beside = false;
    }
    if (!under && !beside) continue;
    const drawn = tri.some(([a, b, c]) => { const p = side(a, b, x, z), q = side(b, c, x, z), r = side(c, a, x, z); return (p >= 0 && q >= 0 && r >= 0) || (p <= 0 && q <= 0 && r <= 0); });
    if (under && !drawn) bare += step * step; else if (beside && drawn) loose += step * step;
  }
  return { bare, loose };
}

// Three footpaths of Eden's Old Town, and its east promenade with the two paths that go on from it.
test('paths that end on each other leave no hole between them and no loose pieces (#9953)', () => {
  const w = world(), plain = { maxGrade: 0, autoBridge: false, edging: false };
  placeP(w, 'core/footpath@1', 'link', { path: [[120, 63], [127, 63], [130, 66], [147, 66]] }, { ...plain, width: 3, material: 'stone' });
  placeP(w, 'core/footpath@1', 'short', { path: [[145, 64], [148, 67]] }, { ...plain, width: 2, material: 'gravel' });
  placeP(w, 'core/footpath@1', 'plaza', { path: [[145, 66], [141, 70], [141, 71], [141, 77], [139, 79], [139, 81]] }, { ...plain, width: 2, material: 'gravel' });
  // `short` lies across the end of `link`: what sticks out of it on either side is less than its own width, and leads nowhere
  const town = paving(w, ['link', 'short', 'plaza'], [138, 60, 152, 72], ['link', 'plaza']);
  placeP(w, 'core/footpath@1', 'promenade', { path: [[105, -40], [105, 90.5], [105, 133]] }, { ...plain, width: 4, material: 'stone' });
  placeP(w, 'core/footpath@1', 'harbour', { path: [[105, 90.5], [105, 131], [99, 139]] }, { ...plain, width: 3, material: 'gravel' });
  placeP(w, 'core/footpath@1', 'resort', { path: [[105, 133], [154, 133], [158, 128.5], [170, 128.5], [174, 133], [198, 133], [259, 130]] }, { ...plain, width: 3.5, material: 'stone' });
  const gate = paving(w, ['promenade', 'harbour', 'resort'], [98, 118, 114, 140]);
  // a whole flag is left out or kept where another path begins: up to 1 m² of such edges in all
  assert.ok(town.bare < 1, `Old Town: ${town.bare.toFixed(2)} m² of path is drawn by none`);
  assert.ok(town.loose < 0.1, `Old Town: ${town.loose.toFixed(2)} m² of paving lies beside every path`);
  assert.ok(gate.bare < 1, `promenade: ${gate.bare.toFixed(2)} m² of path is drawn by none`);
});

test('a corner piece lies between two paths that are really there (#9953)', () => {
  const w = world(), plain = { maxGrade: 0, autoBridge: false, edging: false, material: 'gravel' };
  placeP(w, 'core/footpath@1', 'through', { path: [[-20, 0], [20, 0]] }, { ...plain, width: 3 });
  placeP(w, 'core/footpath@1', 'slant', { path: [[0, 0], [8, 13.86]] }, { ...plain, width: 2 });
  placeP(w, 'core/footpath@1', 'short', { path: [[-12, 3.5], [-12, 14]] }, { ...plain, width: 2 });
  // `slant` leaves at 60 degrees: beside the wide path's edge its corners begin where its own edges do, at x -0.2 and 2.1
  for (const [x0, x1] of [[-1.4, -0.4], [2.3, 3.3]]) {
    const { loose } = paving(w, ['through', 'slant'], [x0, 1.62, x1, 1.72]);
    assert.ok(loose > 0.095, `slant: ${loose.toFixed(3)} of 0.100 m² beside the edge from x ${x0} is paved`);
  }
  // `short` stops 2 m before the wide path: its end is straight
  const { loose } = paving(w, ['through', 'short'], [-18, -3, -6, 8]);
  assert.ok(loose < 0.1, `short: ${loose.toFixed(2)} m² of paving lies beside both paths`);
});

test('a short end past another path is drawn where it is all there is, or leads on (#9953)', () => {
  const plain = { maxGrade: 0, autoBridge: false, edging: false, material: 'gravel', width: 2 };
  const bare = (paths: Record<string, [number, number][]>, box: [number, number, number, number]) => {
    const w = world(); for (const [name, path] of Object.entries(paths)) placeP(w, 'core/footpath@1', name, { path }, plain);
    return paving(w, Object.keys(paths), box).bare;
  };
  const street: [number, number][] = [[-20, 0], [20, 0]];
  // a front path from the street's middle to a door 1.8 m past its edge: nothing of it lies on the other side
  const front = bare({ street, front: [[0, 0], [0, 2.8]] }, [-1, 1, 1, 2.8]);
  assert.ok(front < 0.3, `front path: ${front.toFixed(2)} of 3.60 m² is drawn by none`);
  // a path that crosses the street and ends 1.8 m past its edge, where a third one goes on
  const third = bare({ street, cross: [[0, -10], [0, 2.8]], on: [[0, 2.8], [9, 2.8]] }, [-1, 1, 1, 2.8]);
  assert.ok(third < 0.3, `third path: ${third.toFixed(2)} of 3.60 m² is drawn by none`);
  // a loop whose two ends meet 1.5 m past the street's edge
  const loop = bare({ street, loop: [[0, 2.5], [0, -10], [9, -10], [9, 2.5], [0.4, 2.5]] }, [-1, 1, 1, 2.5]);
  assert.ok(loop < 0.3, `loop: ${loop.toFixed(2)} of 3.00 m² is drawn by none`);
});

test('a lane along a wider road of the same material is not drawn on it a second time (#10190)', () => {
  const plain = { maxGrade: 0, autoBridge: false, kerb: false, shoulder: 0, lines: false };
  const made = (material: string) => {
    const w = world();
    placeP(w, 'core/road@1', 'street', { path: [[-60, 0], [60, 0]] }, { ...plain, width: 9, material: 'gravel' });
    // it comes from beside the street, runs along in its right half and leaves it again
    placeP(w, 'core/track@1', 'lane', { path: [[-50, 12], [-30, 2.5], [20, 2.5], [40, 12]] }, { ...plain, width: 3, material });
    return w;
  };
  /** Corners the lane draws where all its width lies on the street. */
  const onStreet = (w: WorldModel) => { let n = 0; draw(w, 'lane')?.traverse((o) => { const m = o as THREE.Mesh; if (!m.isMesh) return; const at = m.geometry.attributes.position; for (let i = 0; i < at.count; i++) if (Math.abs(at.getX(i) + 5) < 15) n++; }); return n; };
  const same = made('gravel');
  assert.ok(paving(same, ['street', 'lane'], [20, 0, 36, 12]).bare < 1, 'nothing of either is missing');
  assert.equal(onStreet(same), 0, 'the lane itself draws nothing on the street');
  assert.ok(paving(same, ['lane'], [34, 7, 39, 12]).bare < 1, 'off the street the lane is drawn whole');
  assert.ok(onStreet(made('dirt')) > 100, 'another material lies on the street and shows');
  // the street begins on the lane, which comes round its end: one of the two draws the ground they share
  const w = world();
  placeP(w, 'core/road@1', 'street', { path: [[-20, 0], [20, 0]] }, { ...plain, width: 9, material: 'gravel' });
  placeP(w, 'core/track@1', 'lane', { path: [[-22, -20], [-22, -4], [-16, 3], [30, 3]] }, { ...plain, width: 3, material: 'gravel' });
  const { bare } = paving(w, ['street', 'lane'], [-25, -6, 0, 6]);
  assert.ok(bare < 1, `${bare.toFixed(1)} m² of the two are drawn by neither`);
});

test('where two roads of the same look cross, the rim of the round patch lies on them; between other looks it stays above (#10191)', () => {
  const rimAt = (material: string) => {
    const w = world(), plain = { kerb: false, lines: false, shoulder: 0 };
    placeP(w, 'core/road@1', 'one', { path: [[-30, 0], [30, 0]] }, { ...plain, width: 6, material: 'dirt' }); placeP(w, 'core/road@1', 'two', { path: [[0, -30], [0, 30]] }, { ...plain, width: 6, material });
    const lifts: number[] = [], r = 6 / 2 + 1.4; // the crossing's radius (junctions)
    for (const n of ['one', 'two']) draw(w, n)!.traverse((o) => { const pos = (o as THREE.Mesh).geometry?.attributes.position; if (pos) for (let i = 0; i < pos.count; i++) if (Math.abs(Math.hypot(pos.getX(i), pos.getZ(i)) - r) < 1e-4) lifts.push(pos.getY(i) - w.terrain.sample(pos.getX(i), pos.getZ(i))); });
    assert.ok(lifts.length >= 24, `${lifts.length} corners on the rim`); return Math.max(...lifts);
  };
  assert.ok(Math.abs(rimAt('dirt') - 0.052) < 1e-3); assert.ok(Math.abs(rimAt('gravel') - 0.075) < 1e-3);
});

test('a worn road is ragged at its edges and as the ground is there, whole where roads meet, and no heavier than a new one', () => {
  const made = (more: Record<string, unknown>) => {
    const w = world(), look = { width: 8, material: 'gravel', color: '#7d7871', kerb: false, lines: false, shoulder: 0, maxGrade: 0, ...more };
    placeP(w, 'core/road@1', 'one', { path: [[-60, 0], [60, 0]] }, look); placeP(w, 'core/road@1', 'cross', { path: [[-30, -40], [-30, 40]] }, look); placeP(w, 'core/road@1', 'tee', { path: [[30, 0], [30, 40]] }, look);
    return w;
  };
  const worn = made({ wear: 1 }), fresh = made({}), names = ['one', 'cross', 'tee'];
  /** The corners of `one` between its crossings: how far out they lie, and how bright they are. */
  const corners = (w: WorldModel) => { const out: { z: number; b: number }[] = []; draw(w, 'one')!.traverse((o) => { const g = (o as THREE.Mesh).geometry; if (!g) return; const p = g.attributes.position, c = g.attributes.color; for (let i = 0; i < p.count; i++) if (Math.abs(p.getX(i)) < 20) out.push({ z: Math.abs(p.getZ(i)), b: c.getY(i) }); }); return out; };
  const edge = (w: WorldModel) => corners(w).filter((c) => c.z > 3.05), middle = (w: WorldModel) => corners(w).filter((c) => c.z < 1.5), mean = (l: { b: number }[]) => l.reduce((s, c) => s + c.b, 0) / l.length;
  assert.ok(edge(fresh).every((c) => Math.abs(c.z - 4) < 1e-6), 'new: straight');
  const out = edge(worn).map((c) => c.z); assert.ok(Math.max(...out) - Math.min(...out) > 0.3 && Math.max(...out) <= 4 + 1e-6 && Math.min(...out) >= 3 - 1e-6, `edge ${Math.min(...out)} to ${Math.max(...out)}`);
  const apart = (w: WorldModel) => mean(edge(w)) - mean(middle(w));
  assert.ok(apart(worn) > 0.04 && Math.abs(apart(fresh)) < 0.01, `its edge is greener, as the grass beside it: ${apart(worn)}, new ${apart(fresh)}`);
  for (const at of [[-32.9, -8, -27.1, 8], [27.1, -2.9, 32.9, 8]] as [number, number, number, number][]) { const { bare } = paving(worn, names, at); assert.ok(bare < 0.6, `${bare.toFixed(2)} m² bare where they meet`); }
  assert.ok(names.reduce((s, n) => s + tris(draw(worn, n)), 0) <= names.reduce((s, n) => s + tris(draw(fresh, n)), 0));
});

test('a highway has its middle line in its own colour (#10526), and old asphalt a surface of its own: the ground’s colour and the way in from its edge at every corner (#10723)', () => {
  const plain = { kerb: false, shoulder: 0, maxGrade: 0, width: 12, material: 'asphalt', color: '#6b7078' };
  const made = (def: string, look: Record<string, unknown>) => { const w = world(); placeP(w, def, 'way', { path: [[-60, 0], [60, 0]] }, { ...plain, ...look }); return w; };
  const count = (w: WorldModel, is: (r: number, g: number, b: number, z: number, y: number) => boolean) => { let n = 0; draw(w, 'way')!.traverse((o) => { const g = (o as THREE.Mesh).geometry; if (!g) return; const p = g.attributes.position, c = g.attributes.color; for (let i = 0; i < p.count; i++) if (is(c.getX(i), c.getY(i), c.getZ(i), Math.abs(p.getZ(i)), p.getY(i))) n++; }); return n; };
  const yellow = (r: number, g: number, b: number, z: number) => b < g * 0.5 && z < 0.1, white = (r: number, g: number, b: number, z: number) => b > 0.6 && z > 5;
  const highway = made('core/street@1', { middle: '#c79a1e' }), street = made('core/street@1', {});
  assert.ok(count(highway, yellow) > 40 && count(highway, white) > 100); assert.equal(count(street, yellow), 0);
  const worn = made('core/road@1', { wear: 0.4 }), fresh = made('core/road@1', {}), only = (w: WorldModel) => { const all: THREE.Mesh[] = []; draw(w, 'way')!.traverse((o) => { if ((o as THREE.Mesh).isMesh) all.push(o as THREE.Mesh); }); assert.equal(all.length, 1); return all[0]; };
  const old = only(worn), g = old.geometry, p = g.attributes.position, into = g.attributes.roadIn; assert.equal((old.material as THREE.Material).name, 'worn road'); assert.equal(only(fresh).geometry.attributes.roadIn, undefined);
  for (let i = 0; i < p.count; i++) assert.ok(Math.abs(into.getX(i) - (6 - Math.abs(p.getZ(i)))) < 1e-4, `${into.getX(i)} m in at ${p.getZ(i)}`);
  assert.equal(only(made('core/road@1', { wear: 0.4 })).material, old.material, 'two of one look share it'); assert.ok(tris(draw(worn, 'way')) <= tris(draw(fresh, 'way')));
});

test('a worn way over sand has its ruts in its surface, not on it: fewer triangles, the way in from its edge at every corner, up to the middle (#10723)', () => {
  const made = (look: Record<string, unknown>) => { const w = world(); placeP(w, 'core/track@1', 'way', { path: [[-60, 0], [60, 0]] }, { width: 4, material: 'sand', color: '#b5aca2', shoulder: 0, maxGrade: 0, ...look }); return w; };
  const all: THREE.Mesh[] = [], worn = made({ wear: 0.5 }); draw(worn, 'way')!.traverse((o) => { if ((o as THREE.Mesh).isMesh) all.push(o as THREE.Mesh); }); assert.equal(all.length, 1);
  const m = all[0].material as THREE.Material, p = all[0].geometry.attributes.position, into = all[0].geometry.attributes.roadIn; let most = 0;
  assert.equal(m.name, 'worn way'); assert.equal(m.customProgramCacheKey(), 'worn-road/4'); assert.equal(m.alphaToCoverage, true, 'its edge is soft'); assert.ok(Math.abs(m.userData.oldRoad[4] - 1.12) < 1e-9);
  for (let i = 0; i < p.count; i++) { most = Math.max(most, into.getX(i)); assert.ok(Math.abs(into.getX(i) - (2 - Math.abs(p.getZ(i)))) < 1e-4); }
  assert.ok(Math.abs(most - 2) < 1e-4, `${most}`); assert.ok(tris(draw(worn, 'way')) < tris(draw(made({}), 'way')));
});

test('two wide painted grounds that overlap are the same triangles there, so the same one is on top at every point (#10526)', () => {
  // each from its own corner, over ground that is flat to some millimetres
  const w = world(), uneven = (x: number, z: number) => 3 + 0.004 * Math.sin(x / 2.3) * Math.cos(z / 1.9), flat = Object.create(w, { terrain: { value: Object.create(w.terrain, { sample: { value: uneven } }) } }) as WorldModel;
  const areas: Record<string, [number, number][]> = { under: [[-131, -90], [140, -90], [140, 101], [-131, 101]], over: [[-97.3, -61.7], [203, -61.7], [203, 160], [-97.3, 160]] }, seen: Map<string, number>[] = [];
  for (const [name, area] of Object.entries(areas)) {
    placeP(w, 'core/lawn@1', name, { area }, { material: name === 'under' ? 'sand' : 'dirt' });
    const plain = new Soup(); for (const _ of drapeAreaSteps(plain, area, 2, uneven, 0.02, () => [1, 1, 1])) { /* all */ }
    const g = (draw(flat, name) as THREE.Mesh).geometry, p = g.attributes.position, n = g.index ? g.index.count : p.count, at = new Map<string, number>(); assert.equal(n / 3, plain.tris, `${name}: every square of its own`);
    const c = [0, 0, 0].map(() => new THREE.Vector3());
    for (let i = 0; i < n; i += 3) {   // the height at each whole metre
      c.forEach((v, k) => v.fromBufferAttribute(p, g.index ? g.index.getX(i + k) : i + k)); const [a, b, d] = c, m = (b.x - a.x) * (d.z - a.z) - (d.x - a.x) * (b.z - a.z); if (Math.abs(m) < 1e-9) continue;
      for (let x = Math.ceil(Math.min(a.x, b.x, d.x)); x <= Math.max(a.x, b.x, d.x); x++) for (let z = Math.ceil(Math.min(a.z, b.z, d.z)); z <= Math.max(a.z, b.z, d.z); z++) {
        const u = ((x - a.x) * (d.z - a.z) - (d.x - a.x) * (z - a.z)) / m, v = ((b.x - a.x) * (z - a.z) - (x - a.x) * (b.z - a.z)) / m; if (u >= -1e-6 && v >= -1e-6 && u + v <= 1 + 1e-6) at.set(`${x},${z}`, a.y + u * (b.y - a.y) + v * (d.y - a.y));
      }
    }
    seen.push(at);
  }
  let both = 0, apart = 0; for (let x = -94; x <= 137; x++) for (let z = -58; z <= 98; z++) { const a = seen[0].get(`${x},${z}`), b = seen[1].get(`${x},${z}`); assert.ok(a !== undefined && b !== undefined, `a hole at ${x},${z}`); both++; if (Math.abs(a - b) > 1e-5) apart++; }
  assert.ok(both > 30_000); assert.equal(apart, 0, `at ${apart} of ${both} points one lies above the other`);
});
test('the land never rises through a wide painted ground: at a mound\'s foot too the paint lies its 2 cm over the mesh the land is drawn with', () => {
  // the land as WorldEntityLayer.ts draws it: squares of 2 m, each halved from (x + 2, z) to (x, z + 2)
  const mound = (x: number, z: number) => 3 + 2.4 * Math.max(0, 1 - Math.hypot(x - 11.3, z + 7.9) / 14) ** 0.8, w = world(), flat = Object.create(w, { terrain: { value: Object.create(w.terrain, { sample: { value: mound } }) } }) as WorldModel;
  const land = (x: number, z: number) => { const i = Math.floor(x / 2) * 2, j = Math.floor(z / 2) * 2, u = (x - i) / 2, v = (z - j) / 2, b = mound(i + 2, j), c = mound(i, j + 2); if (u + v <= 1) { const a = mound(i, j); return a + (b - a) * u + (c - a) * v; } const d = mound(i + 2, j + 2); return d + (c - d) * (1 - u) + (b - d) * (1 - v); };
  placeP(w, 'core/lawn@1', 'paint', { area: [[-31, -40.5], [47, -38], [52, 33], [-29.5, 30]] }, { material: 'sand' });
  const g = (draw(flat, 'paint') as THREE.Mesh).geometry, p = g.attributes.position, n = g.index ? g.index.count : p.count, at = [0, 0, 0].map(() => new THREE.Vector3()); let seen = 0;
  for (let i = 0; i < n; i += 3) { at.forEach((v, k) => v.fromBufferAttribute(p, g.index ? g.index.getX(i + k) : i + k)); for (const [a, b, c] of [[1 / 3, 1 / 3, 1 / 3], [0.6, 0.3, 0.1], [0.1, 0.2, 0.7]]) { const q = new THREE.Vector3().addScaledVector(at[0], a).addScaledVector(at[1], b).addScaledVector(at[2], c); assert.ok(Math.abs(q.y - land(q.x, q.z) - 0.02) < 1e-4, `${q.x.toFixed(2)},${q.z.toFixed(2)}: ${((q.y - land(q.x, q.z)) * 100).toFixed(1)} cm over the land`); seen++; } }
  assert.ok(seen > 5000, `${seen}`);
});

test('a road over hills is not pierced by the painted ground it crosses (#10581)', () => {
  const w = world(); applyBatch(w, { ops: [[-60, -40], [30, -50], [0, 20], [70, 30], [-50, 60]].map((p, i) => ({ op: 'place', def: 'core/hill@1', name: `h${i}`, p, params: { height: 10, radius: 40 } })) } as never, 'god', 0);
  placeP(w, 'core/road@1', 'road', { path: [[-100, -70], [-20, -10], [60, 5], [100, 80]] }); placeP(w, 'core/footpath@1', 'footpath', { path: [[-90, 60], [-30, 40], [40, -30], [90, -80]] });
  const h = (x: number, z: number) => w.terrain.sample(x, z), paint = (x: number, z: number) => { const i = Math.floor(x / 2) * 2, j = Math.floor(z / 2) * 2, u = (x - i) / 2, v = (z - j) / 2, b = h(i + 2, j), c = h(i, j + 2), a = u + v <= 1 ? h(i, j) : h(i + 2, j + 2); return 0.02 + (u + v <= 1 ? a + (b - a) * u + (c - a) * v : a + (c - a) * (1 - u) + (b - a) * (1 - v)); };
  for (const name of ['road', 'footpath']) {
    let all = 0, under = 0; draw(w, name)!.traverse((o) => { const m = o as THREE.Mesh; if (!m.isMesh) return; const p = m.geometry.attributes.position, n = m.geometry.attributes.normal, g = m.geometry.index, at = [0, 0, 0].map(() => new THREE.Vector3());
      for (let i = 0; i < (g?.count ?? p.count); i += 3) { const ids = [0, 1, 2].map((k) => g ? g.getX(i + k) : i + k); if (ids.some((k) => n.getY(k) < 0.8)) continue; at.forEach((v, k) => v.fromBufferAttribute(p, ids[k])); const area = Math.abs((at[1].x - at[0].x) * (at[2].z - at[0].z) - (at[2].x - at[0].x) * (at[1].z - at[0].z));
        for (const [a, b, c] of [[1 / 3, 1 / 3, 1 / 3], [0.6, 0.2, 0.2], [0.2, 0.6, 0.2], [0.2, 0.2, 0.6]]) { const q = new THREE.Vector3().addScaledVector(at[0], a).addScaledVector(at[1], b).addScaledVector(at[2], c); all += area; if (q.y < paint(q.x, q.z)) under += area; } } });
    assert.ok(all > 100 && under < all * 0.006, `${name}: ${(under / all * 100).toFixed(2)} % of it lies under the paint`);
  }
});
test('a way that is only a line draws nothing, and the road it runs on is whole and has no crossing with it', () => {
  const made = (lane: Record<string, unknown> | null) => {
    const w = world(), plain = { kerb: false, lines: false, shoulder: 0, maxGrade: 0 };
    placeP(w, 'core/road@1', 'street', { path: [[-40, 0], [40, 0]] }, { ...plain, width: 8, material: 'asphalt' });
    if (lane) placeP(w, 'core/track@1', 'lane', { path: [[-30, -12], [-10, 2.5], [10, 2.5], [30, -12]] }, { ...plain, width: 3, material: 'gravel', ...lane });
    return w;
  };
  const alone = tris(draw(made(null), 'street')), line = made({ surface: false });
  assert.equal(draw(line, 'lane'), null); assert.equal(tris(draw(line, 'street')), alone);
  const seen = made({}); assert.ok(tris(draw(seen, 'lane')) > 0); assert.notEqual(tris(draw(seen, 'street')) + tris(draw(seen, 'lane')), alone);
});

test('#10723: a road without `wear` is what it was before old asphalt had a surface of its own, to the byte', () => {
  const hash = createHash('sha256'), looks = [{ material: 'asphalt' }, { material: 'asphalt', lines: true, kerb: true }, { material: 'asphalt', wear: 0 }, { material: 'gravel' }, { material: 'cobble' }, { material: 'dirt', shoulder: 1 }];
  for (const look of looks) for (const def of ['core/road@1', 'core/street@1']) {
    const w = world(), all = { width: 8, maxGrade: 0, ...look }; placeP(w, def, 'one', { path: [[-60, 0], [0, 12], [60, 0]] }, all); placeP(w, def, 'cross', { path: [[-30, -40], [-30, 40]] }, all);
    for (const n of ['one', 'cross']) draw(w, n)!.traverse((o) => { const m = o as THREE.Mesh; if (!m.isMesh) return; assert.equal(m.geometry.attributes.roadIn, undefined); assert.notEqual((m.material as THREE.Material).name, 'worn road');
      for (const k of Object.keys(m.geometry.attributes).sort()) { const a = m.geometry.attributes[k].array; hash.update(k); hash.update(new Uint8Array(a.buffer, a.byteOffset, a.byteLength)); } if (m.geometry.index) hash.update(new Uint8Array(new Uint32Array(m.geometry.index.array).buffer)); });
  }
  assert.equal(hash.digest('hex').slice(0, 16), '04c0e54b75cb7aea');
});

test('#10723: on a phone a worn road or way is what it was before it had a surface of its own, to the byte: plain program, cracks and ruts as pieces', () => {
  const page = globalThis as unknown as { window?: unknown; location?: unknown }, was = [page.window, page.location], hash = createHash('sha256');
  const roads: [string, Record<string, unknown>][] = [['core/road@1', { material: 'asphalt', wear: 0.4 }], ['core/street@1', { material: 'asphalt', wear: 0.6, lines: true, middle: '#c79a1e' }], ['core/track@1', { material: 'sand', wear: 0.5, width: 4 }], ['core/road@1', { material: 'dirt', wear: 0.7, width: 5 }]];
  try {
    page.window = globalThis; page.location = { search: '?quality=phone' };
    for (const [def, look] of roads) {
      const w = world(), all = { width: 8, maxGrade: 0, ...look }; placeP(w, def, 'one', { path: [[-60, 0], [0, 12], [60, 0]] }, all); placeP(w, def, 'cross', { path: [[-30, -40], [-30, 40]] }, all);
      for (const n of ['one', 'cross']) draw(w, n)!.traverse((o) => { const m = o as THREE.Mesh; if (!m.isMesh) return; assert.equal(m.geometry.attributes.roadIn, undefined); assert.doesNotMatch((m.material as THREE.Material).name, /^worn /);
        for (const k of Object.keys(m.geometry.attributes).sort()) { const a = m.geometry.attributes[k].array; hash.update(k); hash.update(new Uint8Array(a.buffer, a.byteOffset, a.byteLength)); } if (m.geometry.index) hash.update(new Uint8Array(new Uint32Array(m.geometry.index.array).buffer)); });
    }
  } finally { [page.window, page.location] = was; if (was[0] === undefined) delete page.window; if (was[1] === undefined) delete page.location; }
  assert.equal(hash.digest('hex').slice(0, 16), 'f769c31920497486');
});
