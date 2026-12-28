// #10723: at a world's first build its painted soft grounds are laid by workers (soft-ground.worker.ts), beside the page and not in
// its way: a town's twenty were 0.7 s before its first thing was built. `build` takes what is ready, so what is drawn, and when, is as
// before. No worker, a failed one, or `?groundWorker=0`: laid in place.
import * as THREE from 'three';
import type { Ground } from '../../../../packages/ground/src/types.ts';
import type { SoftCorners, SoftLay } from './soft-ground.ts';

type Reply = { id: number; out: SoftCorners | null };
function geometryOf(c: SoftCorners): THREE.BufferGeometry {
  const g = new THREE.BufferGeometry(); for (const k of ['position', 'normal', 'color'] as const) g.setAttribute(k, new THREE.BufferAttribute(c[k], 3));
  if (c.index) g.setIndex(new THREE.BufferAttribute(c.index, 1));
  g.computeBoundingSphere(); g.computeBoundingBox(); return g;
}
/** Two of them, for one land; `busy`: how much each still has to lay. */
type Pool = { ground: Ground; workers: Worker[]; busy: number[] };
let pool: Pool | null = null, off = false, last = 0;
const made = new Map<string, SoftCorners>(), waits = new Map<number, (out: SoftCorners | null) => void>();
const keyOf = (lay: SoftLay) => JSON.stringify(lay);
function poolFor(ground: Ground): Pool | null {
  if (pool?.ground === ground) return pool;
  clearSoftAhead(); if (off || typeof Worker === 'undefined' || typeof location !== 'undefined' && new URLSearchParams(location.search).get('groundWorker') === '0') return null;
  const workers: Worker[] = [];
  try { for (let i = 0; i < 2; i++) { const w = new Worker(new URL('./soft-ground.worker.ts', import.meta.url), { type: 'module' }); workers.push(w); w.postMessage({ ground }); } }
  catch { off = true; for (const w of workers) w.terminate(); return null; }
  const own: Pool = pool = { ground, workers, busy: [0, 0] };
  for (const w of workers) {
    w.onmessage = (ev: MessageEvent<Reply>) => { if (pool !== own) return; const f = waits.get(ev.data.id); waits.delete(ev.data.id); f?.(ev.data.out); };
    w.onerror = () => { if (pool === own) { off = true; clearSoftAhead(); } };
  }
  return own;
}
const wide = (poly: SoftLay['poly']) => { const x = poly.map((p) => p[0]), z = poly.map((p) => p[1]); return (Math.max(...x) - Math.min(...x)) * (Math.max(...z) - Math.min(...z)); };
/** Has this ground laid beside the page; settles when `takeSoft` has it, or never will. */
export function softAhead(lay: SoftLay, ground: Ground): Promise<void> | null {
  const p = poolFor(ground); if (!p) return null;
  const id = ++last, key = keyOf(lay), k = p.busy[0] <= p.busy[1] ? 0 : 1, much = wide(lay.poly) + 1;
  return new Promise<void>((done) => {
    waits.set(id, (out) => { p.busy[k] -= much; if (out) made.set(key, out); done(); }); p.busy[k] += much;
    try { p.workers[k].postMessage({ id, lay }); } catch { const f = waits.get(id); waits.delete(id); f?.(null); }
  });
}
/** What was laid for this ground, once. */
export function takeSoft(lay: SoftLay): THREE.BufferGeometry | null { if (!made.size) return null; const key = keyOf(lay), c = made.get(key); if (!c) return null; made.delete(key); return geometryOf(c); }
/** The first build is over (or another land began): the workers go, with the land they held and what nobody took. */
export function clearSoftAhead(): void { const p = pool; pool = null; for (const w of p?.workers ?? []) w.terminate(); made.clear(); for (const f of [...waits.values()]) f(null); waits.clear(); }
