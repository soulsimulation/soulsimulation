// #10723: at a world's first build its painted soft grounds are laid by workers (building.worker.ts), beside the page and not in its
// way: a town's twenty were 0.7 s before its first thing was built. `build` takes what is ready, so what is drawn, and when, is as
// before. Only where the land has its heights in tiles of its own (a world drawn from its stream), which go along: a worker knows
// no recipe. Any other land, no worker, a failed or a slow one, more than the bounds below, or `?groundWorker=0`: laid in place.
import * as THREE from 'three';
import type { Terrain } from '@souls/ground';
import { LAND_M, LAY_CELLS, landKey, softCells, type LandTiles, type SoftCorners, type SoftLay } from './soft-lay.ts';

type Reply = { id: number; out: SoftCorners | null } | { ready: true };
/** How long the page waits for the workers to come, and then for the next answer, before it lays everything itself, ms. */
const COMES = 500, ANSWERS = 1500;
/** What one land may have laid beside the page in all: squares (soft-lay.ts softCells; a town of twenty grounds has 2.6 million), and bytes that wait to be taken. */
export const ALL_CELLS = 4_000_000, HELD_BYTES = 64e6;
function geometryOf(c: SoftCorners): THREE.BufferGeometry {
  const g = new THREE.BufferGeometry(); for (const k of ['position', 'normal', 'color'] as const) g.setAttribute(k, new THREE.BufferAttribute(c[k], 3));
  if (c.index) g.setIndex(new THREE.BufferAttribute(c.index, 1));
  g.computeBoundingSphere(); g.computeBoundingBox(); return g;
}
const bytesOf = (c: SoftCorners) => c.position.byteLength + c.normal.byteLength + c.color.byteLength + (c.index?.byteLength ?? 0);
type Land = Pick<Terrain, 'tile'>;
/** Two of them, for one land; `busy`: how much each still has to lay; `sent`: the tiles each has; `asked`: squares in all; `held`: bytes; `heard`: when one last answered. */
type Pool = { land: Land; workers: Worker[]; busy: number[]; sent: Set<string>[]; asked: number; held: number; ready: boolean; heard: number; timer: ReturnType<typeof setTimeout> | undefined };
let pool: Pool | null = null, off = false, last = 0;
const made = new Map<string, SoftCorners>(), waits = new Map<number, (out: SoftCorners | null) => void>();
const keyOf = (lay: SoftLay) => JSON.stringify(lay);
/** All its heights are in tiles of its own (scene-offer.ts fixTerrain); a large world's are in more than tiles. */
const ownTiles = (t: Land) => Object.hasOwn(t, 'tile') && !Object.hasOwn(t, 'sample');
/** Nobody waits long: workers that do not come, or fall silent while something is asked of them, are let go, once for all grounds. */
function watch(p: Pool) {
  clearTimeout(p.timer); const from = performance.now(), look = (again: boolean) => {
    if (pool !== p || !waits.size) return; const left = Math.max(p.heard, from) + (p.ready ? ANSWERS : COMES) - performance.now();
    if (left > 0) p.timer = setTimeout(look, left, true); else if (again) p.timer = setTimeout(look, 30, false); /* an answer may stand in line behind the page's own work */ else clearSoftAhead();
  }; p.timer = setTimeout(look, p.ready ? ANSWERS : COMES, true);
}
function poolFor(land: Land): Pool | null {
  if (pool?.land === land) return pool;
  clearSoftAhead(); if (off || typeof Worker === 'undefined' || typeof location !== 'undefined' && new URLSearchParams(location.search).get('groundWorker') === '0') return null;
  const workers: Worker[] = [];
  try { for (let i = 0; i < 2; i++) { const w = new Worker(new URL('./building.worker.ts', import.meta.url), { type: 'module' }); workers.push(w); w.postMessage({ hello: true }); } }
  catch { off = true; for (const w of workers) w.terminate(); return null; }
  const own: Pool = pool = { land, workers, busy: [0, 0], sent: [new Set(), new Set()], asked: 0, held: 0, ready: false, heard: 0, timer: undefined };
  for (const w of workers) {
    w.onmessage = (ev: MessageEvent<Reply>) => { if (pool !== own) return; own.heard = performance.now(); if ('ready' in ev.data) { own.ready = true; return; } const f = waits.get(ev.data.id); waits.delete(ev.data.id); f?.(ev.data.out); };
    w.onerror = () => { if (pool === own) { off = true; clearSoftAhead(); } };
  }
  return own;
}
/** The land's tiles under a ground that this worker has not got yet. */
function tilesUnder(land: Land, poly: SoftLay['poly'], sent: Set<string>): LandTiles {
  const out: LandTiles = [], x = poly.map((p) => p[0]), z = poly.map((p) => p[1]), at = (v: number) => Math.floor(v / LAND_M), M = 17;   // its squares, up to 16 m wide, may go that far over its box
  for (let tz = at(Math.min(...z) - M); tz <= at(Math.max(...z) + M); tz++) for (let tx = at(Math.min(...x) - M); tx <= at(Math.max(...x) + M); tx++) { const k = landKey(tx, tz); if (!sent.has(k)) { sent.add(k); out.push([k, land.tile(tx, tz)]); } }
  return out;
}
/** Has this ground laid beside the page; settles when `takeSoft` has it, or never will. */
export function softAhead(lay: SoftLay, land: Land): Promise<void> | null {
  if (!ownTiles(land)) return null; const much = softCells(lay.poly); if (much > LAY_CELLS) return null;
  const p = poolFor(land); if (!p || p.asked + much > ALL_CELLS) return null;
  const id = ++last, key = keyOf(lay), k = p.busy[0] <= p.busy[1] ? 0 : 1; p.asked += much;
  return new Promise<void>((done) => {
    waits.set(id, (out) => { p.busy[k] -= much; const n = out && !made.has(key) ? bytesOf(out) : 0; if (out && n && p.held + n <= HELD_BYTES) { made.set(key, out); p.held += n; } done(); }); p.busy[k] += much;
    try { p.workers[k].postMessage({ id, lay, tiles: tilesUnder(land, lay.poly, p.sent[k]) }); if (waits.size === 1) watch(p); } catch { const f = waits.get(id); waits.delete(id); f?.(null); }
  });
}
/** What was laid for this ground on this land, once. */
export function takeSoft(lay: SoftLay, land: Land): THREE.BufferGeometry | null { if (!made.size || pool?.land !== land) return null; const key = keyOf(lay), c = made.get(key); if (!c) return null; made.delete(key); pool.held -= bytesOf(c); return geometryOf(c); }
/** The first build is over (or another land began): the workers go, with the land they held and what nobody took. */
export function clearSoftAhead(): void { const p = pool; pool = null; clearTimeout(p?.timer); for (const w of p?.workers ?? []) w.terminate(); made.clear(); for (const f of [...waits.values()]) f(null); waits.clear(); }
