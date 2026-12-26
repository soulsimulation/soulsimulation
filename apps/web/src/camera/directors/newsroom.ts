// #10945: a director for Broadcast that stays while a scene develops and cuts for a reason. It chooses whom to show and when to
// leave; how a choice is filmed stays the stage's (broadcast-page.ts). What goes on comes from the world's own facts (scenes.ts).
//
// - `newsroom`: stays with a scene while it develops, 6 to 60 s, also through a pause in a talk; leaves when it has ended, or when another
//   is worth clearly more. How much more falls with the time a scene has been shown, so another group as good takes over at last.
// - `plain`: any Soul that does something, drawn by the seed, for 60 s, then the next: the measure the newsroom has to beat.
//
// In the newsroom several who do something come before one alone, and are not left for one while they go on, but for a short look at who has
// just begun something; who works alone and has waited long comes before a group seen already. Nobody comes back within two minutes unless
// something new began there or nobody else is several; the viewer's own Souls only where two scenes are as good as each other; the draw is
// among scenes nearly as good as the best, by the seed; no town view while a Soul does something.
// Every decision is made for a half second of the world's time, from what is true then, so the frame rate changes nothing.
import { activityScore, drawLandmark, type DirectorChoice, type DirectorInput, type Landmark, type ShotRecord, type SubjectChoice } from '../../WorldDirector.ts';
import type { WorldFacts } from '../world-facts.ts';
import { DOING, Scenes, type Scene, type SceneBody } from './scenes.ts';

export type Name = 'newsroom' | 'plain';

/** What Broadcast asks of a director; WorldDirector is the first. */
export type Director = {
  openingShown: boolean;
  choose(input: DirectorInput): DirectorChoice | null;
  reject(key: string, now: number, atOnce?: boolean): void;
  remember(r: ShotRecord): void;
  noteCut(now: number): void; /** The camera is on its slow way to another view of the same scene. */ noteMove?(now: number): void; noteFresh(now: number): void; restViews(now: number): void; reset(): void;
  /** WorldDirector's own: whom it had to choose from, and whether the shot on screen is to be begun again. */
  readonly offered?: readonly SubjectChoice[] | null; readonly anew?: boolean;
};
/** The page's facts of the world, and its bodies' ids in them (follow-page.ts `Shared`). */
export type World = { facts: WorldFacts; nodeOf: ReadonlyMap<string, string> };

export const RULES = {
  /** A decision is made for every half second of the world's time (s). */
  grid: .5,
  /** Nothing is left sooner, nor within this long after a cut on screen (s). Nothing is held longer while another scene goes on. */
  least: 6, most: 60,
  /** Nor before the camera has stood for so long after a slow move (s). */
  stood: 3,
  /** A scene is left this long after it ended (s): the end is seen. Several of whom one is left are several for so long (s). */
  land: 1, parts: 6,
  /** Another scene must be worth so many times as much: `early` before `settled` s, then `later`; from `long` s on the scene on
   *  screen counts for less, down to `tired` at `most` s, so that one just as good takes over near the end of its time. */
  early: 2, later: 1.35, settled: 15, long: 30, tired: .7,
  /** One Soul alone in whose doing nothing new has happened is left for whatever else goes on after `one[0]` s, for anything after `one[1]`. */
  one: [30, 60] as const,
  /** People silent after a talk are waited with until something begins elsewhere, but for so long only while several others go on (s). */
  silent: 10,
  /** After `most` s another takes over that is worth `tired` of it; after `last` s any that is worth so much of it. */
  last: 110, spent: .2,
  /** Several who do something are not left for one alone. But after `glance[0]` s with them there is one look, of `glance[1]` s, at one who has just
   *  begun something and was not seen for `back` s. */
  glance: [30, 15] as const,
  /** Who has done something for so long without being shown comes next when a scene is over, falls silent or has had its time, before a group seen
   *  already; is shown for `glance[1]` s at least. A pause of up to `off` s does not end the wait (s). */
  wait: 240, off: 90,
  /** A line or a movement that ends within this long is waited for, unless what waits is worth `big` times as much (s). */
  mid: 4, big: 2,
  /** The same Souls come back after this long, or when something new began among them (s). */
  back: 120,
  /** Drawn by the seed among scenes worth this share of the best; at the opening among more. As good as each other: within `tie`. */
  band: .8, opening: .55, tie: .9,
  /** One that is over for certain within this long is not gone to (s). */
  over: 4,
  /** Souls who only sit, stand, walk or sit down, and a town view, are shown for so long (s, drawn in the range), unless something begins. */
  idle: [14, 24] as const, view: [8, 12] as const,
  /** After this many such scenes in a row, a view. */
  run: 3,
  /** What began within this long is new (s). */
  new: 10,
  /** The planner could not film it, or there was nothing to see: left alone for so long (s). */
  ban: 40,
  /** No town view for so long after one with nobody to see in it (s). */
  rest: 300,
  /** Who carries a body, and whether a Soul has it, is looked up again after this long (s). */
  look: 2,
};
/** What was on screen and left: its Souls, when, and what each was at then. */
type Left = { core: readonly string[]; members: readonly string[]; at: number; targets: ReadonlySet<string> };
/** `who`: the most of its Souls who did something at once while it was on. */
type On = { key: string; since: number; scene: Scene | null; who: readonly string[]; targets: Set<string>; focus: string; level: number; worth: number; overAt: number | null; view: Landmark | null; length: number; returning: boolean; side: boolean; why: string; refused?: true;
  /** One alone who does something: not left at once for what went on before. */
  visit?: true;
  /** When several of them last went on. */
  goes?: number;
  /** A look away: from whom, and since when they had been on screen. */
  from?: On };

/** A number in [0, 1) from the seed and some text: the same at every frame rate. */
function unit(seed: number, text: string): number {
  let h = (2166136261 ^ seed) | 0;
  for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 16777619);
  h = Math.imul(h ^ (h >>> 15), 0x2c1b3c6d); h ^= h >>> 12; h = Math.imul(h ^ (h >>> 7), 0x297a2d39); h ^= h >>> 15;
  return (h >>> 0) / 4294967296;
}
const between = ([a, b]: readonly [number, number], x: number) => a + (b - a) * x;
/** Several who do something, and are not silent after a talk. */
const goes = (s: Scene) => s.core.length > 1 && s.level >= DOING.pause && s.quiet === null;
const shared = (a: readonly string[], b: readonly string[]) => a.reduce((n, id) => n + +b.includes(id), 0);

export class Newsroom implements Director {
  get openingShown(): boolean { return this.plain.openingShown; }
  set openingShown(v: boolean) { this.plain.openingShown = v; }
  private readonly seed: number; private readonly name: Name; private readonly world: () => World | null; private readonly plain: Director;
  private readonly scenes: Scenes;
  /** `plain`: who directs where the page has no facts of what is shown: before the stream has come, and in the past. */
  constructor(seed: number, name: Name, world: () => World | null, plain: Director) { this.seed = seed | 0; this.name = name; this.world = world; this.plain = plain; this.scenes = new Scenes(); }

  private on: On | null = null;
  private n = 0; private step = -Infinity; private cutAt = -Infinity;
  private left: Left[] = []; private banned: { ids: readonly string[]; until: number }[] = [];
  private idles = 0; private viewed: string[] = []; private viewsRest = -Infinity;
  /** When each Soul's doing was last on screen. */
  private seenAt = new Map<string, number>();
  private movedAt = -Infinity;
  private looks = new Map<string, { at: number; ride: string | null; soul: boolean; known: boolean; does: unknown; asleep: boolean }>();
  /** Since when each Soul has done something without being shown, and when it last did. */
  private due: Scene[] = [];
  /** Every scene in which somebody does something: no town view while there is one, also while it was shown a moment ago. */
  private awake: Scene[] = [];
  /** Whose own shot the camera refused, and until when it is not asked again; who sleeps now. */
  private shunned = new Map<string, number>(); private asleep = new Set<string>();
  private waits = new Map<string, { from: number; last: number }>();

  reset(): void { this.on = null; this.step = -Infinity; this.cutAt = -Infinity; this.movedAt = -Infinity; this.left = []; this.banned = []; this.idles = 0; this.viewed = []; this.waits.clear(); this.shunned.clear(); this.looks.clear(); this.seenAt.clear(); this.scenes.reset(); this.plain.reset(); }
  noteCut(now: number): void { this.cutAt = Math.max(this.cutAt, now); this.plain.noteCut(now); }
  noteMove(now: number): void { this.movedAt = now; }
  noteFresh(now: number): void { this.plain.noteFresh(now); }
  restViews(now: number): void { this.viewsRest = now + RULES.rest; this.plain.restViews(now); }
  remember(r: ShotRecord): void { this.plain.remember(r); }
  reject(key: string, now: number, atOnce = false): void {
    this.plain.reject(key, now, atOnce);
    if (this.on?.key !== key) return;
    if (this.on.scene) { this.banned.push({ ids: this.on.scene.core, until: now + RULES.ban }); this.shunned.set(this.on.focus, now + RULES.ban); }
    if (atOnce) this.cutAt = -Infinity;
    this.on.refused = true; this.step = -Infinity;
  }

  choose(input: DirectorInput): DirectorChoice | null {
    // (#10946: the scene the viewer stays on is no director's to leave)
    const w = input.past || input.stay || input.us === undefined ? null : this.world();
    if (!w || !w.facts.version) { this.on = null; return this.plain.choose(input); }
    const step = Math.floor(input.us! / 1e6 / RULES.grid + 1e-6);
    // (who is on screen has left the page: decided at once)
    const on = this.on, lost = !!on?.scene && !on.scene.members.some((id) => input.bodies.some((b) => b.id === id));
    if (step !== this.step || !on || lost) {
      // (a jump in time, back or far ahead: another world than the one it remembers)
      if (Number.isFinite(this.step) && (step < this.step || step - this.step > 60 / RULES.grid)) this.reset();
      this.step = step; this.banned = this.banned.filter((b) => b.until > input.now); for (const [id, until] of this.shunned) if (until <= input.now) this.shunned.delete(id);
      this.decide(step * RULES.grid, input, w);
    }
    // (nobody it knows is there: the facts of who has just come are a moment late, or they are bodies without a Soul)
    return this.shown(input) ?? this.plain.choose(input);
  }

  private bodies(input: DirectorInput, w: World, t: number): SceneBody[] {
    const out: SceneBody[] = [];
    for (const b of input.bodies) {
      const node = w.nodeOf.get(b.id) ?? w.nodeOf.get(b.id.replace(/_[abc]$/, ''));
      if (!node) continue;
      let l = this.looks.get(node);
      if (!l || !l.known || t - l.at >= RULES.look) { const f = w.facts.of(node); this.looks.set(node, l = { at: t - (l ? 0 : unit(this.seed, node)), ride: f?.ride?.moving ? f.ride.id : null, soul: !!f?.soul, known: !!f, does: undefined, asleep: false }); }
      if (l.does !== b.activity) { l.does = b.activity; l.asleep = activityScore(b.activity).label === 'sleeping'; }
      if (l.soul) out.push({ id: b.id, node, p: b.p, ride: l.ride ?? (b.riding ? 'under ' + b.id : null), asleep: l.asleep });
    }
    return out;
  }

  private decide(t: number, input: DirectorInput, w: World): void {
    const bodies = this.bodies(input, w, t), all = this.scenes.at(w.facts.happenings, t, bodies), up = all.filter((s) => s.level > DOING.asleep), on = this.on;
    this.asleep = new Set(bodies.filter((b) => b.asleep).map((b) => b.id));
    // sleepers are shown only where nobody is awake; who has left the page is not waited for
    const scenes = up.length ? up : all, gone = !!on?.scene && !on.scene.members.some((id) => bodies.some((b) => b.id === id && (!b.asleep || !up.length)));
    const here = on?.scene ? this.same(on.scene, scenes) : null;
    if (on?.scene) { if (here) { on.scene = here; on.level = Math.max(on.level, here.level); on.worth = Math.max(on.worth, here.worth); if (here.core.length > on.who.length) on.who = here.core; for (const b of here.begun) if (b.target) on.targets.add(b.target); } }
    if (this.name === 'plain') return this.plainly(scenes, here, t, input);
    this.wait(scenes, here, t); this.forget(t); this.awake = scenes.filter((s) => s.level >= DOING.way && !this.bans(s));
    // (some of the Souls on screen by themselves are no other scene, but for what began among them after it was over)
    const mine = on?.scene ? this.seen(on, on.overAt ?? t) : null, rest = scenes.filter((s) => s !== here && !this.bans(s) && !this.returns(s, t, mine));
    const live = rest.filter((s) => s.level >= DOING.way && (s.ends === null || s.ends - t > RULES.over));
    let does = live.filter((s) => s.level >= DOING.pause);
    // several who go on come before one alone: also those left before, where nobody else is several
    if (here && goes(here)) on!.goes = t;
    // (one of them stops, or steps aside for a moment: they are several still)
    const most = here !== null && here.level >= DOING.pause && here.quiet === null && t - (on!.goes ?? -Infinity) < RULES.parts;
    if (!most && !does.some(goes)) does = [...does, ...scenes.filter((s) => s !== here && goes(s) && !does.includes(s) && !this.bans(s))];
    const next = (all: Scene[]) => { const late = this.overdue(all, t); if (late) return late; const several = all.filter(goes); return this.pick(several.length ? several : all, RULES.band, input, t); };
    // who is about to begin something with others comes before one more who only stands or walks: the camera is there when it begins
    const soon = does.length ? [] : this.awake.filter((s) => s !== here && s.soon);
    if (!on) return void (this.go(this.pick(does.some(goes) ? does.filter(goes) : does, RULES.opening, input, t), t, input, 'opening') || this.go(this.pick(rest, RULES.opening, input, t), t, input, 'opening') || this.look(input, t) || this.go(this.pick(scenes, 0, input, t), t, input, 'opening'));
    const held = t - on.since, rejected = !!on.refused || gone;
    if (!rejected && (held < RULES.least || input.now - this.cutAt < RULES.least + .01 || (here && input.now - this.movedAt < RULES.stood))) return;
    if (on.view) {
      const over = rejected || held >= on.length;
      if (this.go(next(does), t, input, 'began') || this.go(this.pick(soon, RULES.band, input, t), t, input, 'soon') || this.go(this.pick(live, RULES.band, input, t), t, input, 'began') || this.go(this.pick(this.awake, RULES.band, input, t), t, input, 'back')) return;
      if (over && !this.go(this.pick(rest, RULES.band, input, t), t, input, 'idle') && !this.look(input, t) && rejected) this.go(this.pick(scenes, 0, input, t), t, input, 'nobody else');
      return;
    }
    // what it was shown for is over: nobody of it does as much any more
    const ended = !here || (on.level >= DOING.pause && here.level < DOING.pause);
    if (!ended) on.overAt = null; else on.overAt ??= t;
    // a look at one alone is over: back to the several it was taken from, if they still go on
    if (on.from && (rejected || held >= RULES.glance[1] || (ended && t - on.overAt! >= RULES.land))) {
      const back = this.same(on.from.scene!, scenes, on.from.focus);
      if (back && goes(back) && !this.bans(back) && (back.ends === null || back.ends - t > RULES.over)) return void this.go(back, t, input, 'back');
      on.from = undefined;
    }
    if (rejected || (ended && t - on.overAt! >= RULES.land)) {
      if (this.go(next(does), t, input, 'ended') || this.go(this.pick(soon, RULES.band, input, t), t, input, 'soon') || this.go(this.pick(live, RULES.band, input, t), t, input, 'ended')) return;
      if (rejected || !here || held >= on.length) this.quiet(rest, rejected ? null : here, t, input, scenes);
      // (nothing else to show: the same again, from another side; never nothing)
      // (also what was refused before, but whose own shot was refused just now comes last of all)
      const again = rejected ? this.least(scenes) : here ?? this.pick(scenes, 0, input, t);
      if (again && this.on === on && (rejected || !here)) this.set({ scene: again, focus: again.lead, side: true, returning: true, why: 'again' }, t);
      return;
    }
    if (ended) return;
    if (here!.level < DOING.pause) { // they only sit, stand or walk: until somebody somewhere does something, or their time is up
      if (!this.go(next(does), t, input, 'began') && !here!.soon && !this.go(this.pick(soon, RULES.band, input, t), t, input, 'soon') && held >= on.length) this.quiet(rest, here, t, input, scenes);
      return;
    }
    // silent after a talk: they are waited with, until something begins elsewhere or somebody has waited too long (and nobody is left again as soon as the camera has come)
    const begins = here!.quiet === null || held < RULES.settled ? [] : does.filter((s) => s.quiet === null && s.begun.some((b) => b.at > t - here!.quiet!));
    const several = here!.quiet !== null && held >= RULES.settled && (begins.length || here!.quiet >= RULES.silent) ? does.filter(goes) : [];
    const late = here!.quiet !== null && here!.quiet >= RULES.silent && held >= RULES.settled ? this.overdue(does, t) : null;
    if (late || several.length || begins.length) return void this.go(late ?? next(several.length ? several : begins), t, input, 'began');
    // one alone, and nothing new
    if (on.who.length === 1 && held >= RULES.one[0] && t - here!.news >= RULES.one[0] && !this.waitsFor(here!, live, held, t)) {
      if (this.go(next(does), t, input, 'long') || this.go(this.pick(live, RULES.band, input, t), t, input, 'long')) return;
      if (held >= RULES.one[1]) return this.quiet(rest, here, t, input, scenes);
    }
    if (most) {
      const fresh = held < RULES.glance[0] ? [] : live.filter((s) => s.core.length === 1 && s.level >= DOING.does && t - (this.seenAt.get(s.core[0]) ?? -Infinity) >= RULES.back && s.begun.some((b) => !b.talk && t - b.at < RULES.new));
      if (fresh.length && !this.waitsFor(here!, fresh, held, t) && this.go(this.pick(fresh, RULES.band, input, t), t, input, 'look')) { this.on!.from = on; return; }
    }
    // one alone is left for several who have just begun something; and, once shown for a while, for any who go on
    const group = on.who.length > 1 ? [] : does.filter((s) => goes(s) && (s.begun.some((b) => b.together && t - b.at < RULES.new) || (held >= RULES.glance[1] && t - here!.news >= RULES.glance[1])));
    if (group.length && !this.waitsFor(here!, group, held, t)) return void this.go(next(group), t, input, 'back');
    const others = most || here!.quiet !== null ? live.filter(goes) : on.visit && held < RULES.glance[1] ? [] : live;
    this.stay(others, here!, held, t, input);
  }

  /** Any Soul that does something, as likely as any other, for `most` s; its scene is what the camera films. */
  private plainly(scenes: Scene[], here: Scene | null, t: number, input: DirectorInput): void {
    const on = this.on; this.forget(t);
    if (on && here && !on.refused && t - on.since < RULES.most) return;
    const may = scenes.filter((s) => !this.bans(s) && (s !== here || on?.refused)), does = may.filter((s) => s.level >= DOING.does), from = does.length ? does : may.length ? may : scenes, souls = from.flatMap((s) => s.core.map((id) => ({ s, id }))).sort((a, b) => (a.id < b.id ? -1 : 1));
    const x = souls[Math.floor(unit(this.seed, `plain${this.n}|${Math.round(t)}`) * souls.length)];
    if (x) { this.go(x.s, t, input, 'plain'); this.on!.focus = x.id; }
  }

  /** What else is worth clearly more. */
  private stay(live: Scene[], here: Scene, held: number, t: number, input: DirectorInput): void {
    const R = RULES, late = Math.min(1, Math.max(0, (held - R.long) / (R.most - R.long)));
    const bar = held >= R.last ? here.worth * R.spent : held >= R.most ? here.worth * R.tired : here.worth * (held < R.settled ? R.early : R.later) * (1 + (R.tired - 1) * late);
    const better = live.filter((s) => s.worth >= bar);
    if (!better.length || this.waitsFor(here, better, held, t)) return;
    const to = this.pick(better, R.band, input, t);
    this.go(this.before(to, t) ?? to, t, input, held >= R.most ? 'long' : 'better');
  }
  /** Somebody is in the middle of a line or a movement that ends soon: the cut waits for it. */
  private waitsFor(here: Scene, others: Scene[], held: number, t: number): boolean {
    return here.until !== null && here.until - t <= RULES.mid && here.until > t && held < RULES.most + RULES.mid && !others.some((s) => s.worth >= RULES.big * here.worth);
  }

  /** Nobody does anything: other idle Souls, a town view now and then, else another Soul of the same group from another side. */
  private quiet(rest: Scene[], here: Scene | null, t: number, input: DirectorInput, all: Scene[]): void {
    if (this.idles >= RULES.run && this.look(input, t)) return;
    if (this.go(this.pick(rest.filter((s) => s.level < DOING.pause), RULES.band, input, t), t, input, 'idle')) return;
    if (this.idles && this.look(input, t)) return;
    if (this.go(this.pick(this.awake.filter((s) => s !== here), RULES.band, input, t), t, input, 'back')) return;
    if (here && (here.members.length > 1 || here.level >= DOING.pause)) { const i = here.members.indexOf(this.on!.focus), ids = [...here.members].sort(); this.set({ scene: here, focus: ids[(ids.indexOf(here.members[Math.max(0, i)]) + 1) % ids.length], side: true, returning: true, why: 'turn' }, t); }
    else if (here) this.on!.length = t - this.on!.since + between(RULES.idle, unit(this.seed, `idle${this.n}+`)); else if (!this.look(input, t)) this.go(this.pick(all.filter((s) => s !== here && !this.bans(s)), 0, input, t), t, input, 'nobody else');
  }
  /** A town view, when there is one and views do not rest. */
  private look(input: DirectorInput, t: number): boolean {
    if (this.awake.length || !input.landmarks.length || input.now < this.viewsRest) return false;
    const v = drawLandmark(input, this.viewed, () => unit(this.seed, `view${this.n}`), new Set(this.viewed));
    if (!v) return false;
    this.leave(t); this.viewed = [...this.viewed, v.id].slice(-6); this.idles = 0;
    this.on = { key: 'landmark:' + v.id, since: t, scene: null, who: [], targets: new Set(), focus: '', level: 0, worth: 0, overAt: null, view: v, length: between(RULES.view, unit(this.seed, `long${this.n++}`)), returning: false, side: false, why: 'view' };
    return true;
  }

  /** The scene on screen as it is now: the one that holds most of its Souls, half of them at least. */
  private same(was: Scene, scenes: Scene[], focus = this.on!.focus): Scene | null {
    let best: Scene | null = null, most = 0;
    for (const s of scenes) { const n = shared(was.core, s.members) + (s.level >= DOING.pause ? .5 : 0) + (s.members.includes(focus) ? .1 : 0); if (n > most) { most = n; best = s; } }
    return best && 2 * shared(was.core, best.members) >= was.core.length ? best : null;
  }
  private bans(s: Scene): boolean { return this.banned.some((b) => 2 * shared(b.ids, s.core) >= Math.min(b.ids.length, s.core.length)); }
  /** Whom of a scene the camera asks for: not one who sleeps beside others awake, nor whose shot it has just refused; the one refused longest ago where it refused all. */
  private face(s: Scene, focus: string): string {
    const up = s.members.filter((id) => !this.asleep.has(id)), from = up.length ? up : s.members, until = (id: string) => this.shunned.get(id) ?? 0;
    return from.includes(focus) && !until(focus) ? focus : from.reduce((a, b) => until(b) < until(a) ? b : a, from[0]);
  }
  /** Where the camera has refused all there is: the scene with the Soul it refused longest ago, or never. */
  private least(scenes: Scene[]): Scene | null {
    const until = (s: Scene) => this.shunned.get(this.face(s, s.lead)) ?? 0;
    return scenes.length ? scenes.reduce((a, b) => until(b) < until(a) || (until(b) === until(a) && b.worth > a.worth) ? b : a) : null;
  }
  /** Whether going there would bring Souls back too soon: left less than `back` s ago, and nothing new has begun among them. */
  private returns(s: Scene, t: number, mine: Left | null = null): boolean {
    this.left = this.left.filter((l) => t - l.at < RULES.back);
    // (a talk that goes on after a pause, or in which another of those at the table speaks up, is the talk left)
    return (mine ? [...this.left, mine] : this.left).some((l) => (2 * shared(l.core, s.core) >= Math.min(l.core.length, s.core.length) || (s.kin.length > 0 && 2 * shared(l.core, s.kin) >= s.kin.length))
      && !s.begun.some((b) => b.at > l.at && (b.talk ? shared(b.who, l.members) < b.who.length : b.together || (b.target !== null && !l.targets.has(b.target)))));
  }

  /** Drawn by the seed among those nearly as good as the best; the viewer's own first where one of theirs is as good. */
  private pick(from: Scene[], band: number, input: DirectorInput, t: number): Scene | null {
    if (!from.length) return null;
    const top = Math.max(...from.map((s) => s.worth)), own = input.mine?.size ? from.filter((s) => s.worth >= RULES.tie * top && s.members.some((id) => input.mine!.has(id))) : [];
    let best: Scene | null = null, most = -Infinity;
    for (const s of own.length ? own : from) {
      if (s.worth < band * top) continue;
      const u = unit(this.seed, `${this.n}|${[...s.core].sort()[0]}|${Math.round(t)}`), g = Math.log(s.worth / top) - Math.log(-Math.log(Math.min(1 - 1e-9, Math.max(1e-9, u))));
      if (g > most) { most = g; best = s; }
    }
    return best;
  }
  private wait(scenes: Scene[], here: Scene | null, t: number): void {
    const does = new Set<string>();
    for (const s of scenes) if (s !== here && s.level >= DOING.way) for (const id of s.core) { does.add(id); const w = this.waits.get(id); if (w) w.last = t; else this.waits.set(id, { from: t, last: t }); }
    for (const [id, w] of this.waits) if (here?.core.includes(id) || t - w.last > RULES.off) this.waits.delete(id);
    this.due = scenes.filter((s) => s !== here && s.level >= DOING.does && !this.bans(s) && (s.ends === null || s.ends - t > RULES.over));
  }
  /** Who does something and has waited too long, the longest first. */
  private overdue(all: Scene[], t: number): Scene | null {
    let best: Scene | null = null, from = t - RULES.wait;
    for (const s of all) for (const id of s.core) { const w = this.waits.get(id); if (w && w.last === t && w.from <= from && s.level >= DOING.does) { from = w.from; best = s; } }
    return best;
  }
  /** Before another visit to several seen already: who has waited too long. */
  private before(to: Scene | null, t: number): Scene | null { return to && to.core.some((id) => this.seenAt.has(id)) ? this.overdue(this.due, t) : null; }
  /** Nothing is kept of who has not been here, or done anything, for long. */
  private forget(t: number): void {
    for (const [id, l] of this.looks) if (t - l.at > 10 * RULES.look) this.looks.delete(id);
    for (const [id, at] of this.seenAt) if (t - at > 2 * RULES.wait) this.seenAt.delete(id);
  }

  private leave(t: number): void {
    if (!this.on?.scene) return;
    this.left.push(this.seen(this.on, t)); for (const id of this.on.who) this.seenAt.set(id, t);
  }
  private seen(on: On, t: number): Left {
    const s = on.scene!;
    return { core: on.who, members: [...new Set([...on.who, ...s.members])], at: t, targets: on.targets };
  }
  private go(s: Scene | null, t: number, _input: DirectorInput, why: string): boolean {
    if (!s) return false;
    this.leave(t); this.idles = s.level < DOING.pause ? this.idles + 1 : 0;
    this.set({ scene: s, focus: s.lead, side: false, returning: this.left.some((l) => shared(l.core, s.core) > 0), why }, t);
    if (s.core.length === 1 && s.level >= DOING.does) this.on!.visit = true;
    return true;
  }
  private set(x: Pick<On, 'scene' | 'focus' | 'side' | 'returning' | 'why'>, t: number): void {
    this.on = { ...x, focus: this.face(x.scene!, x.focus), key: `scene:${++this.n}`, since: t, who: x.scene!.core, targets: new Set(x.scene!.begun.flatMap((b) => b.target ?? [])), level: x.scene!.level, worth: x.scene!.worth, overAt: null, view: null, length: between(RULES.idle, unit(this.seed, `idle${this.n}`)) };
  }

  /** What is on, as Broadcast takes it. */
  private shown(input: DirectorInput): DirectorChoice | null {
    const on = this.on;
    if (!on) return null;
    if (on.view) return { kind: 'landmark', key: on.key, label: on.view.label, score: 0, landmark: on.view, since: on.since, bridge: true };
    const s = on.scene;
    if (!s) return null;
    const drawn = s.members.filter((id) => input.bodies.some((b) => b.id === id));
    if (!drawn.length) return null;
    if (!drawn.includes(on.focus) || this.asleep.has(on.focus)) on.focus = this.face({ ...s, members: drawn }, drawn.includes(on.focus) ? on.focus : s.lead);
    const does = s.level >= DOING.pause, together = drawn.length > 1;
    return { kind: 'subjects', key: on.key, label: does ? together ? 'together' : 'busy' : s.level >= DOING.way ? 'walking' : 'idle', score: Math.round(s.worth * 100) / 100, focus: on.focus,
      members: [on.focus, ...drawn.filter((id) => id !== on.focus)].slice(0, 6), phase: does ? 'working' : s.level >= DOING.way ? 'walking' : 'idle', twoShot: false, stays: true,
      ...(together && does ? { tier: 1 as const } : {}), why: on.why, ...(s.acts && together ? { acts: s.acts } : {}), ...(on.returning ? { returning: true as const } : {}), ...(on.side ? { side: true as const } : {}) };
  }
}
