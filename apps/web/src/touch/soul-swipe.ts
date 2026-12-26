/** #892 one tap follows, a swipe switches. While a touch screen follows a Soul, a fast one-finger horizontal flick goes to the
 * next (left) or previous (right) Soul here; a slower drag is still Follow's orbit. The order is a ring made on a swipe only
 * (never per frame): the followed Soul first, then the others by the director's interest score, then by distance from the
 * followed Soul. Later swipes walk the same ring, so left, left, right visits three different Souls and comes back. */
import { candidates, type DirectorBody, type DirectorInput } from '../WorldDirector.ts';

/** A swipe travels more than SWIPE_MIN_PX sideways, at least SWIPE_RATIO times its vertical travel, within SWIPE_MAX_MS. */
export const SWIPE_MIN_PX = 60, SWIPE_RATIO = 2, SWIPE_MAX_MS = 400;
/** A ring older than this (since its last swipe) is made again on the next swipe. */
export const RING_FRESH_MS = 20_000;

/** +1 next (a flick to the left), -1 previous (to the right), 0 not a swipe. */
export function swipeStep(dx: number, dy: number, ms: number): 1 | -1 | 0 {
  if (!(ms >= 0 && ms <= SWIPE_MAX_MS) || Math.abs(dx) <= SWIPE_MIN_PX || Math.abs(dx) < SWIPE_RATIO * Math.abs(dy)) return 0;
  return dx < 0 ? 1 : -1;
}

export type SwipeSoul = { id: string; entityId: string; p: readonly number[]; activity?: string };

/** The director's interest in each body: the best score of any candidate it is a member of (0 when none). */
export function interestScores(bodies: readonly DirectorBody[], speaking: DirectorInput['speaking'], now: number): Map<string, number> {
  const out = new Map<string, number>();
  for (const c of candidates({ bodies, speaking, now, landmarks: [], arrivals: new Map() }))
    for (const id of c.members) out.set(id, Math.max(out.get(id) ?? 0, c.score));
  return out;
}
/** The followed Soul first, then the others by interest (high first), then distance from the followed Soul (near first). */
export function soulRing(followed: string, souls: readonly SwipeSoul[], score: ReadonlyMap<string, number>): string[] {
  const from = souls.find(s => s.id === followed);
  if (!from) return [];
  const far = (s: SwipeSoul) => Math.hypot(s.p[0] - from.p[0], s.p[2] - from.p[2]);
  const rest = souls.filter(s => s.id !== followed).sort((a, b) =>
    (score.get(b.entityId) ?? 0) - (score.get(a.entityId) ?? 0) || far(a) - far(b) || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
  return [followed, ...rest.map(s => s.id)];
}

/** Walks one ring across swipes; makes it again when it went stale. #10946: with `keep` (Broadcast's scenes) only its age
 *  makes it stale: what is new joins at its end, and what is gone stays in it and is stepped over. */
export class SoulSwipe {
  private ring: string[] | null = null;
  private at = -Infinity;
  /** The Soul to follow for this swipe, or null when no other Soul is here. `make` builds a fresh ring (only called here). */
  step(followed: string, present: readonly string[], dir: 1 | -1, now: number, make: () => string[], keep = false, held = false): string | null {
    if (keep) {
      const ring = this.hold(present, now, make, held), here = new Set(present), n = ring.length, i = ring.indexOf(followed), from = i >= 0 ? i : dir > 0 ? -1 : 0;
      for (let k = 1; k <= n; k++) { const id = ring[(((from + dir * k) % n) + n) % n]!; if (here.has(id)) return id; }
      return null;
    }
    const here = new Set(present);
    const stale = !this.ring || now - this.at > RING_FRESH_MS || !this.ring.includes(followed)
      || this.ring.length !== here.size || this.ring.some(id => !here.has(id));
    if (stale) this.ring = make();
    this.at = now;
    const ring = this.ring!;
    if (ring.length < 2) return null;
    const i = ring.indexOf(followed);
    return i < 0 ? null : ring[(i + dir + ring.length) % ring.length];
  }
  /** #10946: the kept ring, made if there is none or it is old (`held`: it never is, while somebody stays), and held from now on. */
  hold(present: readonly string[], now: number, make: () => string[], held = false): readonly string[] {
    this.ring = [...(this.kept(present, now, held) ?? make())]; this.at = now;
    return this.ring;
  }
  /** #10946: the kept ring with what is new at its end, or null when it is old. */
  kept(present: readonly string[], now: number, held = false): readonly string[] | null {
    if (!this.ring || !held && now - this.at > RING_FRESH_MS) return null;
    for (const id of present) if (!this.ring.includes(id)) this.ring.push(id);
    return this.ring;
  }
  reset() { this.ring = null; this.at = -Infinity; }
}

/** #10946: this near the left and the right edge a swipe is the phone's own (back, forward), px. */
export const EDGE_PX = 24;
/** #10946: a sideways flick over the picture while Broadcast runs goes to the next scene. While one finger's move may still
 *  become a flick it is held back from the cameras (they take over at the first move); a slow or an upright drag and a
 *  second finger reach them as before. Returns what stops it. */
export function onSceneSwipe(step: (dir: 1 | -1) => void, win: Window = window): () => void {
  let from: { id: number; x: number; y: number; at: number } | null = null, held = false;
  const down = (e: PointerEvent) => {
    if (e.pointerType !== 'touch') return;
    held = !from && e.isPrimary && (e.target as Element | null)?.tagName === 'CANVAS' && e.clientX >= EDGE_PX && e.clientX <= win.innerWidth - EDGE_PX;
    from = held ? { id: e.pointerId, x: e.clientX, y: e.clientY, at: e.timeStamp } : null;
  };
  const move = (e: PointerEvent) => {
    if (!held || !from || e.pointerId !== from.id) return;
    const dx = e.clientX - from.x, dy = e.clientY - from.y;
    if (e.timeStamp - from.at > SWIPE_MAX_MS || (Math.hypot(dx, dy) > 12 && Math.abs(dx) < SWIPE_RATIO * Math.abs(dy))) { held = false; return; }
    e.stopImmediatePropagation();
  };
  const up = (e: PointerEvent) => {
    if (!from || e.pointerId !== from.id) return;
    const dir = held && e.type === 'pointerup' ? swipeStep(e.clientX - from.x, e.clientY - from.y, e.timeStamp - from.at) : 0;
    from = null; held = false; if (dir) step(dir);
  };
  const on: [string, (e: PointerEvent) => void][] = [['pointerdown', down], ['pointermove', move], ['pointerup', up], ['pointercancel', up]];
  for (const [name, f] of on) win.addEventListener(name, f as EventListener, true);
  return () => { for (const [name, f] of on) win.removeEventListener(name, f as EventListener, true); };
}
