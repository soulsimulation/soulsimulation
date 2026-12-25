// The middle level (#10576): a computer that cannot hold 30 pictures a second with the whole look gives up some of it, one
// step at a time, from what is seen least to what is seen most. The page finds that out by timing its own pictures, not by
// the name of a graphics card.
//
// The record keeps its tier 'full': every step changes numbers that are read anew each frame, or leaves a finished map out, so
// no shader is built while somebody looks. `judge` decides, from the times of one stretch of pictures and nothing else;
// `LookLevel` times, fades and remembers.
import { local } from '../../browser-storage.ts';
import type { LookRecord } from './record.ts';

/** What the page lends the look to turn down. All of it may be missing. */
export type PageDials = {
  /** The page's own rule for how many pixels it draws (adaptive-resolution.ts). */
  points?: { readonly enabled: boolean; readonly pixelRatio: number; readonly trying: boolean; limit(ratio: number): void; first: (() => boolean) | null } | null;
  /** The scene's target: the most samples a pixel gets for smooth edges (WorldLook.ts). */
  edges?: { mostSamples: number } | null;
};
export type LevelStep = {
  id: string;
  /** Has this world, on this page, anything to give up here? If not, the step is passed over. */
  has(record: LookRecord, page: PageDials): boolean;
  /** Pixels to a CSS pixel, at most. */
  points?: number;
  samples?: number;
  /** The page draws its moving shadows this many times less often. */
  shadows?: number;
  /** Numbers of the record that every frame reads anew. */
  set?: (record: LookRecord) => void;
  /** The same, but going over softly: `left` goes from 1 to 0. */
  fade?: (record: LookRecord, left: number) => void;
  /** A pass that is left out from here on, once `fade`, its strengths, has taken it to nothing. */
  without?: string;
};
const beams = ({ air: k }: LookRecord) => k.beams > 0 || k.glow > 0, shade = ({ occlusion: k }: LookRecord) => k.strength > 0;
/** From what is seen least to what is seen most. Light, the sun's still shadows, colour and the lamps' glow are not here. */
export const LEVEL_STEPS: readonly LevelStep[] = [
  { id: 'points', points: 1, has: (_record, { points }) => !!points?.enabled && points.pixelRatio > 1.01 },
  { id: 'edges', samples: 2, has: (_record, { edges }) => !!edges },
  { id: 'air-coarse', has: beams, set: ({ air }) => { air.rows = Math.min(air.rows, 216); } },
  { id: 'shade-coarse', has: shade, set: ({ occlusion }) => { occlusion.quality = 'lean'; occlusion.fine = Math.min(occlusion.fine, 0.25); } },
  { id: 'air', has: beams, without: 'air', fade: ({ air }, left) => { air.beams *= left; air.glow *= left; } },
  { id: 'shade', has: shade, without: 'occlusion', fade: ({ occlusion }, left) => { occlusion.strength *= left; } },
  // coarser shapes of the grown plants, which are all in memory; as the number goes up they change one after the other
  { id: 'plants', has: ({ plants }) => plants.kinds.length > 0, fade: ({ plants }, left) => { plants.strayPx *= 1 + 0.6 * (1 - left); } },
  { id: 'shadows', shadows: 2, has: () => true },
];

// ---------------------------------------------------------------- the choice
/** 30 pictures a second, and a tenth more: a display's own steps are not exact. */
export const LIMIT_MS = 1000 / 30 * 1.1;
export type Choice = {
  /** How many steps are taken. Never less than before. */
  readonly taken: number;
  /** The last stretch took a step, and none within the limit has come since. */
  readonly going: boolean;
  /** Stretches over the limit in a row, and within it since the last step. */
  readonly slow: number; readonly calm: number;
};
export const choiceFrom = (taken: number): Choice => ({ taken, going: false, slow: 0, calm: 0 });
/** So many stretches within the limit, and the page has found its level. */
const SETTLED = 3;
/** Nothing is left to be found out: the page holds its pace, or has given up all there is. */
export const isSettled = ({ taken, calm }: Choice, steps: number) => taken >= steps || calm >= SETTLED;
/** One stretch of pictures, as the milliseconds between them, and what follows from it. The first step wants two slow stretches
 *  in a row; while it goes on being slow each further stretch takes one more; and once the page had found its level it wants
 *  five, for then something else is the likelier reason. A stretch with a stall in it (a file came, the window was hidden) says
 *  nothing. */
export function judge(was: Choice, times: readonly number[], steps: number): Choice {
  if (!times.length) return was;
  const s = [...times].sort((a, b) => a - b), middle = s[s.length >> 1];
  if (s[s.length - 1] > Math.max(250, middle * 4)) return { ...was, slow: 0 };
  if (middle <= LIMIT_MS) return { taken: was.taken, going: false, slow: 0, calm: was.calm + 1 };
  const slow = was.slow + 1; if (was.taken >= steps || slow < (was.going ? 1 : was.calm >= SETTLED ? 5 : 2)) return { ...was, slow };
  return { taken: was.taken + 1, going: true, slow: 0, calm: 0 };
}

// ---------------------------------------------------------------- what the address asks for
/** `?quality=middle` takes every step, `&steps=3` the first three; `?quality=full` takes none; both stay so. A picture page
 *  (`?shot`) takes none by itself. null: the page finds out. */
export function levelAsked(search: string, steps = LEVEL_STEPS.length): number | null {
  const q = new URLSearchParams(search), quality = q.get('quality');
  if (quality === 'middle') { const n = q.has('steps') ? Number(q.get('steps')) : NaN; return Number.isInteger(n) && n >= 0 ? Math.min(n, steps) : steps; }
  return quality === 'full' || q.has('shot') ? 0 : null;
}

// ---------------------------------------------------------------- the memory of this browser
const KEY = 'souls.look.level', KEEP_DAYS = 30, DAY_MS = 86_400_000, today = () => Math.floor(Date.now() / DAY_MS);
export type LevelStore = Pick<Storage, 'getItem' | 'setItem'>;
type Known = Record<string, { step: string; day: number }>;
function known(store: LevelStore | null, day: number): Known {
  let all: unknown; try { all = JSON.parse(store?.getItem(KEY) ?? 'null'); } catch { return {}; }
  return all && typeof all === 'object' ? Object.fromEntries(Object.entries(all as Known).filter(([, v]) => typeof v?.step === 'string' && day - v.day <= KEEP_DAYS)) : {};
}
/** Steps this world had given up when it was last open, by the last one's name, for the list may have changed since. After a
 *  month the page finds out anew. */
export function remembered(store: LevelStore | null, world: string, day = today()): number {
  const all = known(store, day); return Object.hasOwn(all, world) ? LEVEL_STEPS.findIndex((s) => s.id === all[world].step) + 1 : 0;
}
export function remember(store: LevelStore | null, world: string, step: string, day = today()) {
  try { store?.setItem(KEY, JSON.stringify({ ...known(store, day), [world]: { step, day } })); } catch { /* a full or blocked store: the next visit finds out again */ }
}

// ---------------------------------------------------------------- in the page
/** ms: from when the world stands until pictures are timed; one stretch, and one right after a step; the rest between; for a
 *  step to go over softly. level.test.ts says how long all of it takes. */
const WAIT = 2000, STRETCH = 1000, NEXT = 500, REST = 200, FADE = 800;
/** No stretch is judged on fewer pictures than this. */
const LEAST = 8;
/** A strength fades to this and not to 0: at 0 the materials would be made for a look without the pass. */
const FAINT = 1e-3;

export class LookLevel {
  /** Passes left out, by id (scene-passes.ts). */
  readonly without = new Set<string>();
  /** The page draws its moving shadows this many times less often. */
  shadows = 1;
  private choice: Choice;
  private readonly asked: number | null;
  private readonly page: PageDials; private readonly world: string; private readonly store: LevelStore | null; private readonly mostSamples: number;
  private record: LookRecord | null = null;
  /** Steps that are in the record. */
  private done = 0;
  /** The step that is going over, since when, and the record's own numbers meanwhile. */
  private fading: { step: LevelStep; from: number; own: Pick<LookRecord, 'air' | 'occlusion' | 'plants'> } | null = null;
  private times: number[] = [];
  private last = 0; private began = 0; private quietUntil = 0; private stoodAt: number | null = null;

  constructor({ search, world, full, page = {}, store = local() }: { search: string; world: string; full: boolean; page?: PageDials; store?: LevelStore | null }) {
    this.asked = full ? levelAsked(search) : 0; this.page = page; this.world = world; this.store = store; this.mostSamples = page.edges?.mostSamples ?? 0;
    this.choice = choiceFrom(this.asked ?? remembered(store, world));
  }
  get taken() { return this.choice.taken; }
  /** The names of the steps taken. */
  get steps() { return LEVEL_STEPS.slice(0, this.choice.taken).map((s) => s.id); }

  /** A new record: what is given up is taken from it at once. */
  dress(record: LookRecord) {
    this.leave(); this.record = record; while (this.done < this.choice.taken) this.take(null);
    // while it is being found out, the look's steps come before a picture drawn smaller than the window
    if (this.asked === null && this.page.points) this.page.points.first = () => !isSettled(this.choice, LEVEL_STEPS.length);
  }
  /** So many steps, for the pictures; the record has to be laid on anew. */
  to(taken: number) { this.choice = choiceFrom(Math.max(0, Math.min(LEVEL_STEPS.length, Math.floor(taken)))); }
  /** The look is off: the page has its own again. How many pixels it draws stays its own affair. */
  leave() {
    this.without.clear(); this.shadows = 1; this.done = 0; this.fading = null; this.forget();
    if (this.page.edges) this.page.edges.mostSamples = this.mostSamples; if (this.page.points) this.page.points.first = null;
  }

  /** Before each picture. `stands`: the world is there, and this is the page's own view of it. */
  frame(now: number, stands: boolean) {
    this.fade(now);
    if (this.asked !== null || !this.record) return;
    if (!stands) { this.stoodAt = null; this.forget(); return; }
    this.stoodAt ??= now;
    // `trying`: the page's own rule has just drawn more pixels to see whether it can. That is not the look's weight
    if (now - this.stoodAt < WAIT || now < this.quietUntil || this.fading || this.page.points?.trying) { this.forget(); return; }
    if (this.last) this.times.push(now - this.last); else this.began = now;
    this.last = now;
    if (now - this.began < (this.choice.going ? NEXT : STRETCH) || this.times.length < LEAST) return;
    const { times } = this; this.forget();
    const next = judge(this.choice, times, LEVEL_STEPS.length), more = next.taken > this.choice.taken; this.choice = next;
    if (!more) return;
    // what has nothing to give here is passed over, or it would cost a second and be seen as a step that did not help
    while (!this.take(now) && this.done < LEVEL_STEPS.length) this.choice = { ...next, taken: this.done + 1 };
    this.quietUntil = now + REST; remember(this.store, this.world, LEVEL_STEPS[this.choice.taken - 1].id);
  }

  private forget() { if (this.times.length) this.times = []; this.last = 0; }
  /** The next step, into the record and the page; false: it had nothing to give. `now` null: without a fade. */
  private take(now: number | null): boolean {
    const step = LEVEL_STEPS[this.done++], record = this.record!; if (!step.has(record, this.page)) return false;
    if (step.points) this.page.points?.limit(step.points);
    if (step.samples && this.page.edges) this.page.edges.mostSamples = Math.min(this.mostSamples, step.samples);
    if (step.shadows) this.shadows = step.shadows;
    step.set?.(record);
    if (step.fade && now !== null) this.fading = { step, from: now, own: { air: { ...record.air }, occlusion: { ...record.occlusion }, plants: { ...record.plants } } };
    else this.over(step);
    return true;
  }
  private fade(now: number) {
    const f = this.fading; if (!f) return;
    const t = (now - f.from) / FADE, record = this.record!; Object.assign(record.air, f.own.air); Object.assign(record.occlusion, f.own.occlusion); Object.assign(record.plants, f.own.plants);
    if (t < 1) { f.step.fade!(record, Math.max(FAINT, 1 - t * t * (3 - 2 * t))); return; }
    this.over(f.step); this.fading = null; this.quietUntil = now + REST;
  }
  /** Where a step ends: its pass is left out, and the strengths are whole again, for the materials are made by them. */
  private over(step: LevelStep) { if (step.without) this.without.add(step.without); else step.fade?.(this.record!, 0); }
}
