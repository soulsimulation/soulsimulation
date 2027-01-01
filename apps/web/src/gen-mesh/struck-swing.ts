// #11231: a rung thing is seen to move. What hangs on its rope (a part with the role `rope`: a wind chime's pendant) swings from the
// moment its sound is heard and comes to rest: a function of the world time shown, so live and looking back show the same.
import type { Struck } from './struck.ts';
import { loadAlone } from '../start/quietly.ts';

/** The first swing's height (rad), one swing to and fro (s: what hangs 45 cm down), how fast it dies (s), and when it hangs still. */
const HIGH = .4, PERIOD = 1.35, DIES = 1.4, STILL = 5;
/** How far the rope is turned, `s` seconds after the stroke: away from the hand first. */
export function ropeSwing(s: number): number {
  return s <= 0 || s >= STILL ? 0 : HIGH * Math.sin(s / PERIOD * Math.PI * 2) * Math.exp(-s / DIES) * Math.min(1, STILL - s);
}

/** The strokes the page is told: the past's own and the live ones, since a kept window of the past may reach past a ring it was read
 *  before (struck.ts). Taken when first asked for: the entity layer is in the page's first loading phase, their code is not. */
let told: ((now: number) => Struck[]) | null = null, asked: Promise<void> | null = null;
export const strokesTold = (): Promise<void> => asked ??= Promise.all([loadAlone(() => import('../v2-engine/history-now.ts')), loadAlone(() => import('./link-ends.ts'))]).then(([past, live]) => {
  told = (now) => [...past.v2History()?.struck?.(now) ?? [], ...live.linkEnds()?.struck?.() ?? []];
}, () => { asked = null; });

/** Whether two strokes are one, told by the past and live: a hand strikes a thing far less often than this (µs). */
const one = (a: Struck, b: Struck) => Math.abs(a.at - b.at) < 1e5 && a.place.every((v, i) => Math.abs(v - b.place[i]) < .5);

/** The strokes whose swing is under way at world time `now` (µs), the earlier first, each once. */
export function swinging(now: number): Struck[] {
  if (!told) { void strokesTold(); return []; }
  return told(now).filter((s) => s.at < now && now - s.at < STILL * 1e6).sort((a, b) => a.at - b.at).filter((s, i, all) => !all.slice(0, i).some((o) => one(o, s)));
}
