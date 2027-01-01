// #10938: how Broadcast covers an activity whose world facts say who has the floor, whose turn it is or who performs (floor.ts): which picture, and when
// it changes. It knows roles and facts, no kind.
// - it opens on the whole (W) and ends on the whole;
// - then the face (C) of who has the floor; while they are silent and another member speaks, that one's; through a pause it stays with who had it last;
// - a face of the thing that shows something new is shown soon after it changed, then the one who speaks again;
// - a listener whose gesture begins is shown once in a while, between two lines;
// - where the floor passes faster than pictures may change, the whole stays and one of them is shown near now and then;
// - where several perform together: the whole, then one after the other at M (their feet are in it);
// - no picture is left before `cut` s, and nobody in the middle of a line, but for a new sign, which waits `patience` s at most.
// Plain data in, plain data out; the caller's clock (seconds).
import { WholeLine } from './whole-line.ts';

export const FLOOR = {
  /** (the spacing of the planner's own cuts, executor.ts `cutGap`: a picture asked sooner is not taken, and the floor would think it was) */
  cut: 8, open: 8, close: 8,
  /** Somebody has it for so long before the camera goes to them (s): a word thrown in moves nothing. */
  settled: .5,
  /** A new page is looked at from so long after it came (the page hears of it up to 1.1 s before it is drawn), for so long, and is no longer news after `stale` (s). */
  sign: { after: 1.6, lasts: 8, stale: 15, patience: 3 },
  /** A gesture counts as a reaction while it is so fresh (s); one is shown for `lasts`, and the next no sooner than `every`. */
  react: { fresh: 3, lasts: 8, every: 25 },
  /** One face stands so long (s), then the whole for `whole` where it was not seen for `due`, else the same one from another side. */
  stay: 22, whole: 8, due: 45,
  /** So many passes within `within` s are too quick to follow: the whole for `wide`, then who has it for `near` (s). */
  quick: { passes: 4, within: 26, wide: 14, near: 8 },
  /** Several who perform: the whole, then each of them, so long (s); the whole again after so many. */
  perform: { whole: 11, each: 9, run: 3 },
} as const;

export type FloorFacts = {
  /** Who has it or whose turn it is, and who performs together (floor.ts), those drawn. */
  holders: readonly string[]; all: readonly string[];
  /** The members in the picture's reach. */
  members: readonly string[];
  /** What its signs show now; a change is a new page. Empty: it has none, or none shows anything. */
  pages: readonly string[];
  /** It is over, or everybody who had the floor has left it. */
  over?: boolean;
};
/** `line`: who speaks now, since when; `acting`: whose gesture began, when; `gesture`: whether what somebody is drawn doing now is one (not a talking, listening or resting body's own). */
export type FloorTalk = { speaking: ReadonlyMap<string, number>; acting: ReadonlyMap<string, number>; gesture?: (id: string) => boolean };
export type FloorShot = { why: 'open' | 'floor' | 'sign' | 'reaction' | 'whole' | 'perform' | 'angle' | 'end'; on: 'group' | 'member' | 'sign'; lead: string | null; sign: number; scale: 'W' | 'M' | 'C'; at: number; n: number };

export class FloorShots {
  private cur: FloorShot | null = null;
  private n = 0;
  private readonly line = new WholeLine();
  /** Who has it, since when; and when it passed lately. */
  private has: { id: string; at: number } | null = null; private passes: number[] = [];
  private pages: readonly string[] | null = null; private news: { sign: number; at: number } | null = null;
  private wholeAt = -Infinity; private reactAt = -Infinity; private ended = false;
  private readonly performed = new Map<string, number>(); private run = 0;

  get shot(): FloorShot | null { return this.cur; }

  /** The picture just taken cannot be filmed: the one who speaks, or the whole, is chosen again. */
  back(): void { if (this.cur) this.cur = { ...this.cur, why: 'whole', on: 'group', lead: null, sign: -1, scale: 'W', at: -Infinity }; }

  /** The picture for now; null once it is over and its last whole has been seen. `lastCutAt`: the last cut on screen, whatever made it. */
  next(t: number, f: FloorFacts, talk: FloorTalk, lastCutAt = -Infinity): FloorShot | null {
    this.notes(t, f, talk);
    const cur = this.cur;
    if (!cur) return this.take(t, { why: 'open', on: 'group', lead: null, scale: 'W' });
    const there = cur.on !== 'member' || f.members.includes(cur.lead!), age = t - Math.max(cur.at, lastCutAt);
    if (this.ended) { if (cur.why === 'end') return age < FLOOR.close ? cur : null; if (there && age < FLOOR.cut) return cur; return this.take(t, { why: 'end', on: 'group', lead: null, scale: 'W' }); }
    const want = this.want(t, f, talk, cur, there, t - cur.at);
    if (!want || (want.on === cur.on && want.lead === cur.lead && want.why !== 'angle' && want.on !== 'sign')) { this.line.done(); return cur; }
    if (there && age < FLOOR.cut) return cur;
    const shown = cur.on === 'member' ? [cur.lead!] : [], next = want.on === 'member' ? [want.lead!] : want.on === 'group' ? f.members : [];
    const late = want.on === 'sign' && !!this.news && t - this.news.at > FLOOR.sign.after + FLOOR.sign.patience;
    if (there && !late && this.line.waits(shown, next, talk.speaking)) return cur;
    return this.take(t, want);
  }

  private take(t: number, w: Omit<FloorShot, 'at' | 'n' | 'sign'> & { sign?: number }): FloorShot {
    this.line.done();
    if (w.on === 'group') this.wholeAt = t;
    if (w.why === 'sign') this.news = null;
    if (w.why === 'reaction') this.reactAt = t;
    if (w.why === 'perform') { this.performed.set(w.lead!, t); this.run++; } else this.run = 0;
    return this.cur = { sign: -1, ...w, at: t, n: this.n++ };
  }

  /** What changed since the last call: who has it, what a sign shows, whether it is over. */
  private notes(t: number, f: FloorFacts, talk: FloorTalk): void {
    this.ended = !!f.over;
    const was = this.pages; this.pages = [...f.pages];
    if (was) f.pages.forEach((p, i) => { if (p && p !== was[i]) this.news = { sign: i, at: t }; });
    if (this.news && t - this.news.at > FLOOR.sign.stale) this.news = null;
    const newest = (ids: readonly string[]) => { let best: string | null = null; for (const id of ids) if (talk.speaking.has(id) && (best === null || talk.speaking.get(id)! > talk.speaking.get(best)!)) best = id; return best; };
    const old = this.has && f.members.includes(this.has.id) ? this.has.id : null;
    // (among several who have it, who speaks; else the one it was; one who has it goes before one who only speaks)
    const id = newest(f.holders) ?? (old !== null && talk.speaking.has(old) ? old : null) ?? newest(f.members) ?? (old !== null && (!f.holders.length || f.holders.includes(old)) ? old : null) ?? f.holders[0] ?? null;
    if (id !== (this.has?.id ?? null)) { if (this.has && id) this.passes.push(t); this.has = id === null ? null : { id, at: t }; }
    while (this.passes.length && t - this.passes[0]! > FLOOR.quick.within) this.passes.shift();
  }

  private want(t: number, f: FloorFacts, talk: FloorTalk, cur: FloorShot, there: boolean, age: number): (Omit<FloorShot, 'at' | 'n' | 'sign'> & { sign?: number }) | null {
    const whole = { why: 'whole', on: 'group', lead: null, scale: 'W' } as const;
    if (this.news && t - this.news.at >= FLOOR.sign.after) return { why: 'sign', on: 'sign', lead: this.has?.id ?? null, sign: this.news.sign, scale: 'M' };
    if (cur.why === 'sign' && age < FLOOR.sign.lasts) return null;
    if (cur.why === 'open' && age < FLOOR.open) return null;
    const speaks = f.members.some((id) => talk.speaking.has(id));
    if (f.all.length > 1 && !speaks) return this.perform(f, cur, there, age, whole);
    const has = this.has;
    if (!has || !f.members.includes(has.id)) return there && cur.on === 'group' ? null : whole;
    if (t - has.at < FLOOR.settled && there) return null;
    const face = { why: 'floor', on: 'member', lead: has.id, scale: 'C' } as const;
    if (this.passes.length >= FLOOR.quick.passes) {
      if (cur.on === 'group') return age >= FLOOR.quick.wide ? face : null;
      return there && cur.on === 'member' && age < FLOOR.quick.near ? null : { ...whole, scale: 'M' };
    }
    if (cur.why === 'reaction' && there && age < FLOOR.react.lasts) return null;
    if (cur.why === 'whole' && age < FLOOR.whole && has.at <= cur.at) return null;
    if (cur.on !== 'member' || cur.lead !== has.id) return face;
    const who = t - this.reactAt >= FLOOR.react.every ? f.members.find((id) => id !== has.id && !f.holders.includes(id) && t - (talk.acting.get(id) ?? -Infinity) <= FLOOR.react.fresh + FLOOR.cut && (talk.gesture?.(id) ?? true)) : undefined;
    if (who !== undefined) return { why: 'reaction', on: 'member', lead: who, scale: 'C' };
    if (age < FLOOR.stay) return null;
    return f.members.length > 1 && t - this.wholeAt >= FLOOR.due ? whole : { ...face, why: 'angle' };
  }

  private perform(f: FloorFacts, cur: FloorShot, there: boolean, age: number, whole: Omit<FloorShot, 'at' | 'n' | 'sign'>): Omit<FloorShot, 'at' | 'n' | 'sign'> | null {
    const P = FLOOR.perform, one = cur.on === 'member' && there;
    if (age < (one ? P.each : P.whole) && (one || cur.on === 'group')) return null;
    if (one && this.run >= P.run) return whole;
    const next = f.all.filter((id) => f.members.includes(id) && id !== cur.lead).sort((a, b) => (this.performed.get(a) ?? -Infinity) - (this.performed.get(b) ?? -Infinity))[0];
    return next === undefined ? cur.on === 'group' ? null : whole : { why: 'perform', on: 'member', lead: next, scale: 'M' };
  }
}
