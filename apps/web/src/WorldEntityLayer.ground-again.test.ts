// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/WorldEntityLayer.ground-again.test.ts
// Ground that cannot be drawn when it changes: the rest of the change is there at once, and the ground alone is tried again, as
// the page has it by then, in the present, a few times.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { registerHooks } from 'node:module';
import { WorldModel, coreLibrary } from '@souls/world-compiler';
import { TILE_M, TILE_N } from '@souls/ground';
import { groundBaseFor } from './gen-mesh/ground-palette.ts';
import { groundTime, type Heights } from './v2-engine/ground-time.ts';
import { GroundPast } from './v2-engine/ground-versions.ts';
import { fixTerrain } from './v2-engine/source/scene-offer.ts';

type Inner = { model: WorldModel; seq: number; fromStream: boolean; groundShown: Heights; groundMaker: { busy: boolean } | null; sectors: Map<string, THREE.Mesh>; drawn: Map<string, unknown>; horizon: THREE.Object3D | null; stats: { lastError: string | null };
  rebuildTerrain(tiles?: Set<string>): void; buildHorizon(): void; rebuildWater(): boolean; draw(e: { id: string }, ...a: unknown[]): void };
const flat = (half: number) => { const n = Math.ceil(half / TILE_M), out = new Map<string, Float32Array>(), h = new Float32Array(TILE_N * TILE_N); for (let z = -n; z < n; z++) for (let x = -n; x < n; x++) out.set(`${x},${z}`, h); return out; };
const thing = (id: string, x = 5) => ({ id, def: 'core/bench@1', name: id, in: { parent: 'world' }, p: [x, 0, 5], r: 0, state: {}, by: 'test', at: 1 });

async function layerOf(half = 120) {
  (globalThis as { location?: unknown }).location = new URL('http://offline.invalid/w/fixture');
  const index = new URL('./gen-mesh/index.ts', import.meta.url).href;
  const hook = registerHooks({ load(url, ctx, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, ctx); } });
  const { WorldEntityLayer } = await import('./WorldEntityLayer.ts').finally(() => hook.deregister());
  const model = new WorldModel({ constants: { ground: 'land', extent: half * 2 }, seed: 'ground-again' }), heights = flat(half); model.library = coreLibrary(); fixTerrain(model.terrain, heights); Object.assign(groundTime, { now: heights, past: null, named: null });
  const layer = new WorldEntityLayer((p) => p), self = layer as unknown as Inner; Object.assign(self, { model, seq: 1, fromStream: true, groundShown: heights }); layer.active = true;
  (layer as unknown as { reducedMotion(): boolean }).reducedMotion = () => true; layer.streamFrom(new THREE.Vector3(0, 10, 0)); self.rebuildTerrain(); self.buildHorizon();
  let now = 1000, seq = 1; const log: unknown[] = [];
  /** A change of the world, as the page takes it in. */
  const change = (diff: Record<string, unknown>, more: Record<string, unknown> = {}) => { log.push({ type: 'edge', kind: 'world-diff', seq: ++seq, by: 'engine', ...more, diff: { upserts: [], removes: [], defs: [], tiles: [], ...diff } }); layer.applyEdge(log as never); };
  const palette = (name: string, diff: Record<string, unknown> = {}, more = {}) => change({ world: { ground: { palette: name } }, ...diff }, more);
  /** `ms` of pictures. */
  const pass = (ms: number) => { for (const until = now + ms; now < until;) { now = Math.min(until, now + 50); layer.update(0.05, now); } };
  /** The next `times` redraws of a part of the ground fail; when each was asked for. */
  const fails = (part: 'rebuildTerrain' | 'buildHorizon' | 'rebuildWater', times: number) => { const real = self[part] as (...a: unknown[]) => unknown, at: number[] = []; (self as unknown as Record<string, unknown>)[part] = (...a: unknown[]) => { at.push(now); if (at.length <= times) throw new Error('a redraw that fails'); return real.apply(layer, a); }; return at; };
  /** The colour most of the level ground has, as the palette it is nearest to. */
  const wears = () => { const c = new THREE.Color(), seen = new Map<string, number>(); for (const m of self.sectors.values()) { const a = m.geometry.getAttribute('color'); for (let i = 0; i < a.count; i += 7) { const k = c.setRGB(a.getX(i), a.getY(i), a.getZ(i)).getHexString(); seen.set(k, (seen.get(k) ?? 0) + 1); } }
    const most = new THREE.Color(`#${[...seen].sort((a, b) => b[1] - a[1])[0][0]}`), far = (p: string) => { const b = new THREE.Color(groundBaseFor(p)); return Math.abs(most.r - b.r) + Math.abs(most.g - b.g) + Math.abs(most.b - b.b); }; return ['grass', 'desert', 'snow'].sort((a, b) => far(a) - far(b))[0]; };
  const high = (key = '0,0') => { const p = self.sectors.get(key)!.geometry.attributes.position; let y = -Infinity; for (let i = 0; i < p.count; i++) y = Math.max(y, p.getY(i)); return y; };
  /** Till the ground of this moment is shown (µs; null: the present). */
  const to = async (us: number | null) => { layer.pastThings({}, us === null ? undefined : 1e9); if (!self.groundMaker) groundTime.named ??= {} as never; const want = us === null ? groundTime.now : groundTime.past!.at(us); for (let i = 0; i < 4000; i++) { layer.followGround(us); if (self.groundMaker && !self.groundMaker.busy && self.groundShown === want) return; await new Promise((go) => setTimeout(go)); } assert.fail('the ground never came'); };
  pass(50); return { layer, self, heights, change, palette, pass, fails, wears, high, to };
}

test('a change with new ground and a thing taken away, the ground fails once: the thing is gone at once, what came with it is there, and the ground follows', async () => {
  const { layer, self, change, palette, pass, fails, wears } = await layerOf();
  change({ upserts: [thing('old')] }); assert.ok(self.drawn.has('old')); assert.equal(wears(), 'grass');
  const asked = fails('rebuildTerrain', 1), hills = self.horizon; palette('desert', { removes: ['old'], upserts: [thing('new', 9)] });
  assert.deepEqual([self.model.entities.has('old'), self.drawn.has('new'), asked.length, wears()], [false, true, 1, 'grass']); assert.notEqual(self.horizon, hills, 'the hills do not wait for the land'); assert.match(self.stats.lastError!, /^ground, land: /);
  pass(450); assert.equal(asked.length, 1); pass(100); assert.deepEqual([asked.length, wears()], [2, 'desert']); pass(20_000); assert.equal(asked.length, 2, 'once it is there nobody asks again'); layer.dispose();
});

test('tiles that were reshaped: the retry lays on them what lies there, and water and hills are drawn whatever the land does', async () => {
  const { layer, self, change, pass, fails } = await layerOf(), g = self.model.ground(), land = fails('rebuildTerrain', 1), water = fails('rebuildWater', 1); change({ upserts: [thing('stool')] });
  const laid: string[] = [], draw = self.draw; self.draw = function (e, ...a) { laid.push(e.id); return draw.call(this, e, ...a); };
  change({ tiles: ['0,0'] }, { ground: { ...g, waters: [{ id: 'pond', area: [[-20, -20], [-10, -20], [-10, -10]], level: 1 }] } });
  const ponds = () => (self as unknown as { waterGroup: THREE.Group }).waterGroup.children.length; assert.deepEqual([land.length, water.length, ponds(), laid], [1, 1, 0, []]);
  pass(600); assert.deepEqual([land.length, water.length, ponds(), laid], [2, 2, 1, ['stool']]); layer.dispose();
});

test('a newer ground in between wins, drawn or not', async () => {
  const { layer, palette, pass, fails, wears } = await layerOf(), asked = fails('rebuildTerrain', 1);
  palette('desert'); pass(200); palette('snow'); assert.deepEqual([asked.length, wears()], [2, 'snow']); pass(20_000); assert.deepEqual([asked.length, wears()], [2, 'snow'], 'nothing is left of the older one'); layer.dispose();
  const two = await layerOf(), tries = two.fails('rebuildTerrain', 2); two.palette('desert'); two.pass(200); two.palette('snow'); assert.equal(two.wears(), 'grass'); two.pass(600); assert.deepEqual([tries.length, two.wears()], [3, 'snow']); two.layer.dispose();
});

test('looking back gets no retry meant for today; back in the present it comes', async () => {
  const { layer, self, heights, palette, pass, fails, wears, high, to } = await layerOf(500), all = [...heights.keys()], hill = new Map([...heights].map(([k, v]) => [k, new Float32Array(v.length).fill(9)]));   // so much that it is not there in one picture
  groundTime.now = hill; await to(null); assert.equal(high(), 9); const past = groundTime.past = new GroundPast(); past.window(0, 100, [{ at: 0, span: { base: heights, steps: [{ at: 50, tiles: all.map((k) => [k, hill.get(k)!] as [string, Float32Array]) }] } }]);
  const asked = fails('rebuildTerrain', 1); palette('desert'); await to(10); assert.equal(high(), 0); const shown = self.sectors.get('-1,-1');
  pass(20_000); assert.deepEqual([asked.length, high(), self.sectors.get('-1,-1') === shown], [1, 0, true], 'the past is left as it is');
  // on the way back the ground of then is still shown: not yet
  layer.pastThings({}); layer.followGround(null); assert.notEqual(self.groundShown, groundTime.now); pass(1000); assert.equal(asked.length, 1);
  await to(null); assert.equal(high(), 9); pass(100); assert.deepEqual([asked.length, wears(), high()], [2, 'desert', 9]); layer.dispose();
});

test('ground that fails while the page looks back is not tried on the past, and in the present it is the present\'s', async () => {
  const { layer, heights, palette, pass, fails, wears, high, to } = await layerOf(), hill = new Map([...heights].map(([k, v]) => [k, k === '0,0' ? new Float32Array(v.length).fill(9) : v]));
  groundTime.now = hill; await to(null); const past = groundTime.past = new GroundPast(); past.window(0, 100, [{ at: 0, span: { base: heights, steps: [{ at: 50, tiles: [['0,0', hill.get('0,0')!]] }] } }]); await to(10); assert.equal(high(), 0);
  const asked = fails('rebuildTerrain', 1); palette('snow', {}, { at: 1 }); assert.equal(asked.length, 1, 'a change the past was worked out with'); pass(20_000); assert.deepEqual([asked.length, high()], [1, 0]);
  await to(null); pass(100); assert.deepEqual([asked.length, wears(), high()], [2, 'snow', 9]); layer.dispose();
});

test('a lasting error: longer and longer between, an end with one line, nothing a picture after it, and a new ground is tried anew', async () => {
  const { layer, palette, pass, fails, wears } = await layerOf(), lines: string[] = [], warn = console.warn; console.warn = (m: string) => { lines.push(m); };
  try {
    const asked = fails('rebuildTerrain', 5); palette('desert'); pass(120_000);
    assert.deepEqual(asked.map((t) => t - asked[0]), [0, 500, 1500, 3500, 7500]); assert.equal(lines.length, 1); assert.match(lines[0], /^the ground could not be drawn, .*a redraw that fails/);
    palette('snow'); assert.deepEqual([asked.length, wears()], [6, 'snow']); pass(20_000); assert.deepEqual([asked.length, lines.length], [6, 1]);
  } finally { console.warn = warn; }
  layer.dispose();
});

test('one thing that cannot be laid on new ground keeps neither the ground nor the other things from it', async () => {
  const { layer, self, change, pass, fails } = await layerOf(); change({ upserts: [thing('bad'), thing('good', 9)] });
  const land = fails('rebuildTerrain', 0), laid: string[] = [], draw = self.draw; let broken = true; self.draw = function (e, ...a) { if (e.id === 'bad' && broken) throw new Error('no picture'); laid.push(e.id); return draw.call(this, e, ...a); };
  change({ tiles: ['0,0'] }, { ground: { ...self.model.ground() } }); assert.deepEqual([land.length, laid], [1, ['good']]); broken = false; pass(600); assert.deepEqual([land.length, laid], [1, ['good', 'bad']], 'it alone is tried again'); layer.dispose();
});
