// W2b: old Eden's per-building finish on building/1 (node --test apps/web/src/gen-mesh/building-finish.test.ts).
// The facade material picks the wall pattern, the roof colour the roof pattern; only the outer face of the walls is
// marked for it (rooms inside keep their plaster); glass and metal stay plain; draws and geometry are unchanged.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GENERATORS, type Value } from '@souls/generators';
import { CORE_KIT, WorldModel, coreLibrary, type Entity } from '@souls/world-compiler';
import { meshFor, type MeshCtx } from './registry.ts';
import { MaterialLib } from './materials.ts';
import { FOOT } from './building-foot.ts';
import { buildingFinish, buildingJob } from './building.mesh.ts';

function draw(name: string, extra: Record<string, unknown>, palette?: string, state?: Record<string, unknown>) {
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'b1' });
  for (const d of CORE_KIT) w.defineDef(d, 'core', 0);
  if (palette) (w.state as Record<string, unknown>).ground = { palette };
  const def = w.def(`core/${name}@1`)!;
  const params = Object.fromEntries(Object.entries({ ...GENERATORS['building/1'].params, ...def.params }).filter(([, f]) => f.default !== undefined).map(([k, f]) => [k, f.default]));
  Object.assign(params, extra);
  const e = { id: 'b1', def: def.ref, in: { parent: 'world' }, by: 'b1', born: 0, v: 1, params, ...(state ? { state } : {}) } as Entity;
  const ctx = { def, entity: e, params, args: def.make.kind === 'gen' ? def.make.args ?? {} : {}, baked: w.bake(def, params as Record<string, Value>, 7), model: w, materials: new MaterialLib(), tint: (_k: string, f: string) => f } as unknown as MeshCtx;
  return meshFor(def)!.build(ctx)!;
}
const walls = (g: THREE.Object3D) => { const out: THREE.Mesh[] = []; g.traverse((o) => { const m = o as THREE.Mesh; if (m.isMesh && / wall$/.test(m.name)) out.push(m); }); return out; };

test('the facade material picks the wall pattern and the roof colour the roof pattern', () => {
  assert.deepEqual(buildingFinish('stone', '#c8b08a', '#8a3b2a', 1, false), { wall: 2, roof: 0 });
  assert.deepEqual(buildingFinish('wood', '#a4774f', '#5d6268', 1, false), { wall: 3, roof: 1 });
  assert.ok([0, 1].includes(buildingFinish('brick', '#9a4a36', '#5d4a3f', 7, false)!.wall));
  assert.equal(buildingFinish('plaster', '#d49a8c', '#8a3b2a', 7, false)!.wall, 4, 'outside Eden plaster stays limewash');
  assert.equal(buildingFinish('glass', '#ffffff', '#8a3b2a', 1, true), null);
  assert.equal(buildingFinish('metal', '#ffffff', '#8a3b2a', 1, true), null);
  // in Eden's look painted render varies across buildings as old Eden's districts did
  const seen = new Set<number>(); for (let s = 0; s < 64; s++) seen.add(buildingFinish('plaster', '#9a5a40', '#8a3b2a', s * 7919, true)!.wall);
  assert.ok(seen.size >= 3, [...seen].join());
});

test('only the outer face of a building is marked for its finish, with one material per pattern', () => {
  const g = draw('cottage', { material: 'brick', floors: 2 }, 'meadow');
  const marked = walls(g).filter((m) => m.geometry.attributes.edenFace);
  assert.ok(marked.length, 'outer walls carry edenFace');
  for (const m of marked) {
    const f = m.geometry.attributes.edenFace.array as Float32Array, ones = f.reduce((a, b) => a + b, 0);
    assert.equal(f.length, m.geometry.attributes.position.count);
    // storeys hold both sides of the outer walls; the roof's gable ends are outer through and through
    if (/^level-/.test(m.name)) assert.ok(ones > 0 && ones < f.length, `${m.name}: outer and inner faces both present (${ones}/${f.length})`);
    else assert.ok(ones > 0, m.name);
    assert.match((m.material as THREE.Material).name, /^building wall (running|Flemish) brick$/);
  }
  const plain = draw('greenhouse', { material: 'glass' }, 'meadow');
  assert.equal(walls(plain).some((m) => m.geometry.attributes.edenFace), false, 'glass buildings keep the plain kit');
});

test('outer-face marks survive the worker hand-off (raw -> fromRaw)', async () => {
  const { Builder } = await import('./building-kit.ts');
  const b = new Builder();
  b.wallSlab(0, 4, 0, 3, -0.1, 0.1, '#aa5544', '#eeeeee', { outer: 1 });
  const raw = JSON.parse(JSON.stringify(b.raw().map((r) => ({ ...r, p: [...r.p], n: [...r.n], c: [...r.c] }))));
  const again = Builder.fromRaw(raw.map((r: { k: string; p: number[]; n: number[]; c: number[]; face?: number[] }) => ({ ...r, p: Float32Array.from(r.p), n: Float32Array.from(r.n), c: Float32Array.from(r.c) })));
  again.finish = { wall: 0, roof: 0 };
  const { groups } = again.emit(new MaterialLib());
  const wall = [...groups.values()][0].children[0] as THREE.Mesh, f = wall.geometry.attributes.edenFace.array as Float32Array;
  assert.deepEqual([...f], [1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0], 'the plus (outer) face only');
});

test('a building whose stair keeps a body clear keeps its shutters, flower boxes and finish (#8772)', () => {
  const library = coreLibrary(), seed = (ref: string) => {
    const def = library.get(ref)!, args = def.make.kind === 'gen' ? def.make.args ?? {} : {};
    const params = Object.fromEntries(Object.entries({ ...GENERATORS['building/1'].params, ...def.params }).filter(([, f]) => f.default !== undefined).map(([k, f]) => [k, f.default]));
    return buildingJob({ def, params, args } as unknown as Parameters<typeof buildingJob>[0], {} as unknown as Parameters<typeof buildingJob>[1], '#d49a8c').seed;
  };
  assert.equal(seed('core/cottage@4'), seed('core/cottage@3'));
  assert.equal(seed('core/cottage@5'), seed('core/cottage@4'), 'nor where its landing leaves a medium body room (#8883)');
  assert.notEqual(seed('core/cottage@4'), seed('core/cottage@1'));
  for (const name of ['core/house', 'core/hall']) assert.equal(seed(`${name}@5`), seed(`${name}@4`), `${name}: nor the floor at its flight's foot (#9188)`);
  for (const name of ['core/tower', 'core/lighthouse']) {
    assert.equal(seed(`${name}@4`), seed(`${name}@3`), `${name}: nor a landing between its spiral flights`);
    assert.notEqual(seed(`${name}@4`), seed(`${name}@1`));
  }
});

test('a neglected building fades inside and keeps its shape, its wall colour and its details', () => {
  const colours = (wear: number) => { const out: number[] = [], at: number[] = []; draw('shed', { material: 'plaster', roof: 'none', wall: '#c9b9a4', wear }).traverse((o) => { const m = o as THREE.Mesh; if (!m.isMesh || / glow$/.test(m.name)) return; const c = m.geometry.attributes.color; for (let i = 0; i < (c?.count ?? 0); i++) out.push(c.getX(i), c.getY(i), c.getZ(i)); at.push(...m.geometry.attributes.position.array); }); return { out, at }; };
  const kept = colours(0), left = colours(1), warm = (a: number[]) => { let most = 0; for (let i = 0; i < a.length; i += 3) most = Math.max(most, a[i] - a[i + 2]); return most; };
  assert.deepEqual(left.at, kept.at, 'the same shape');
  assert.ok(warm(left.out) < warm(kept.out) * 0.7, `no fresh wood: ${warm(left.out).toFixed(2)} against ${warm(kept.out).toFixed(2)}`);
});

test('a house is kept up unless its own `wear` says otherwise: its foot is marked, its trim finished, and from .3 on the trim is plain paint again (#11531)', () => {
  const plaster = { material: 'plaster', floors: 2 }, trims = (wear: number) => { const out = new Set<string>(); draw('cottage', { ...plaster, wear }).traverse((o) => { const m = o as THREE.Mesh; if (m.isMesh && / trim$/.test(m.name)) out.add((m.material as THREE.Material).name); }); return [...out]; };
  assert.deepEqual(trims(0), ['building trim']); assert.deepEqual(trims(0.1), ['building trim']); for (const wear of [0.3, 0.5, 1]) assert.ok(trims(wear).length > 0 && !trims(wear).includes('building trim'), `${wear}`);
  const marks = new Set<number>(); for (const m of walls(draw('cottage', plaster))) for (const v of m.geometry.attributes.edenFace?.array ?? []) marks.add(Math.round(v * 100) / 100); assert.deepEqual([...marks].sort(), [0, FOOT, 1]);
  assert.equal(buildingFinish('plaster', '#d49a8c', '#8a3b2a', 7, false)!.wear, undefined); for (const [wear, drawn] of [[0.09, undefined], [0.1, 0.1], [0.29, 0.2], [0.3, 0.3], [0.7, 0.3]] as const) assert.equal(buildingFinish('plaster', '#d49a8c', '#8a3b2a', 7, false, wear)!.wear, drawn, `${wear}`);
  const round = new Set<number>(); for (const m of walls(draw('lighthouse', {}))) for (const v of m.geometry.attributes.edenFace?.array ?? []) round.add(Math.round(v * 100) / 100); assert.ok(!round.has(FOOT) && round.has(1), 'a round foot is plain paint');
});

test('a house given another colour keeps its planks, its roof tiles and the rooms behind its panes (#11586)', () => {
  const of = (state?: Record<string, unknown>) => {
    const out = new Map<string, THREE.MeshStandardMaterial>();
    draw('cottage', { material: 'wood', floors: 2 }, 'meadow', state).traverse((o) => { const m = o as THREE.Mesh; if (m.isMesh && / (wall|roof|floor|glass)$/.test(m.name)) out.set(m.name, m.material as THREE.MeshStandardMaterial); });
    return out;
  };
  const drawn = (m: THREE.Material) => {
    const sh = { uniforms: { uEdenNight: {}, uEdenWindows: {} } as Record<string, { value?: unknown }>, vertexShader: 'void main() {\n#include <begin_vertex>\n#include <project_vertex>', fragmentShader: 'void main() {\n#include <color_fragment>\n#include <emissivemap_fragment>' };
    m.onBeforeCompile(sh as never, null as never);
    return [m.customProgramCacheKey(), sh.vertexShader, sh.fragmentShader, sh.uniforms.edenStyle?.value, sh.uniforms.edenRealism?.value];
  };
  const as = of(), painted = of({ tint: '#808080' });
  for (const part of [' wall', ' roof', ' floor', ' glass']) assert.ok([...as.keys()].some((k) => k.endsWith(part)), part);
  assert.deepEqual([...painted.keys()], [...as.keys()]);
  for (const [name, m] of as) {
    const p = painted.get(name)!;
    assert.notEqual(p, m, `${name}: a copy, the shared one keeps its colour`);
    assert.ok(p.color.r < m.color.r * 0.5, `${name}: darker`);
    assert.deepEqual(drawn(p), drawn(m), `${name}: drawn with the same finish`);
  }
});
