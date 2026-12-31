// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/world/WorldEntityLayer.ground-again.test.ts
// Ground that cannot be drawn when it changes: the rest of the change is there at once, and the ground alone is tried again, as
// the page has it by then, in the present, a few times.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { registerHooks } from 'node:module';
import { WorldModel, coreLibrary } from '@souls/world-compiler';
import { TILE_M, TILE_N, Terrain } from '@souls/ground';
import { groundBaseFor } from '../gen-mesh/ground-palette.ts';
import { OWN_GROUND } from '../gen-mesh/own-ground-shader.ts';
import { groundTime, type Heights } from '../v2-engine/ground-time.ts';
import { GroundPast } from '../v2-engine/ground-versions.ts';
import { fixTerrain } from '../v2-engine/source/scene-offer.ts';

type Inner = { model: WorldModel; seq: number; fromStream: boolean; groundShown: Heights; groundMaker: { busy: boolean } | null; sectors: Map<string, THREE.Mesh>; drawn: Map<string, unknown>; horizon: THREE.Object3D | null; stats: { lastError: string | null };
  rebuildTerrain(tiles?: Set<string>): void; buildHorizon(): void; rebuildWater(): boolean; draw(e: { id: string }, ...a: unknown[]): void };
const flat = (half: number) => { const n = Math.ceil(half / TILE_M), out = new Map<string, Float32Array>(), h = new Float32Array(TILE_N * TILE_N); for (let z = -n; z < n; z++) for (let x = -n; x < n; x++) out.set(`${x},${z}`, h); return out; };
const thing = (id: string, x = 5) => ({ id, def: 'core/bench@1', name: id, in: { parent: 'world' }, p: [x, 0, 5], r: 0, state: {}, by: 'test', at: 1 });

async function layerOf(half = 120, started = '') {
  (globalThis as { location?: unknown }).location = new URL('http://offline.invalid/w/fixture');
  const index = new URL('../gen-mesh/index.ts', import.meta.url).href;
  const hook = registerHooks({ load(url, ctx, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, ctx); } });
  const { WorldEntityLayer, loadFarGround } = await import('./WorldEntityLayer.ts').finally(() => hook.deregister()); if (half > 1000) await loadFarGround();
  const model = new WorldModel({ constants: { ground: 'land', extent: half * 2 }, seed: 'ground-again', ...(started ? { state: { ground: { palette: started } } as never } : {}) }), heights = flat(half); model.library = coreLibrary(); fixTerrain(model.terrain, heights); Object.assign(groundTime, { now: heights, past: null, named: null });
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

/** A world whose whole ground is raised, a picture at a time, and what is drawn meanwhile. */
async function raising(half = 500, started = '', bumps = 0) {
  const on = await layerOf(half, started), { layer, self, heights } = on, uneven = new Float32Array(TILE_N * TILE_N).map((_, v) => 9 + bumps * Math.sin(v * 0.7)), hill = new Map([...heights.keys()].map((k) => [k, uneven])); await on.to(null);
  const host = self as unknown as { squareSteps(...a: unknown[]): Generator }, real = host.squareSteps, shapes: string[] = []; host.squareSteps = function (key, ...a) { shapes.push(key as string); return real.call(this, key, ...a); };
  groundTime.now = hill;
  const picture = async (one = false) => { const real = performance.now; let t = real.call(performance); if (one) performance.now = () => (t += 5); try { layer.followGround(null); } finally { performance.now = real; } await new Promise((go) => setTimeout(go)); };   // `one`: one step of the work
  /** Every colour of every square, and of its edge, and where a place has its own. */
  const colours = () => new Map([...self.sectors].map(([k, m]) => [k, [m, ...m.children as THREE.Mesh[]].map((o) => ({ c: [...o.geometry.getAttribute('color').array, ...o.geometry.getAttribute(OWN_GROUND)?.array ?? []], of: o.material }))]));
  /** What is drawn is what a page that is opened now draws, to the last corner. */
  const asNew = (say: string) => { const was = colours(); self.rebuildTerrain(); const now = colours(); assert.equal(was.size, now.size);
    for (const [k, parts] of now) { assert.equal(was.get(k)!.length, parts.length, `${say}, ${k}: its edge`); parts.forEach(({ c, of }, i) => { const had = was.get(k)![i]; assert.equal(had.of, of, `${say}, ${k}: its material`); let off = 0; for (let v = 0; v < c.length; v++) off = Math.max(off, Math.abs(c[v] - had.c[v])); assert.ok(had.c.length === c.length && off < 1e-6, `${say}, ${k}: ${off} off`); }); } };
  return { ...on, hill, shapes, picture, asNew };
}

test('the ground gets another colour while its shape is still being made: every square has it, no picture shows two, and no shape is made twice', async () => {
  for (const at of [1, 2, 3, 5, 8, 12]) {
    const { layer, self, palette, hill, shapes, picture, asNew, high } = await raising(); for (let i = 0; i < at; i++) await picture();
    assert.ok(self.groundMaker!.busy && self.groundShown !== hill, 'on its way'); palette('desert'); let n = 0;
    for (; self.groundMaker!.busy; n++) { assert.deepEqual([...new Set([...self.sectors.values()].map((m) => m.userData.palette))], ['desert']); await picture(); assert.ok(n < 4000); }
    assert.deepEqual([self.sectors.size, high(), shapes.length, new Set(shapes).size], [16, 9, 16, 16]); asNew(`after ${at} pictures`); layer.dispose();
  }
});

test('a lawn that cannot be drawn in the new colours keeps nothing else from them, and is tried again by itself', async () => {
  const { layer, self, change, palette, pass, wears } = await layerOf(); change({ upserts: [thing('lawn'), thing('other', 9)] });
  const model = self.model as unknown as { resolvedDef(id: string): Record<string, unknown> }, real = model.resolvedDef, draw = self.draw, drawn: string[] = []; let broken = true;
  self.draw = (e) => { if (e.id === 'lawn' && broken) throw new Error('no picture'); drawn.push(e.id); }; model.resolvedDef = function (id) { return { ...real.call(this, id), make: { kind: 'gen', gen: 'lawn/1' } }; };
  palette('desert', { removes: ['other'], upserts: [thing('new', 12)] }); model.resolvedDef = real; assert.deepEqual([wears(), self.model.entities.has('other'), drawn.includes('new'), drawn.includes('lawn')], ['desert', false, true, false]);
  broken = false; pass(600); assert.ok(drawn.includes('lawn')); self.draw = draw; layer.dispose();
});

test('two colours one after the other: the last wins', async () => {
  const { layer, self, palette, shapes, picture, asNew } = await raising(); await picture(); await picture(); palette('desert'); await picture(); await picture(); palette('snow'); while (self.groundMaker!.busy) await picture();
  assert.equal(shapes.length, 16); asNew('the second'); assert.ok([...self.sectors.values()].every((m) => m.userData.palette === 'snow')); layer.dispose();
});

test('to the meadow and away from it: the square takes the other material too', async () => {
  const place = (of: string) => `${of}~~~~~221913.2a1f18.4a413b.221913@-20,-20 30,-20 30,40 -20,40`;   // one place in it with colours of its own
  for (const [from, to] of [['meadow', 'desert'], ['desert', 'meadow'], ['meadow', place('meadow')], [place('meadow'), 'meadow'], [place('meadow'), 'desert'], ['desert', place('meadow')], ['desert', place('desert')]]) { const { layer, self, palette, picture, asNew } = await raising(500, from.split('~')[0]); if (from.includes('~')) palette(from); for (let i = 0; i < 4; i++) await picture(); assert.ok(self.groundMaker!.busy); palette(to); while (self.groundMaker!.busy) await picture(); asNew(`${from} to ${to}`); layer.dispose(); }
});

test('a large world: the far form and the edges of the squares near by have the new colour as well', async () => {
  for (const at of [1, 60]) { // the far form is on its way; and squares near by are made
    const { layer, self, palette, picture, asNew } = await raising(1500, '', 2), host = self as unknown as { recolour(...a: unknown[]): Generator }, real = host.recolour; let again = 0; host.recolour = function (...a) { again++; return real.apply(this, a); };
    const far = () => [...(self as unknown as { far: { mesh: THREE.Mesh } }).far.mesh.geometry.getAttribute('color').array];
    for (let i = 0; i < at; i++) await picture(true); assert.ok(self.groundMaker!.busy); palette('desert'); while (self.groundMaker!.busy) await picture();
    const was = far(); assert.ok([...self.sectors.values()].some((m) => m.children.length), 'squares with an edge'); assert.equal(again > 0, at === 60, `${again} squares coloured again`); asNew(`after ${at} pictures`); const now = far(); assert.ok(now.every((v, i) => Math.abs(v - was[i]) < 1e-6), `the far form, after ${at} pictures`); layer.dispose();
  }
});

test('a worker that answers late for the colours of before changes nothing any more, near or far', async () => {
  const { mottleColors } = await import('../gen-mesh/playa-mottle.ts'), had = (globalThis as { Worker?: unknown }).Worker, open: (() => void)[] = [];
  (globalThis as { Worker?: unknown }).Worker = class { onmessage?: (e: unknown) => void; terminate() {} postMessage({ id, rgb, xz, idx, base, palette }: { id: number; rgb: Float64Array; xz: Float64Array; idx: Uint32Array; base: Float32Array; palette?: string }) { open.push(() => { mottleColors(rgb, xz, base, idx, palette); this.onmessage?.({ data: { id, out: base } }); }); } };
  const answer = () => { const n = open.length; for (const go of open.splice(0)) go(); return n; };
  try {
    for (const half of [500, 1500]) {
      const { layer, self, palette, picture } = await raising(half, 'clay'), far = () => [...(self as unknown as { far: { mesh: THREE.Mesh } | null }).far?.mesh.geometry.getAttribute('color').array ?? []]; for (let i = 0; i < 6; i++) await picture();
      assert.ok(self.groundMaker!.busy); palette('desert'); while (self.groundMaker!.busy) await picture();
      const of = () => [...self.sectors.values()].map((m) => [...m.geometry.getAttribute('color').array]).concat([far()]), before = of(); assert.ok(answer() > 0, 'it had been asked');
      assert.equal(of().reduce((n, list, i) => n + list.filter((v, j) => v !== before[i][j]).length, 0), 0, 'colours that changed');   // a number: the difference of two long lists, written out, takes gigabytes layer.dispose();
    }
  } finally { (globalThis as { Worker?: unknown }).Worker = had; }
});

test('a large world whose land cannot be drawn: tiles that keep coming do not make it try sooner, nor all of it for a few', async () => {
  type Large = { landChanged: Set<string>; groundLeft: { n: number; tiles: Set<string> } | null; streamEyeSet: boolean };
  const start = async (whole: boolean) => { const on = await layerOf(1500), S = on.layer as unknown as Large, asked: string[] = [], host = on.self as unknown as Record<string, unknown>, real = on.self.rebuildTerrain as (...a: unknown[]) => unknown; let good = false;
    host.rebuildTerrain = (...a: unknown[]) => { asked.push(a[0] ? [...a[0] as Set<string>].join(' ') : 'whole'); if (!good) throw new Error('no room'); return real.apply(on.layer, a); };
    on.pass(200); if (whole) on.palette('desert'); else { S.landChanged.add('0,1'); on.pass(50); }
    return { ...on, S, asked, tile: (k: string) => { S.landChanged.add(k); on.pass(100); }, mend: () => { good = true; } }; };
  const few = await start(false); for (let i = 0; i < 20; i++) few.tile(`${i % 5},1`);
  assert.deepEqual(few.asked, ['0,1', '0,1 1,1 2,1 3,1 4,1', '0,1 1,1 2,1 3,1 4,1'], 'at 0, 0.5 and 1.5 s'); few.mend(); few.pass(2000); assert.deepEqual([few.asked.length, few.S.groundLeft], [4, null]); few.tile('2,1'); assert.deepEqual(few.asked.slice(4), ['2,1']); few.layer.dispose();
  const all = await start(true), warn = console.warn; console.warn = () => {}; for (let i = 0; i < 100; i++) all.tile(`${i % 5},1`); console.warn = warn;
  assert.equal(all.asked.filter((a) => a === 'whole').length, 5, 'in 10 s'); assert.ok(all.asked.slice(5).every((a) => /^\d,1$/.test(a)), 'then its own tile alone'); all.mend(); all.tile('3,1'); assert.equal(all.asked.at(-1), '3,1'); all.palette('snow'); assert.deepEqual([all.asked.at(-1), all.S.groundLeft], ['whole', null]); all.layer.dispose();
});

test('a hundred redraws that fail at their end: as much ground is held as after one', async () => {
  const { setFlagsFromString } = await import('node:v8'), { runInNewContext } = await import('node:vm'); setFlagsFromString('--expose-gc'); const gc = runInNewContext('gc') as () => void;
  const { layer, self, palette, pass } = await layerOf(250), host = self as unknown as Record<string, unknown> & { terrainGroup: THREE.Group }, real = self.rebuildTerrain as (...a: unknown[]) => unknown, warn = console.warn; let tries = 0, bad = true;
  host.rebuildTerrain = (...a: unknown[]) => { tries++; real.apply(layer, a); if (bad) throw new Error('at its end'); };
  const held = async () => { await new Promise((go) => setTimeout(go)); gc(); gc(); return process.memoryUsage().arrayBuffers / 1e6; }, one = [...self.sectors.values()].reduce((n, m) => n + Object.values(m.geometry.attributes).reduce((s, a) => s + a.array.byteLength, 0), 0) / 1e6;
  console.warn = () => {}; try { palette('snow'); const before = await held(); for (let i = 0; i < 25; i++) { palette(i % 2 ? 'snow' : 'desert'); pass(8000); } const after = await held();
    assert.equal(tries, 1 + 25 * 5); assert.equal(host.terrainGroup.children.length, self.sectors.size); assert.ok(after - before < one, `${before.toFixed(1)} MB, then ${after.toFixed(1)}; the ground is ${one.toFixed(1)}`); console.log(`MEM ${tries} tries: ${before.toFixed(1)} -> ${after.toFixed(1)} MB, ground ${one.toFixed(1)} MB`); } finally { console.warn = warn; }
  bad = false; palette('grass'); pass(9000); assert.equal(tries, 127); layer.dispose();
});

test('new colours while a hill comes up softly: the hill is as high as the heights say', async (t) => {
  let ms = 1000; t.mock.method(performance, 'now', () => ms); const { layer, self, heights, palette, to, wears } = await layerOf(100); await to(null); (layer as unknown as { reducedMotion(): boolean }).reducedMotion = () => false;
  const drawn = () => { const p = self.sectors.get('0,0')!.geometry.attributes.position; for (let i = 0; i < p.count; i++) if (p.getX(i) === 30 && p.getZ(i) === 30) return p.getY(i); return NaN; };
  const hill = groundTime.now = new Map(heights).set('0,0', new Float32Array(TILE_N * TILE_N).fill(9)); for (let i = 0; self.groundShown !== hill; i++) { layer.followGround(null); assert.ok(i < 4000); }
  for (let i = 0; i < 15; i++) { ms += 16; layer.followGround(null); } const mid = drawn(); assert.ok(mid > 1 && mid < 8, `on its way up: ${mid}`);
  palette('desert'); for (let i = 0; i < 60; i++) { ms += 16; layer.followGround(null); }
  assert.deepEqual([self.groundMaker!.busy, drawn(), self.model.terrain.sample(30, 30), wears()], [false, 9, 9, 'desert']); layer.dispose();
});

test('a large world grows and its new far form fails half way: the next try makes it whole', async () => {
  const { layer, self, pass } = await layerOf(1500), { FarGround } = await import('../ground/FarGround.ts'), real = FarGround.prototype.lay, host = self as unknown as { far: { mesh: THREE.Mesh } | null; layGround(what: object): void; dropFar(): void; groundLeft: unknown }; let tries = 0;
  (self.model.constants as { extent: number }).extent = 3200; self.model.terrain = new Terrain({ ...self.model.ground(), extent: [-1600, -1600, 1600, 1600] }); fixTerrain(self.model.terrain, new Map([...flat(1600)].map(([k, h]) => [k, h.slice().fill(4)])));
  const places = () => ['position', 'color'].map((k) => [...host.far!.mesh.geometry.getAttribute(k).array]);
  try {
    FarGround.prototype.lay = function* (...a) { let n = 0; tries++; for (const _ of real.apply(this, a)) { if (tries === 1 && ++n === 8) throw new Error('no room'); yield; } };
    host.layGround({ land: true, tiles: new Set(['0,0']) }); assert.ok(host.groundLeft); pass(600); assert.deepEqual([tries >= 2, host.groundLeft], [true, null]);
  } finally { FarGround.prototype.lay = real; }
  const was = places(); host.dropFar(); self.rebuildTerrain(); const now = places(); assert.deepEqual(was.map((l) => l.length), now.map((l) => l.length)); assert.equal(now.reduce((n, l, i) => n + l.filter((v, j) => Math.abs(v - was[i][j]) > 1e-6).length, 0), 0, 'numbers unlike a new one'); layer.dispose();
});
