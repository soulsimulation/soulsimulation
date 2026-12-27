// A home's panes light up after dark (node --test apps/web/src/gen-mesh/home-windows.test.ts): the page finds them in the
// drawing, marks them in the mesh they are already in, and leaves every other thing as it was.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import * as THREE from 'three';
import { WorldModel, type Entity } from '@souls/world-compiler';
import { meshFor, type MeshCtx } from './registry.ts';
import { MaterialLib } from './materials.ts';
import { homePanes, isHome } from './home-windows.ts';
import './kit.mesh.ts';

type Def = { name: string; tags: string[]; make: { args: { shapes: Record<string, unknown>[] } } };
const template = JSON.parse(readFileSync(new URL('../../../../worlds/templates/mars-bombay-beach.json', import.meta.url), 'utf8')) as { batches: { ops: { def?: Def | string }[] }[] };
const worn = template.batches.flatMap((b) => b.ops).flatMap((o) => typeof o.def === 'object' && isHome(o.def) ? [o.def] : []);
/** The same homes, freshly painted: a weathered one lights its own panes (weathered.ts, and the last test here). */
const homes = worn.map((d): Def => ({ ...d, name: `fresh-${d.name}`, make: { ...d.make, args: { ...d.make.args, shapes: d.make.args.shapes.map(({ pattern: _, ...s }) => s) } } }));
const materials = new MaterialLib();
function draw(def: Def, params: Record<string, unknown> = {}) {
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'h' }); w.defineDef(def as never, 'h', 0);
  const d = w.def(`${def.name}@1`)!, all = { ...Object.fromEntries(Object.entries(d.params ?? {}).map(([k, f]) => [k, (f as { default?: unknown }).default])), ...params };
  const entity = { id: 'h', def: d.ref, in: { parent: 'world' }, by: 'h', born: 0, v: 1, params: all } as Entity;
  return meshFor(d)!.build({ def: d, entity, params: all, args: d.make.kind === 'gen' ? d.make.args ?? {} : {}, model: w, materials, tint: (k: string, f: string) => typeof all[k] === 'string' ? all[k] : f } as unknown as MeshCtx)!;
}
const meshes = (g: THREE.Object3D) => { const out: THREE.Mesh[] = []; g.traverse((o) => { if ((o as THREE.Mesh).isMesh) out.push(o as THREE.Mesh); }); return out; };
const marked = (g: THREE.Object3D) => meshes(g).filter((m) => m.geometry.attributes.edenPane);
const plain = (d: Def): Def => ({ ...d, tags: ['building'] });

test('every home of the town has panes, each marked once, on its outdoor face, in the mesh it was in', () => {
  assert.ok(homes.length >= 2);
  for (const def of homes) {
    const g = draw(def), panes = homePanes(def.make.args as never, { params: { side: 'none' } });
    assert.ok(panes.length >= 4, def.name);
    assert.equal(meshes(g).length, meshes(draw(plain(def))).length, 'no draw more');
    const [m, ...more] = marked(g); assert.ok(m); assert.equal(more.length, 0);
    const { edenPane, edenHome, position, normal } = m.geometry.attributes;
    let corners = 0;
    for (let i = 0; i < position.count; i++) {
      if (!edenPane.getZ(i)) continue; corners++;
      const u = edenPane.getX(i), v = edenPane.getY(i), w = edenPane.getZ(i), nx = normal.getX(i), nz = normal.getZ(i);
      assert.ok(u > -0.01 && u < w + 0.01 && v > -0.01 && v < 2);
      assert.ok(position.getX(i) * nx + position.getZ(i) * nz > 0, 'it looks out');
      // what the shader does backwards: from a corner to the place the home stands
      const along = u - w / 2 + edenHome.getX(i), out = edenHome.getY(i);
      assert.ok(Math.abs(position.getX(i) - (nz * along + nx * out)) < 1e-3 && Math.abs(position.getZ(i) - (-nx * along + nz * out)) < 1e-3, 'home');
      assert.ok(Math.abs(position.getY(i) - v - edenPane.getW(i)) < 1e-4);
    }
    assert.equal(corners, panes.length * 6);
  }
});

test('the drawing itself is the same: places, colours, and a material that differs only in its rooms', () => {
  for (const def of homes) {
    const a = marked(draw(def))[0], b = meshes(draw(plain(def))).find((m) => m.name === a.name)!;
    for (const k of ['position', 'normal', 'color']) assert.deepEqual(a.geometry.attributes[k].array, b.geometry.attributes[k].array, k);
    const x = a.material as THREE.MeshStandardMaterial, y = b.material as THREE.MeshStandardMaterial;
    assert.notEqual(x, y); assert.equal(b.geometry.attributes.edenPane, undefined);
    for (const k of ['name', 'roughness', 'metalness', 'side', 'transparent', 'opacity', 'vertexColors', 'emissiveIntensity'] as const) assert.equal(x[k], y[k], k);
    assert.notEqual(x.customProgramCacheKey(), y.customProgramCacheKey());
  }
});

test('homes of other colours share one material, so a street costs one program', () => {
  assert.equal(marked(draw(homes[0], { wall: '#c98f6a' }))[0].material, marked(draw(homes[0], { wall: '#7fb6b0' }))[0].material);
});

test('the shader takes the rooms where the page has a night, and stays as it was where it has none', () => {
  const m = marked(draw(homes[0]))[0].material as THREE.Material, { vertexShader, fragmentShader } = THREE.ShaderLib.standard;
  const night = { uniforms: { uEdenNight: {}, uEdenWindows: {} }, vertexShader, fragmentShader }; m.onBeforeCompile(night as never, null as never);
  assert.match(night.fragmentShader, /edenRoom\(o, d, R, seed, uEdenWindows\.y\)/); assert.match(night.vertexShader, /homeWorld \* instanceMatrix/);
  const bare = { uniforms: {}, vertexShader, fragmentShader }; m.onBeforeCompile(bare as never, null as never);
  assert.doesNotMatch(bare.vertexShader + bare.fragmentShader, /edenHome|edenRoom/i);
});

test('only upright panes of glass count, and only those the thing shows now', () => {
  const pane = { kind: 'box', at: [0, 1.4, 2], size: [1, 0.8, 0.03], tint: 'glass' }, of = (s: object, on = {}) => homePanes({ shapes: [{ ...pane, ...s }] } as never, on).length;
  assert.equal(of({}), 1); assert.equal(of({ tint: undefined, material: 'glass' }), 1);
  assert.equal(of({ tint: 'wall' }), 0); assert.equal(of({ size: [1, 0.03, 0.8] }), 0); assert.equal(of({ size: [1, 0.8, 0.8] }), 0);
  assert.equal(of({ pitch: 0.4 }), 0); assert.equal(of({ role: 'screen' }), 0);
  assert.equal(of({ when: 'side=porch' }, { params: { side: 'none' } }), 0); assert.equal(of({ when: 'side=porch' }, { params: { side: 'porch' } }), 1);
});

test('a turned pane looks out too, and a window that is only for a home is no home', () => {
  const [p] = homePanes({ shapes: [{ kind: 'box', at: [2, 1.4, 0], size: [1, 0.8, 0.03], tint: 'glass', yaw: -Math.PI / 2 }] } as never);
  assert.ok(p.out.x > 0.999 && Math.abs(p.out.z) < 1e-6);
  assert.equal(isHome({ tags: ['window', 'home'] }), false); assert.equal(isHome({ tags: ['building'] }), false);
});

test('a weathered home lights its own panes: no second set of rooms, and no uniform declared twice, or its program never links and only its shadow stands there', () => {
  assert.ok(worn.length >= 2 && worn.every((d) => d.make.args.shapes.some((s) => s.pattern === 'weathered')));
  for (const def of worn) {
    const g = draw(def); assert.equal(marked(g).length, 0, def.name);
    for (const m of meshes(g)) {
      const { vertexShader, fragmentShader, uniforms } = THREE.ShaderLib.standard, sh = { vertexShader, fragmentShader, uniforms: { ...THREE.UniformsUtils.clone(uniforms), uEdenNight: { value: new THREE.Vector4() }, uEdenWindows: { value: new THREE.Vector4() } } };
      (m.material as THREE.Material).onBeforeCompile(sh as never, {} as never);
      assert.ok(sh.fragmentShader.split('uniform vec4 uEdenWindows;').length <= 2, `${def.name} ${m.name}`);
    }
  }
});
