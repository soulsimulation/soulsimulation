// #8120: what the card alone holds is given up once the card has it, and made again, the same to the byte, for whoever asks.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { setFlagsFromString } from 'node:v8';
import { runInNewContext } from 'node:vm';
import * as THREE from 'three';
import { GENERATORS } from '@souls/generators';
import { CORE_KIT, WorldModel, type Entity } from '@souls/world-compiler';
import { meshFor, type MeshCtx } from './registry.ts';
import { MaterialLib } from './materials.ts';
import { capSharedGeometries } from './building-kit.ts';
import { keepFewBuildings } from './building.mesh.ts';
import { cardAlone, cardAloneStats, giveUp } from './card-alone.ts';
import { WorldVisibilityInstances } from '../drawing/WorldVisibilityInstances.ts';

type Holder = { array: THREE.TypedArray; onUploadCallback(): void };
const holders = (o: THREE.Object3D) => { const out = new Map<string, Holder>(); o.traverse((c) => { const g = (c as THREE.Mesh).geometry; if (!g) return; for (const [k, a] of [...Object.entries(g.attributes), ['index', g.index] as const]) if (a) out.set(`${c.parent?.name}/${c.name}/${k}`, ((a as unknown as { data?: Holder }).data ?? a) as unknown as Holder); }); return out; };
const kept = (h: Holder) => !Object.getOwnPropertyDescriptor(h, 'array')!.get;
const bytes = (a: THREE.TypedArray) => `${a.constructor.name} ${Buffer.from(a.buffer, a.byteOffset, a.byteLength).toString('base64')}`;
const upload = (o: THREE.Object3D) => { for (const h of holders(o).values()) { void h.array; h.onUploadCallback(); } };   // what three does with an attribute it has no buffer for
const world = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'card' }); for (const d of CORE_KIT) world.defineDef(d, 'core', 0);
function house(def: ReturnType<typeof world.allDefs>[number], own = {}) {
  const params = Object.fromEntries(Object.entries({ ...GENERATORS['building/1']!.params, ...def.params }).filter(([, f]) => f.default !== undefined).map(([k, f]) => [k, f.default])); Object.assign(params, own);
  return meshFor(def)!.build({ def, entity: { id: 'h', def: def.ref, state: {} } as unknown as Entity, params, args: (def.make as { args?: object }).args ?? {}, materials: new MaterialLib(), model: world, baked: undefined } as unknown as MeshCtx)! as THREE.Object3D;
}
const houses = [...new Set(world.allDefs())].filter((d) => d.make.kind === 'gen' && d.make.gen === 'building/1');

test('a computer keeps every number of a house', () => {
  const o = house(houses[0]!, { trim: '#123457' }); upload(o); assert.ok([...holders(o).values()].every(kept)); assert.equal(cardAloneStats.holders, 0);
});
test('on a phone in a very large world every library house gives up its normals, colours and shadow shape, never its corners, and has them back to the byte, twice', () => {
  keepFewBuildings(true); capSharedGeometries(0); house(houses[0]!, { trim: '#123458' });   // from here on none is shared with a house made before
  try {
    for (const def of houses) {
      const o = house(def), all = holders(o), before = new Map([...all].map(([k, h]) => [k, bytes(h.array)]));
      upload(o);
      const gone = [...all].filter(([, h]) => !kept(h)).map(([k]) => k);
      assert.deepEqual(gone, [...all.keys()].filter((k) => /shadow-proxy\/|\/(normal|color)$/.test(k) && !/decal/.test(k)), def.ref);
      for (const round of [1, 2]) {   // a lost card takes everything anew: three reads each array, and says when it has it
        for (const [k, h] of all) assert.equal(bytes(h.array), before.get(k), `${def.ref} ${k} ${round}`);
        assert.ok([...all.values()].every(kept)); for (const h of all.values()) h.onUploadCallback(); assert.equal([...all.values()].filter((h) => !kept(h)).length, gone.length);
      }
    }
  } finally { keepFewBuildings(false); capSharedGeometries(); }
});
test('numbers written by somebody else are kept, until the card has them too', () => {
  cardAlone(true); const a = new THREE.BufferAttribute(new Float32Array([1, 2, 3]), 3); giveUp(a, () => new Float32Array([1, 2, 3])); cardAlone(false);
  a.onUploadCallback(); assert.ok(!kept(a as unknown as Holder)); assert.equal(a.count, 1); a.setX(0, 9); assert.deepEqual([...a.array], [9, 2, 3]);
});
test('a ray of the camera or the pointer meets a house as before, and brings nothing back from the card', () => {
  const rays = (o: THREE.Object3D) => {
    o.updateMatrixWorld(true); const v = new WorldVisibilityInstances(), out: unknown[] = [], b = new THREE.Box3().setFromObject(o), c = b.getCenter(new THREE.Vector3()), far = b.getSize(new THREE.Vector3()).length();
    for (let i = 0; i < 24; i++) { const from = c.clone().add(new THREE.Vector3(Math.cos(i), .2 + (i % 5) / 6, Math.sin(i)).multiplyScalar(far)), ray = new THREE.Raycaster(from, c.clone().sub(from).normalize()); o.traverse((m) => { if (!(m as THREE.Mesh).isMesh) return; const hits: THREE.Intersection[] = []; v.intersect(m, ray, hits); for (const h of hits) out.push([m.name, h.distance, h.point.toArray(), h.faceIndex, h.face!.normal.toArray()]); }); }
    return out;
  };
  const def = houses[0]!; keepFewBuildings(true); capSharedGeometries(0); house(def, { trim: '#12345b' });
  try { const o = house(def, { trim: '#12345c' }), all = rays(o); assert.ok(all.length > 24); upload(o); const { holders: held, again } = cardAloneStats; assert.ok(held > 0); assert.deepEqual(rays(o), all); assert.deepEqual([cardAloneStats.holders, cardAloneStats.again], [held, again]); }
  finally { keepFewBuildings(false); capSharedGeometries(); }
});
test('what is given up dies: nothing in the page holds on to it', async () => {
  const gc = (() => { setFlagsFromString('--expose-gc'); return runInNewContext('gc') as () => void; })();
  keepFewBuildings(true); capSharedGeometries(0); house(houses[0]!, { trim: '#12345e' });
  try {
    const standing: THREE.Object3D[] = [], refs: [string, WeakRef<object>][] = [];
    (() => { for (const def of houses.slice(0, 30)) { const o = house(def); standing.push(o); const all = holders(o), arrays = [...all].map(([k, h]) => [k, h, new WeakRef(h.array.buffer as object)] as const); upload(o); for (const [k, h, r] of arrays) if (!kept(h)) refs.push([`${def.ref} ${k}`, r]); } })();
    for (let i = 0; i < 4; i++) { await new Promise((r) => setTimeout(r, 60)); gc(); }
    assert.ok(refs.length > 200, `${refs.length}`); assert.deepEqual(refs.filter(([, r]) => r.deref()).map(([k]) => k), []); assert.equal(standing.length, 30);
  } finally { keepFewBuildings(false); capSharedGeometries(); }
});
