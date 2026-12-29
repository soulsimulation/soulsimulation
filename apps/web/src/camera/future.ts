// Where a body is going, from the chunks the page holds (it plays about 0.6 s behind what it has received).
import type { Vec3 } from './planner/subject.ts';

export type ChunkLike = { fromTick: number; toTick: number; take: { startTick: number; tracks: Record<string, number[][]> } };
const FUTURE_STEP = 0.1, FUTURE_MOST = 1.5;

/** Where `entity` is at `tick`, from the chunk that holds it; null when no chunk does. */
function trackAt(chunks: readonly ChunkLike[], entity: string, tick: number, out: Vec3): Vec3 | null {
  for (let i = chunks.length - 1; i >= 0; i--) {
    const c = chunks[i];
    if (tick < c.fromTick || tick > c.toTick) continue;
    const tr = c.take.tracks?.[entity];
    if (!tr?.length) return null;
    const k = tick - c.take.startTick;
    let lo = 0, hi = tr.length - 1;
    if (k <= tr[0][0]) hi = 0; else if (k >= tr[hi][0]) lo = hi;
    while (hi - lo > 1) { const mid = (lo + hi) >> 1; if (tr[mid][0] <= k) lo = mid; else hi = mid; }
    const a = tr[lo], b = tr[hi], u = b[0] > a[0] ? Math.min(1, Math.max(0, (k - a[0]) / (b[0] - a[0]))) : 0;
    out[0] = (a[1] + (b[1] - a[1]) * u) / 1000; out[1] = (a[2] + (b[2] - a[2]) * u) / 1000; out[2] = (a[3] + (b[3] - a[3]) * u) / 1000;
    return out;
  }
  return null;
}

/** The body's future from the page's chunks: flat `[s, x, y, z]` every 0.1 s, as far as the chunks reach. */
export function futureOf(chunks: readonly ChunkLike[], entity: string, tick: number, dt: number): number[] {
  const out: number[] = [], p: Vec3 = [0, 0, 0];
  for (let s = FUTURE_STEP; s <= FUTURE_MOST + 1e-9; s += FUTURE_STEP) {
    if (!trackAt(chunks, entity, tick + s / dt, p)) break;
    out.push(s, p[0], p[1], p[2]);
  }
  return out;
}
