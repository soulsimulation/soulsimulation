// Trial, never merged. node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/rd-land.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { registerHooks } from 'node:module';
import { WorldModel, coreLibrary } from '@souls/world-compiler';
import { TILE_M, TILE_N, Terrain } from '@souls/ground';
import { landOfTiles, landIn } from './ground-size.ts';
import { groundTime, type Heights } from './v2-engine/ground-time.ts';
import { GroundPast } from './v2-engine/ground-versions.ts';
import { fixTerrain } from './v2-engine/source/scene-offer.ts';
import { SheetGround } from './v2-engine/source/sheet-ground.ts';
import { NO_GROUND } from './v2-engine/source/far-ground.ts';
type Any = any;
const tile = (y: number) => new Float32Array(TILE_N * TILE_N).fill(y), zero = tile(0);
const land = (x0: number, z0: number, x1: number, z1: number, y = zero, base: Heights = new Map()) => { const m = new Map(base); for (let z = z0; z < z1; z++) for (let x = x0; x < x1; x++) m.set(`${x},${z}`, y); return m; };
const rows = (h: Heights) => [...h].map(([k, v]) => { const b = new Int32Array(v.length); for (let i = 0; i < v.length; i++) b[i] = Math.round(v[i] * 1000); return [...k.split(',').map(Number), new Uint8Array(b.buffer), new Uint8Array(0)]; });
let Layer: Any;
async function layerOf(heights: Heights, bounds: number[] | null = null, live = true) {
  (globalThis as Any).location = new URL('http://offline.invalid/w/fixture'); const index = new URL('./gen-mesh/index.ts', import.meta.url).href;
  if (!Layer) { const hook = registerHooks({ load(url, ctx, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, ctx); } }); Layer = await import('./WorldEntityLayer.ts').finally(() => hook.deregister()); await Layer.loadFarGround(); }
  const extent = landOfTiles(heights.keys(), bounds)!, model: Any = new WorldModel({ constants: { ground: 'land', extent: 600 }, seed: 'rd' } as Any); model.library = coreLibrary(); model.terrain = new Terrain({ ...model.ground(), extent } as Any); model.constants.extent = Math.max(extent[2] - extent[0], extent[3] - extent[1]); fixTerrain(model.terrain, heights);
  if (live) Object.assign(groundTime, { now: heights, named: null, bounds, sheets: undefined, box: null, past: null });
  const layer: Any = new Layer.WorldEntityLayer((p: string) => p); Object.assign(layer, { model, seq: 1, fromStream: true, groundShown: heights }); layer.active = true; layer.streamFrom(new THREE.Vector3(0, 10, 0)); layer.rebuildTerrain(); layer.buildHorizon();
  let now = 1000; const frame = (us: number | null = null, x = 0) => { now += 16; layer.followGround(us); layer.streamFrom(new THREE.Vector3(x, 10, 0)); layer.update(0.016, now); };
  const run = async (n = 400, us: number | null = null) => { for (let i = 0; i < n; i++) { frame(us); if (i % 4 === 0) await new Promise((r) => setTimeout(r)); if (i > 60 && !layer.groundMaker?.busy && !layer.groundWork && !groundTime.named) break; } };
  return { layer, model, frame, run };
}
/** What is drawn of the ground: each square's highest corners a tile, and the simple ground's grid. */
const seen = (layer: Any) => { const out: Record<string, string> = {}; for (const [k, m] of layer.sectors) { const p = m.geometry.attributes.position; let y = -Infinity, x0 = Infinity, x1 = -Infinity, z0 = Infinity, z1 = -Infinity; for (let i = 0; i < p.count; i++) { y = Math.max(y, p.getY(i)); x0 = Math.min(x0, p.getX(i)); x1 = Math.max(x1, p.getX(i)); z0 = Math.min(z0, p.getZ(i)); z1 = Math.max(z1, p.getZ(i)); } out[k] = [y, x0, z0, x1, z1].map((v) => v.toFixed(1)).join(); }
  const h = layer.horizon?.geometry; let hz = null; if (h) { h.computeBoundingBox(); const b = h.boundingBox; hz = [b.min.x, b.min.z, b.max.x, b.max.z].map(Math.round).join(); } let holes = null; const f = layer.far; if (f) { const L = layer.groundExtent(); holes = 0; for (let j = 0; j < f.gh; j++) for (let i = 0; i < f.gw; i++) { const x = f.blocks.x * 256 + i * 32, z = f.blocks.z * 256 + j * 32; if (x >= L[0] && x <= L[2] && z >= L[1] && z <= L[3] && Number.isNaN(f.grid[j * f.gw + i])) holes++; } }
  return { bounds: String(layer.groundExtent()), extent: layer.worldExtent(), horizon: hz, squares: Object.keys(out).length, out, holes }; };
const beside = (what: string, a: Any, b: Any) => { const d = Object.keys({ ...a.out, ...b.out }).filter((k) => a.out[k] !== b.out[k]); const same = a.bounds === b.bounds && a.extent === b.extent && a.horizon === b.horizon && a.holes === b.holes && (a.holes !== null || !d.length); console.log(same ? 'SAME ' : 'OTHER', what, JSON.stringify({ open: { ...a, out: undefined }, fresh: { ...b, out: undefined }, squares: d.slice(0, 5).map((k) => [k, a.out[k], b.out[k]]) })); return same; };
const wrong: string[] = []; const check = (what: string, a: Any, b: Any) => { if (!beside(what, a, b)) wrong.push(what); };

test('U1 bounds that change inside the same tiles', async () => {
  const h = land(-5, -5, 5, 5), o = await layerOf(h, [-300, -300, 300, 300]); await o.run(80);
  groundTime.bounds = [-300, -300, 315, 300]; groundTime.named = { tileSize: 64_000, tilesChanged: [], tiles: rows(h) } as Any; await o.run(); const f = await layerOf(h, [-300, -300, 315, 300], false); check('U1a 15 m more, no tile differs', seen(o.layer), seen(f.layer)); f.layer.dispose();
  const g = land(4, -5, 5, 5, tile(1), h); groundTime.bounds = [-300, -300, 318, 300]; groundTime.named = { tileSize: 64_000, tilesChanged: ['4,0'], tiles: rows(g) } as Any; await o.run(); const f2 = await layerOf(g, [-300, -300, 318, 300], false); check('U1b 18 m more, the outer tiles differ', seen(o.layer), seen(f2.layer)); f2.layer.dispose();
  groundTime.bounds = [-300, -300, 300, 300]; groundTime.named = { tileSize: 64_000, tilesChanged: ['4,0'], tiles: rows(h) } as Any; await o.run(); const f3 = await layerOf(h, [-300, -300, 300, 300], false); check('U1c undone', seen(o.layer), seen(f3.layer)); f3.layer.dispose(); o.layer.dispose();
});
test('U2 a large ground told by its tiles (an older engine), larger inside the same squares', async () => {
  let h = land(-24, -24, 24, 24); const o = await layerOf(h); await o.run(80); assert.ok(o.layer.far);
  for (let k = 0; k < 3; k++) { h = land(24 + k, -24, 25 + k, 24, tile(2), h); groundTime.now = h; groundTime.named = null; if (!o.layer.groundMaker) groundTime.named = {} as Any; await o.run(); const f = await layerOf(h, null, false); check(`U2 +64 m number ${k + 1}`, seen(o.layer), seen(f.layer)); console.log('   simple ground\'s tiles', JSON.stringify([o.layer.far?.tiles, f.layer.far?.tiles, o.layer.far?.high?.at(-1), f.layer.far?.high?.at(-1)])); f.layer.dispose(); }
  o.layer.dispose();
});
/** Sheets over a land of these bounds (m, whole 32 m), as the reader tells them. */
const sheetsOf = (b: number[], y: number, changed: [number, number][] = []) => { const out: Any[] = []; for (let sz = Math.floor(b[1] / 2048); sz * 2048 < b[3]; sz++) for (let sx = Math.floor(b[0] / 2048); sx * 2048 < b[2]; sx++) { const n = 65 * 65, heights = new Int32Array(n), squares = []; for (let j = 0; j < 65; j++) for (let i = 0; i < 65; i++) { const X = sx * 2048 + i * 32, Z = sz * 2048 + j * 32; heights[j * 65 + i] = X < b[0] || X > b[2] || Z < b[1] || Z > b[3] ? NO_GROUND : y; } for (let j = 0; j < 8; j++) for (let i = 0; i < 8; i++) { const X = (sx * 8 + i) * 256, Z = (sz * 8 + j) * 256; if (X < b[2] && X + 256 > b[0] && Z < b[3] && Z + 256 > b[1]) squares.push({ x: sx * 8 + i, z: sz * 8 + j, hash: `${y}`, bytes: 1, miss: 0 }); } out.push({ x: sx, z: sz, hash: `${b}${y}`, bytes: 1, heights, slopeX: new Int16Array(n), slopeZ: new Int16Array(n), steepest: new Uint8Array(n), lowest: new Int32Array(4096).fill(y), highest: new Int32Array(4096).fill(y), classes: new Uint8Array(4096), squares, changed }); } return out; };
const give = (g: SheetGround, asked: [number, number][], b: number[], mm: number) => { for (const [x, z] of asked) if (!g.held(`${x},${z}`)) { const tiles = []; for (let k = 0; k < 16; k++) { const tx = x * 4 + k % 4, tz = z * 4 + (k >> 2); if (tx * 64 < b[2] && tx * 64 + 64 > b[0] && tz * 64 < b[3] && tz * 64 + 64 > b[1]) tiles.push([tx, tz, new Uint8Array(new Int32Array(TILE_N * TILE_N).fill(mm).buffer), new Uint8Array(0)]); } g.receive({ t: 'square', ground: 'g', x, z, hash: `${mm}`, tiles } as Any); } };
test('U3 by sheets: larger inside the same squares, smaller, small again, and back', async () => {
  const small = land(-8, -8, 8, 8), o = await layerOf(small); await o.run(80); const S = new SheetGround(); let asked: [number, number][] = []; S.ask = (l) => { asked = l; }; let b = [-1536, -1536, 1536, 1536];
  const settle = async (n = 200) => { for (let i = 0; i < n; i++) { o.frame(); give(S, asked, b, 0); if (i % 4 === 0) await new Promise((r) => setTimeout(r)); } };
  const fresh = async () => { const T = new SheetGround(); let ask: [number, number][] = []; T.ask = (l) => { ask = l; }; T.receive({ t: 'sheets', ground: 'g', sheets: sheetsOf(b, 0), gone: [] } as Any); const keep = { ...groundTime }, f = await layerOf(small, null, false); const e = landIn(b); f.model.terrain = new Terrain({ ...f.model.ground(), extent: e } as Any); f.model.constants.extent = Math.max(e[2] - e[0], e[3] - e[1]); fixTerrain(f.model.terrain, T); f.layer.groundShown = null; f.layer.landFrom(T); f.layer.dropFar(); groundTime.sheets = T; groundTime.box = null; f.layer.rebuildTerrain(); f.layer.buildHorizon(); for (let i = 0; i < 200; i++) { f.frame(); give(T, ask, b, 0); if (i % 4 === 0) await new Promise((r) => setTimeout(r)); } const s = seen(f.layer); f.layer.dispose(); Object.assign(groundTime, keep); return s; };
  S.receive({ t: 'sheets', ground: 'g', sheets: sheetsOf(b, 0), gone: [] } as Any); groundTime.box = b; groundTime.sheets = S; await settle(); check('U3a grown large', seen(o.layer), await fresh());
  for (const [name, next] of [['U3b +64 m', [-1536, -1536, 1600, 1536]], ['U3c +64 m, the same squares', [-1536, -1536, 1664, 1536]], ['U3d smaller by 64', [-1536, -1536, 1600, 1536]], ['U3e smaller by 256', [-1536, -1536, 1344, 1536]], ['U3f larger again', [-1536, -1536, 1664, 1536]]] as [string, number[]][]) { b = next; groundTime.box = b; o.frame(); S.receive({ t: 'sheets', ground: 'g', sheets: sheetsOf(b, 0, [[5, 0], [6, 0], [5, -1], [6, -1]]), gone: [] } as Any); await settle(); const s = seen(o.layer), T = o.layer.far; check(name, s, await fresh()); console.log('   simple ground\'s tiles', JSON.stringify(T?.tiles), 'squares it still thinks are there', [...(S as Any).miss.keys()].filter((k: string) => Number(k.split(',')[0]) * 256 >= b[2]).length); }
  for (let k = 0; k < 5; k++) { groundTime.sheets = null; groundTime.now = land(-8, -8, 8, 8); o.frame(); groundTime.sheets = S; o.frame(); o.frame(); } groundTime.sheets = null; await settle(); const f = await layerOf(small, null, false); check('U3g five times to and fro, small in the end', seen(o.layer), seen(f.layer)); f.layer.dispose();
  groundTime.sheets = S; await settle(400); check('U3h and large in the end', seen(o.layer), await fresh()); o.layer.dispose(); Object.assign(groundTime, { sheets: undefined, box: null, now: null });
});
test('U4 the past of a small world: smaller then, larger then, and a line of edits meanwhile', async () => {
  const a = land(-5, -5, 5, 5), b = land(5, -5, 7, 5, tile(3), a), o = await layerOf(b); await o.run(80); const past = new GroundPast(); groundTime.past = past as Any;
  past.window(0, 1e8, [{ at: 0, span: { base: a, steps: [{ at: 5e7, tiles: [...b].filter(([k]) => !a.has(k)) }] } }] as Any); await o.run(400, 1e6); let f = await layerOf(a, null, false); check('U4a before the land came', seen(o.layer), seen(f.layer)); f.layer.dispose();
  groundTime.now = land(7, -5, 9, 5, tile(4), b); await o.run(100, 1e6); f = await layerOf(a, null, false); check('U4b land comes meanwhile: the past stays', seen(o.layer), seen(f.layer)); f.layer.dispose();
  await o.run(400, 9e7); f = await layerOf(b, null, false); check('U4c after it came', seen(o.layer), seen(f.layer)); f.layer.dispose(); await o.run(400); f = await layerOf(groundTime.now!, null, false); check('U4d live', seen(o.layer), seen(f.layer)); f.layer.dispose();
  // grown large while it looks back
  await o.run(400, 1e6); const S = new SheetGround(); let asked: [number, number][] = []; S.ask = (l) => { asked = l; }; const B = [-1536, -1536, 1536, 1536]; S.receive({ t: 'sheets', ground: 'g', sheets: sheetsOf(B, 0), gone: [] } as Any); groundTime.box = B; groundTime.sheets = S; for (let i = 0; i < 300; i++) { o.frame(1e6); give(S, asked, B, 0); if (i % 4 === 0) await new Promise((r) => setTimeout(r)); }
  f = await layerOf(a, null, false); check('U4e grown large while it looks back: the past stays', seen(o.layer), seen(f.layer)); f.layer.dispose(); o.layer.dispose(); Object.assign(groundTime, { sheets: undefined, box: null, now: null, past: null });
});
test('U5 a hundred times larger and smaller: what is left behind', async () => {
  const a = land(-5, -5, 5, 5), b = land(5, -5, 9, 5, tile(3), a), o = await layerOf(a); o.model.ground().seaLevel = -1; o.layer.rebuildWater(); await o.run(80); let made = 0, gone = 0; const mark = () => o.layer.group.traverse((n: Any) => { const g = n.geometry; if (g && !g.userData.rd) { g.userData.rd = true; made++; g.addEventListener('dispose', () => gone++); } }); mark(); const n0 = made - gone, c0 = (() => { let n = 0; o.layer.group.traverse(() => n++); return n; })();
  for (let k = 0; k < 100; k++) { groundTime.now = k % 2 ? a : b; if (!o.layer.groundMaker) groundTime.named = {} as Any; await o.run(300); mark(); } let c = 0; o.layer.group.traverse(() => c++); console.log('U5 tiles', JSON.stringify({ made, gone, stay: made - gone, atFirst: n0, nodes: [c0, c] })); if (made - gone !== n0) wrong.push('U5 tiles');
  const S = new SheetGround(); let asked: [number, number][] = []; S.ask = (l) => { asked = l; }; const B = [-1536, -1536, 1536, 1536]; S.receive({ t: 'sheets', ground: 'g', sheets: sheetsOf(B, 0), gone: [] } as Any); groundTime.box = B;
  for (let k = 0; k < 30; k++) { groundTime.sheets = S; for (let i = 0; i < 60; i++) { o.frame(); give(S, asked, B, 0); if (i % 3 === 0) await new Promise((r) => setTimeout(r)); mark(); } const large = !!o.layer.land; groundTime.sheets = null; groundTime.now = a; await o.run(100); mark(); if (!k) console.log('went large', large, 'small again', !o.layer.land); }
  await o.run(200); c = 0; o.layer.group.traverse(() => c++); console.log('U5 sheets', JSON.stringify({ made, gone, stay: made - gone, atFirst: n0, nodes: [c0, c] })); if (made - gone !== n0) wrong.push('U5 sheets'); o.layer.dispose(); Object.assign(groundTime, { sheets: undefined, box: null, now: null });
});
test('what is other', () => { console.log('RD OTHER', JSON.stringify(wrong)); });
