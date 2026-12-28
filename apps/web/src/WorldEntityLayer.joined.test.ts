// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/WorldEntityLayer.joined.test.ts
// Things whose pictures show where they meet (two ways and the corner between them): when one is moved, comes, goes or gets
// another width, those that met it and those that meet it now are drawn again, and nothing else is.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import * as THREE from 'three';
import { registerHooks } from 'node:module';
import { WorldModel, coreLibrary, type Entity } from '@souls/world-compiler';

type Inner = { model: WorldModel; seq: number; drawn: Map<string, { obj: THREE.Object3D }>; draw(e: Entity, ...a: unknown[]): void };
type XZ = [number, number];
const way = (id: string, path: XZ[], params: object = {}, more: object = {}): Entity => ({ id, def: 'core/footpath@1', name: id, in: { parent: 'world' }, p: [0, 0, 0], r: 0, state: {}, by: 'god', born: 0, v: 1, shape: { path }, params: { width: 3, ...params }, ...more }) as never;
const straight = way('long', [[0, -60], [0, 60]], { width: 5 }), bent = way('long', [[0, -60], [0, -40], [30, -20], [30, 60]], { width: 5 });
const ends = way('ends', [[-40, 10], [0, 10]]), later = way('later', [[70, 30], [30, 30]]), away = way('away', [[-60, -50], [-60, 50]]);

async function page(ways: Entity[]) {
  (globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');
  const index = new URL('./gen-mesh/index.ts', import.meta.url).href;
  const hook = registerHooks({ load(url, ctx, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, ctx); } });
  const { WorldEntityLayer } = await import('./WorldEntityLayer.ts').finally(() => hook.deregister()); await import('./gen-mesh/roads.mesh.ts');
  const model = new WorldModel({ constants: { ground: 'land', extent: 350 }, seed: 'joined' }); model.library = coreLibrary(); for (const e of ways) model.insert(e);
  const layer = new WorldEntityLayer((p) => p), self = layer as unknown as Inner; Object.assign(self, { model, seq: 1, signal: new AbortController().signal }); layer.active = true;
  for (const e of ways) self.draw(e, false);
  const drew: string[] = [], draw = self.draw; self.draw = function (e, ...a) { drew.push(e.id); return draw.call(this, e, ...a); };
  let now = 1000, seq = 1;
  const picture = (n = 1) => { while (n--) layer.update(0.016, now += 16); };
  const say = (upserts: Entity[], removes: string[] = []) => { drew.length = 0; layer.applyEdge([{ type: 'edge', kind: 'world-diff', seq: ++seq, by: 'god', diff: { upserts, removes, defs: [], tiles: [] } }] as never); };
  /** What is drawn of a thing: every corner of its picture. */
  const look = (id: string) => { const h = createHash('sha1'); self.drawn.get(id)?.obj.traverse((o) => { const g = (o as THREE.Mesh).geometry; if (g) h.update(new Uint8Array((g.getAttribute('position').array as Float32Array).slice().buffer)); }); return h.digest('hex'); };
  return { layer, drew, say, picture, look };
}
/** The pictures of these ways on a page that opens with them. */
const fresh = async (ways: Entity[]) => { const p = await page(ways), out = new Map(ways.map((e) => [e.id, p.look(e.id)])); p.layer.dispose(); return out; };

test('a way is moved: the one it left and the one it now meets are as on a page that opens now, and no other is drawn', async () => {
  const p = await page([straight, ends, later, away]), was = p.look('ends'); p.say([bent]); p.picture(5);
  assert.deepEqual([...p.drew].sort(), ['ends', 'later', 'long']); const now = await fresh([bent, ends, later, away]);
  assert.notEqual(p.look('ends'), was, 'its end was drawn for the old line'); for (const id of ['long', 'ends', 'later', 'away']) assert.equal(p.look(id), now.get(id), id); p.layer.dispose();
});

test('a way comes, gets another width, and goes: what meets it follows each time', async () => {
  const p = await page([ends, away]), alone = p.look('ends');
  p.say([straight]); p.picture(3); assert.deepEqual(p.drew, ['long', 'ends']); assert.equal(p.look('ends'), (await fresh([straight, ends])).get('ends'));
  const wide = way('long', [[0, -60], [0, 60]], { width: 9 }); p.say([wide]); p.picture(3); assert.deepEqual(p.drew, ['long', 'ends']); assert.equal(p.look('ends'), (await fresh([wide, ends])).get('ends'));
  p.say([], ['long']); p.picture(60); assert.deepEqual(p.drew, ['ends']); assert.equal(p.look('ends'), alone); p.layer.dispose();
});

test('those that meet it are drawn one a picture, and none when only something else of it changes', async () => {
  const many = [10, 20, 30].map((z) => way(`e${z}`, [[-40, z], [0, z]])), p = await page([straight, ...many]);
  p.say([bent]); assert.deepEqual(p.drew, ['long']); for (const n of [2, 3, 4, 4]) { p.picture(); assert.equal(p.drew.length, n); }
  p.say([{ ...bent, state: { lit: true } } as Entity]); p.picture(3); assert.deepEqual(p.drew, ['long']); p.layer.dispose();
});
