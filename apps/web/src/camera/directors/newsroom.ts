// #10945: a director for Broadcast that stays while a scene develops and cuts for a reason. It chooses whom to show and when to
// leave; how a choice is filmed stays the stage's (broadcast-page.ts). What goes on comes from the world's own facts (scenes.ts).
//
// - `newsroom`: a scene is lively while somebody in it speaks, walks, rides or moves, or something begins or ends there, and for `silent` s after;
//   else it is still, whatever its Souls have joined (scenes.ts `stirred`). A lively one is stayed with for 25 to 60 s, and left for its end or for one
//   worth clearly more. A still one is left 8 to 14 s after anything last happened in it on screen, and once it has been on for 6 s as soon as another is
//   lively, also one shown a moment ago. A pause in a talk is no end of it, on screen or elsewhere: for `pause` s after its last word a talk goes on (`answer` s where
//   nobody else does anything), and the next line is waited for, with another of them in front after the time of a still scene. Of several talks the one silent longest speaks next: the
//   camera goes there after a line, once the time of a still scene is over, or where a line has just begun; not from a talk whose answers come at once. Pictures of a pause are one stay: after
//   its time a slow talk is left just after a line for whatever else goes on, and come back to when it is due. Nobody is left in the middle of a line, but for something worth `big` times as much, or `ends` s after `last`. A ride is left after its time
//   like any other scene, also for people who only stand or sit. A still one that comes to life while it is on screen is stayed with from then on.
//
// Next comes a lively scene, where a line has just begun, then the talk silent longest, then one in which something happens at that moment if there is any: several before one alone, but who has done something for long unseen before a group seen already. Where nothing is lively:
// Souls not seen for a minute, a town view now and then, the same Souls from another side; never the same picture twice in a row. Nobody comes
// back within two minutes unless something new began there or nothing else is lively; the viewer's own Souls only where two scenes are as good as
// each other; the draw is among scenes nearly as good as the best, by the seed.
// Every decision is made for a half second of the world's time, from what is true then, so the frame rate changes nothing.
import { activityScore, drawLandmark, type DirectorChoice, type DirectorInput, type Landmark, type ShotRecord, type SubjectChoice } from '../../WorldDirector.ts';
import type { WorldFacts } from '../world-facts.ts';
import { DOING, Scenes, type Scene, type SceneBody } from './scenes.ts';

/** What Broadcast asks of a director; WorldDirector is the first. */
export type Director = {
  openingShown: boolean;
  choose(input: DirectorInput): DirectorChoice | null;
  reject(key: string, now: number, atOnce?: boolean): void;
  remember(r: ShotRecord): void;
  noteCut(now: number): void; /** The camera is on its slow way to another view of the same scene. */ noteMove?(now: number): void; noteFresh(now: number): void; restViews(now: number): void; reset(): void;
  /** #11377: the camera is on its way to the choice, or has come to it. */
  arrived(now: number): void;
  /** WorldDirector's own: whether the shot on screen is to be begun again. */
  readonly anew?: boolean;
  /** What WorldDirector chose from in this picture; null: it was not asked. */
  readonly offered?: readonly SubjectChoice[] | null;
};
/** The page's facts of the world, and its bodies' ids in them (follow-page.ts `Shared`). */
export type World = { facts: WorldFacts; nodeOf: ReadonlyMap<string, string> };

export const RULES = {
  /** A decision is made for every half second of the world's time (s). */
  grid: .5,
  /** Nothing is left sooner, nor within this long after a cut on screen (s). */
  least: 6,
  /** A lively scene is stayed with for `stay[0]` s, but for one worth clearly more; its time is up after `time` s (drawn in the range), `gently` s sooner where
   *  nobody is in the middle of a line or a movement and another is worth `tired` of it; after `last` s on screen in any case where
   *  it falls still and comes to life again and again. A still one is left after so long, drawn in the range (s). */
  stay: [25, 60] as const, /** After the last word of a talk the answer is waited for so long where nobody stirs anywhere else (s): idle people elsewhere are nothing to miss it for. */ answer: 30, /** And so long where others do something, on screen and elsewhere: in a slow talk 10 to 20 s lie between two lines (s). */ pause: 20, time: [52, 60] as const, gently: 6, tired: .7, last: 90, still: [8, 13.5] as const,
  /** A scene is lively for so long after somebody in it last stirred (s). Something happens in it `now` when that was no longer ago, or the last word of several no longer than a `breath` (s). */
  silent: 8, now: 1, breath: 4,
  /** Nor before the camera has stood for so long after a slow move (s). */
  stood: 3,
  /** A scene is left this long after it ended (s): the end is seen. Several of whom one is left are several for so long (s). */
  land: 1, parts: 6,
  /** Another scene must be worth so many times as much to end a stay: `early` in its first 25 s, then `later`. */
  early: 2, later: 1.35,
  /** What a scene was worth fades by this much with each decision. */
  fades: .98,
  /** Who has done something for so long without being shown comes next when a scene is over or has had its time, before a group seen already.
   *  A pause of up to `off` s does not end the wait (s). */
  wait: 240, off: 90,
  /** A line or a movement that ends within this long is waited for, unless what waits is worth `big` times as much (s). */
  mid: 4, big: 2, ends: 10,
  /** The same Souls come back after this long, or when something new began among them (s). */
  back: 120,
  /** Where nothing is lively, Souls seen within this long come only when there are no others (s). */
  again: 60,
  /** Drawn by the seed among scenes worth this share of the best; at the opening among more. As good as each other: within `tie`. */
  band: .8, opening: .55, tie: .9,
  /** One that is over for certain within this long is not gone to (s). */
  over: 4,
  /** A town view is shown for so long (s, drawn in the range), after `run` still scenes in a row, or `few` where nobody is left to see. */
  view: [8, 12] as const, run: 3, few: 2,
  /** The planner could not film it, or there was nothing to see: left alone for so long (s). */
  ban: 40,
  /** No town view for so long after one with nobody to see in it (s); where there is one scene only, for a picture of it: else that one would stand for minutes. */
  rest: 300,
  /** Who carries a body, and whether a Soul has it, is looked up again after this long (s). */
  look: 2,
};
/** What was on screen and left: its Souls, when, and what each was at then. */
type Left = { core: readonly string[]; members: readonly string[]; at: number; targets: ReadonlySet<string> };
/** `who`: the most of its Souls who did something at once while it was on. */
type On = { key: string; since: number; /** When the camera came to it: a second picture in a pause of the talk is no new stay. */ came: number; scene: Scene | null; who: readonly string[]; targets: Set<string>; focus: string; level: number; /** The most it was worth in its last seconds: between two movements it is worth no less. */ worth: number; overAt: number | null; view: Landmark | null; length: number; returning: boolean; side: boolean; why: string; refused?: true;
  /** Since when it has been lively; null: it is still. */
  lively: number | null;
  /** When it last stirred, and when it last came to life after a silence, both while it was on. */
  stirred: number; woke?: number;
  /** When several of them last went on. */
  goes?: number;
  /** Come for somebody at work who had waited too long: shown for the time of a still scene at least, also where they only stand there. */
  owed: boolean;
  };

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
  get openingShown(): boolean { return this.old.openingShown; }
  set openingShown(v: boolean) { this.old.openingShown = v; }
  private readonly seed: number; private readonly world: () => World | null; private readonly old: Director;
  private readonly scenes: Scenes;
  /** What tools/camera-reel/films reads to say who directs a page. */
  readonly name = 'newsroom';
  /** `old`: who directs where the page has no facts of what is shown: before the stream has come, and in the past. */
  constructor(seed: number, world: () => World | null, old: Director) { this.seed = seed | 0; this.world = world; this.old = old; this.scenes = new Scenes(); }

  private on: On | null = null;
  private n = 0; private step = -Infinity; private cutAt = -Infinity;
  private left: Left[] = []; private banned: { ids: readonly string[]; until: number }[] = [];
  private idles = 0; private views = 0; private viewed: string[] = []; private viewsRest = -Infinity; /** There is one scene and no other. */ private alone = false; /** The camera has cut since the choice on screen was made. */ private cuts = false;
  /** When each Soul's doing was last on screen. */
  private seenAt = new Map<string, number>();
  private movedAt = -Infinity;
  private looks = new Map<string, { at: number; ride: string | null; soul: boolean; known: boolean; does: unknown; label: string }>();
  /** Every lively scene: no town view while there is one, also while it was shown a moment ago. */
  private awake: Scene[] = [];
  /** Whose own shot the camera refused, and until when it is not asked again; who sleeps now. */
  private shunned = new Map<string, number>(); private asleep = new Set<string>(); private wet = new Set<string>();
  /** Since when each Soul has done something without being shown, and when it last did. */
  private waits = new Map<string, { from: number; last: number }>();
  /** #11377: when the camera came to the choice by travelling: its time began then. */
  private landed: number | null = null;
  /** #10946: whom the viewer stayed on till now. */
  private stayed: readonly string[] | null = null;

  reset(): void { this.offered = null; this.on = this.stayed = this.landed = null; this.step = -Infinity; this.cutAt = -Infinity; this.movedAt = -Infinity; this.left = []; this.banned = []; this.idles = 0; this.viewed = []; this.waits.clear(); this.shunned.clear(); this.looks.clear(); this.seenAt.clear(); this.scenes.reset(); this.old.reset(); }
  noteCut(now: number): void { this.cuts = true; this.cutAt = Math.max(this.cutAt, now); this.old.noteCut(now); }
  noteMove(now: number): void { this.movedAt = now; }
  /** Its own scenes are no choices of WorldDirector's; the channels then ask for those anew. */
  offered: readonly SubjectChoice[] | null = null;
  private lend(input: DirectorInput): DirectorChoice | null { const c = this.old.choose(input); this.offered = this.old.offered ?? null; return c; }
  arrived(now: number): void { this.cutAt = now; this.landed = now; this.old.arrived(now); }
  noteFresh(now: number): void { this.old.noteFresh(now); }
  restViews(now: number): void { this.viewsRest = now; this.old.restViews(now); }
  remember(r: ShotRecord): void { this.old.remember(r); }
  reject(key: string, now: number, atOnce = false): void {
    this.old.reject(key, now, atOnce);
    if (this.on?.key !== key) return;
    if (this.on.scene) { this.banned.push({ ids: this.on.scene.core, until: now + RULES.ban }); this.shunned.set(this.on.focus, now + RULES.ban); }
    if (atOnce) this.cutAt = -Infinity;
    this.on.refused = true; this.step = -Infinity;
  }

  choose(input: DirectorInput): DirectorChoice | null {
    // (#10946: the viewer stays on a scene: it is on screen at once, and has been seen when automatic goes on)
    if (input.stay) { this.on = null; this.stayed = input.stay.members; if (input.us !== undefined) this.step = Math.floor(input.us / 1e6 / RULES.grid + 1e-6); return this.lend(input); }
    this.offered = null;
    const w = input.past || input.us === undefined ? null : this.world();
    if (!w || !w.facts.version) { this.on = null; return this.lend(input); }
    const step = Math.floor(input.us! / 1e6 / RULES.grid + 1e-6);
    // (who is on screen has left the page: decided at once)
    const on = this.on, lost = !!on?.scene && !on.scene.members.some((id) => input.bodies.some((b) => b.id === id));
    if (step !== this.step || !on || lost) {
      // (a jump in time, back or far ahead: another world than the one it remembers)
      if (Number.isFinite(this.step) && (step < this.step || step - this.step > 60 / RULES.grid && this.landed === null)) this.reset();
      this.step = step; this.banned = this.banned.filter((b) => b.until > input.now); for (const [id, until] of this.shunned) if (until <= input.now) this.shunned.delete(id);
      this.decide(step * RULES.grid, input, w);
    }
    // (nobody it knows is there: the facts of who has just come are a moment late, or they are bodies without a Soul)
    return this.shown(input) ?? this.lend(input);
  }

  private bodies(input: DirectorInput, w: World, t: number): SceneBody[] {
    const out: SceneBody[] = []; this.wet.clear();
    for (const b of input.bodies) {
      const node = w.nodeOf.get(b.id) ?? w.nodeOf.get(b.id.replace(/_[abc]$/, ''));
      if (!node) continue;
      let l = this.looks.get(node);
      if (!l || !l.known || t - l.at >= RULES.look) { const f = w.facts.of(node); this.looks.set(node, l = { at: t - (l ? 0 : unit(this.seed, node)), ride: f?.ride?.moving ? f.ride.id : null, soul: !!f?.soul, known: !!f, does: undefined, label: '' }); }
      if (l.does !== b.activity) { l.does = b.activity; l.label = activityScore(b.activity).label; }
      if (l.soul) out.push({ id: b.id, node, p: b.p, ride: l.ride ?? (b.riding ? 'under ' + b.id : null), asleep: l.label === 'sleeping' || !!input.asleep?.has(b.id) });
      if (l.soul && (b.inWater || l.label === 'swimming')) this.wet.add(b.id);
    }
    return out;
  }

  private decide(t: number, input: DirectorInput, w: World): void {
    const R = RULES, bodies = this.bodies(input, w, t), all = this.scenes.at(w.facts.happenings, t, bodies), up = all.filter((s) => s.level > DOING.asleep); let on = this.on;
    this.asleep = new Set(bodies.filter((b) => b.asleep).map((b) => b.id));
    // sleepers are shown only where nobody is awake, and nobody alone in the water; who has left the page is not waited for
    const some = up.length ? up : all, dry = some.filter((s) => s.core.length > 1 || !this.wet.has(s.core[0])), scenes = !dry.length && !input.landmarks.length ? some : dry;
    if (this.landed !== null && on) { on.since = t - Math.max(0, input.now - this.landed); if (on.why !== 'pause') on.came = on.since; if (on.lively !== null && on.why !== 'pause') on.lively = Math.max(on.lively, on.since); }
    // (after a stay it goes on elsewhere, and does not come straight back)
    const was = this.stayed, stay = was && scenes.reduce<Scene | null>((a, b) => shared(b.core, was) > (a ? shared(a.core, was) : 0) ? b : a, null);
    if (was && stay && !on) { this.set({ scene: stay, focus: stay.lead, side: false, returning: false, why: 'stay' }, t); on = this.on!; on.who = was; on.refused = true; }
    this.landed = this.stayed = null;
    const gone = !!on?.scene && !on.scene.members.some((id) => bodies.some((b) => b.id === id && (!b.asleep || !up.length)));
    const here = on?.scene ? this.same(on.scene, scenes) : null, talking = (s: Scene) => s.core.length > 1 && t - s.said <= R.pause, lively = (s: Scene) => t - s.stirred <= R.silent || talking(s), starting = (s: Scene) => s.speaks.length > 0 && s.until !== null && s.until - t >= R.now, happens = (s: Scene) => t - s.stirred <= R.now, /** Its next line is near: one has begun, or it is silent for longer than the talk on screen. */ due = (s: Scene) => talking(s) && (starting(s) || t - s.said > R.silent && !(here && talking(here) && here.said <= s.said)), says = (s: Scene) => goes(s) && t - s.said <= R.breath;
    if (on?.scene) { if (here) { on.scene = here; on.level = Math.max(on.level, here.level); on.worth = Math.max(here.worth, on.worth * R.fades); if (here.stirred - on.stirred > R.silent) on.woke = t; on.stirred = here.stirred; if (here.core.length > on.who.length) on.who = here.core; for (const b of here.begun) if (b.target) on.targets.add(b.target); } }
    this.alone = !scenes.some((s) => s !== here); this.wait(scenes, here, t); this.forget(t); this.awake = scenes.filter((s) => lively(s) && !this.bans(s));
    // (some of the Souls on screen by themselves are no other scene, but for what began among them after it was over)
    const mine = on?.scene ? this.seen(on, on.overAt ?? t) : null, others = scenes.filter((s) => s !== here && !this.bans(s));
    // (who has only just stopped is not gone to)
    const lasts = others.filter((s) => s.ends === null || s.ends - t > R.over), live = lasts.filter((s) => lively(s) && s.level >= DOING.way), fresh = live.filter((s) => !this.returns(s, t, mine));
    /** The next lively scene. `again`: also one left a moment ago. Before it comes who has waited too long `among` these: also one at work who only stands there. */
    const next = (again: boolean, least: number = DOING.way, among: Scene[] = lasts): Scene | null => {
      const all = (again ? live : fresh).filter((s) => s.level >= least), now = all.filter((s) => happens(s) || talking(s)), from = now.length ? now : all, late = this.overdue(among, t), seen = (s: Scene) => !fresh.includes(s);
      for (const some of [late ? [late] : [], from.filter(starting), from.filter(talking).sort((a, b) => a.said - b.said).slice(0, 1), from.filter((s) => goes(s) && !seen(s)), from.filter(goes), from.filter((s) => s.soon), from.filter((s) => s.level >= DOING.pause && !seen(s)), from.filter((s) => s.level >= DOING.pause), from])
        if (some.length) return this.pick(some, R.band, input, t);
      return null;
    };
    const quiet = (why = 'idle') => this.quiet(others, here, t, input, up.length === 0, why);
    if (!on) {
      const does = live.filter((s) => s.level >= DOING.pause), first = [does.filter(says), does.filter((s) => goes(s) && happens(s)), does.filter(happens), live.filter(happens), does.filter(goes), does, live, scenes.filter((s) => s.level >= DOING.pause)].find((l) => l.length);
      if (first && this.go(this.pick(first, R.opening, input, t), t, input, 'opening')) return;
      // (where all who are here sleep, a view first)
      if (up.length || !this.look(input, t)) this.go(this.pick(scenes, R.opening, input, t), t, input, 'opening');
      return;
    }
    // (several who talk: a pause of theirs is part of the talk, longer where nobody else stirs)
    const talks = here !== null && here.core.length > 1 && here.said > -Infinity && here.said >= here.stirred;
    const waits = here !== null && (talking(here) || !live.length && here.core.length > 1 && t - here.said <= R.answer);
    if (here && (lively(here) || waits)) on.lively ??= t; else on.lively = null;
    const held = t - on.since, stayed = t - on.came, rejected = !!on.refused || gone;
    if (!rejected && (held < R.least || input.now - this.cutAt < R.least + .01 || (here && input.now - this.movedAt < R.stood))) return;
    // (nobody is cut off in the middle of a line, but for something worth twice as much; people who never stop are left `ends` s after the last of their time)
    if (!rejected && here && here.said === t && stayed < R.last + R.ends && !live.some((s) => s.worth >= R.big * here.worth)) return;
    // (nor before the answer: a talk is left just after a line, for one that is due to speak, or when its pause has grown too long)
    if (!rejected && here && talking(here) && t - here.said > R.breath && stayed < R.last && !live.some(due) && !live.some((s) => s.worth >= R.big * here.worth)) {
      // (a pause is a still scene: another of them is in front after the time of one)
      if (t - here.stirred > R.silent && Math.min(held, input.now - this.cutAt) >= on.length) this.turn(here, t, 'pause');
      return;
    }
    if (on.view) {
      if (this.go(next(true), t, input, 'began')) return;
      if ((rejected || held >= on.length) && !quiet() && rejected) this.go(this.pick(scenes, 0, input, t), t, input, 'nobody else');
      return;
    }
    // several who go on (one of them stops, or steps aside for a moment: they are several still)
    if (here && goes(here)) on.goes = t;
    const several = here !== null && here.level >= DOING.pause && here.quiet === null && t - (on.goes ?? -Infinity) < R.parts;
    // what it was shown for is over: nobody of it does as much any more
    // (one alone who goes on somewhere else goes on)
    const ended = !here || (on.level >= DOING.pause && here.level < (on.who.length > 1 ? DOING.pause : DOING.way));
    if (!ended) on.overAt = null; else on.overAt ??= t;
    if (rejected || (ended && t - on.overAt! >= R.land)) {
      if (this.go(next(true), t, input, 'ended')) return;
      if ((rejected || !here || held >= on.length) && quiet()) return;
      // (nothing else to show: the same again, from another side; never nothing. What was refused before, but whose own shot was refused just now, comes last of all)
      const again = rejected ? this.least(scenes) : here ?? this.pick(scenes, 0, input, t);
      if (again && (rejected || !here)) this.set({ scene: again, focus: again.lead, side: true, returning: true, why: 'again' }, t);
      return;
    }
    // left for a talk that is due to speak: just after a line here, or while nobody says one; after the time of a still scene, or at once where the pause has had a second picture
    const speak = ended || held < on.length && on.why !== 'pause' || t - here!.said < R.land || talking(here!) && on.woke === undefined && t - here!.said <= R.silent ? [] : live.filter(due);
    if (speak.length && !this.waitsFor(here!, speak, held, t)) return void this.go(this.overdue(lasts, t) ?? speak.reduce((a, b) => b.said < a.said ? b : a), t, input, 'words');
    // (nor is it left when somebody has just spoken or moved there again after a silence)
    if (ended || (on.woke !== undefined && t - on.woke < R.least && stayed < R.last && !(talking(here!) && t - here!.said >= R.land))) return;
    if (on.lively === null) { // still: any other that is lively, but after a word of several only when the time of a still scene is up, for people breathe in a talk; else the next of the still ones then. That time counts from what happened last
      const still = t - (here!.stirred >= on.since - R.silent ? here!.stirred : on.since) - (talks ? R.still[1] : on.length);
      if (!(talks && still < 0 || on.owed && held < on.length) && this.go(next(true, DOING.way, still < 0 ? live : lasts), t, input, 'began')) return;
      if (still >= 0 && !(here!.starts && still < R.over)) return void (this.go(next(true), t, input, 'back') || quiet());
      return;
    }
    // lively: stayed with, but for one worth clearly more (in its first 25 s only one that has begun since); one alone, once shown, also for several shown before
    const stays = t - (on.lively ?? on.since), time = between(R.time, unit(this.seed, `time${on.key}`)), late = stays >= time || stayed >= R.last, bar = on.worth * (stays < R.stay[0] ? R.early : R.later);
    const better = [...fresh, ...several || stays < R.stay[0] ? [] : live.filter((s) => goes(s) && !fresh.includes(s))].filter((s) => s.worth >= bar && (stays >= R.stay[0] || s.begun.some((b) => b.at > on.since)) && (!talking(here!) || talking(s) || s.worth >= R.big * here!.worth));
    if (better.length && !this.waitsFor(here!, better, held, t)) return void this.go(this.overdue(lasts, t) ?? this.pick(better, R.band, input, t), t, input, 'better');
    if (!late) {
      const to = stays >= time - R.gently && here!.until === null ? next(true) : null;
      if (to && to.worth >= R.tired * on.worth) this.go(to, t, input, 'long');
      return;
    }
    if (this.go(next(true), t, input, 'long')) return;
    // (a ride is one long picture: others are shown in between, also where they only stand or sit)
    if (bodies.some((b) => b.ride && here!.core.includes(b.id)) && quiet('ride')) return;
    // (nothing happens anywhere else: the same from another side)
    this.turn(here!, t);
  }

  /** Somebody is in the middle of a line or a movement that ends soon: the cut waits for it. */
  private waitsFor(here: Scene, others: Scene[], held: number, t: number): boolean {
    return here.until !== null && here.until - t <= RULES.mid && here.until > t && held < RULES.stay[1] && !others.some((s) => s.worth >= RULES.big * here.worth);
  }

  /** Whether one of them was on screen within the last minute. */
  private lately(s: Scene, t: number): boolean { return s.core.some((id) => t - (this.seenAt.get(id) ?? -Infinity) < RULES.again); }
  /** Nothing is lively: Souls not seen for a minute, those never seen first; a town view now and then; those seen longest ago; the same from another side.
   *  Where all are asleep: a sleeper after every two views. */
  private quiet(others: Scene[], here: Scene | null, t: number, input: DirectorInput, dozing: boolean, why: string): boolean {
    const R = RULES, last = (s: Scene) => Math.max(...s.core.map((id) => this.seenAt.get(id) ?? -Infinity)), unseen = others.filter((s) => !this.lately(s, t)), never = unseen.filter((s) => last(s) === -Infinity);
    const oldest = (l: Scene[]) => l.length ? l.reduce((a, b) => last(b) < last(a) ? b : a) : null;
    if ((dozing ? this.on?.view && this.views < Math.min(2, input.landmarks.length) || !this.on?.view : this.idles >= R.run || this.alone && !!this.on?.side && !this.cuts && t - this.on.since >= R.still[0]) && this.look(input, t)) return true;
    if (this.go(never.length ? this.pick(never, R.opening, input, t) : oldest(unseen), t, input, why)) return true;
    if (this.idles >= R.few && this.look(input, t)) return true;
    if (this.go(oldest(others), t, input, why)) return true;
    if (here && !this.on?.refused) { this.turn(here, t); return true; }
    return this.look(input, t);
  }
  /** The same Souls from another side: another of them in front, where they are several. */
  private turn(here: Scene, t: number, why = 'turn'): void {
    const was = this.on!, ids = [...here.members].sort(), i = Math.max(0, ids.indexOf(this.on!.focus)); this.idles++;
    this.set({ scene: here, focus: ids[(i + 1) % ids.length], side: true, returning: true, why }, t); if (why === 'pause') { this.on!.came = was.came; this.on!.lively = was.lively; }
  }
  /** A town view, when there is one and views do not rest. */
  private look(input: DirectorInput, t: number): boolean {
    if (this.awake.length || !input.landmarks.length || input.now < this.viewsRest + (this.alone ? RULES.still[1] : RULES.rest)) return false;
    const v = drawLandmark(input, this.viewed, () => unit(this.seed, `view${this.n}`), new Set(this.viewed));
    if (!v) return false;
    this.views = this.on?.view ? this.views + 1 : 1; this.leave(t); this.viewed = [...this.viewed, v.id].slice(-6); this.idles = 0;
    this.on = { key: 'landmark:' + v.id, since: t, came: t, scene: null, who: [], targets: new Set(), focus: '', level: 0, worth: 0, lively: null, stirred: -Infinity, owed: false, overAt: null, view: v, length: between(RULES.view, unit(this.seed, `long${this.n++}`)), returning: false, side: false, why: 'view' };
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
  }
  /** Who does something and has waited too long, the longest first. */
  private overdue(all: Scene[], t: number): Scene | null {
    let best: Scene | null = null, from = t - RULES.wait;
    for (const s of all) for (const id of s.core) { const w = this.waits.get(id); if (w && w.last === t && w.from <= from && s.level >= DOING.does) { from = w.from; best = s; } }
    return best;
  }
  /** Nothing is kept of who has not been here, or done anything, for long. */
  private forget(t: number): void {
    for (const [id, l] of this.looks) if (t - l.at > 10 * RULES.look) this.looks.delete(id);
    for (const [id, at] of this.seenAt) if (t - at > 2 * RULES.wait) this.seenAt.delete(id);
    this.left = this.left.filter((l) => t - l.at < 10 * RULES.back); // (a long quiet: `returns` isn't asked then)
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
    this.leave(t); const still = t - s.stirred > RULES.silent; this.idles = still ? this.idles + 1 : 0;
    this.set({ scene: s, focus: s.lead, side: still && this.lately(s, t), returning: this.left.some((l) => shared(l.core, s.core) > 0), why }, t);
    return true;
  }
  private set(x: Pick<On, 'scene' | 'focus' | 'side' | 'returning' | 'why'>, t: number): void {
    this.cuts = false; const owed = this.overdue([x.scene!], t) !== null;
    this.on = { ...x, focus: this.face(x.scene!, x.focus), key: `news:${++this.n}`, since: t, came: t, who: x.scene!.core, targets: new Set(x.scene!.begun.flatMap((b) => b.target ?? [])), level: x.scene!.level, worth: x.scene!.worth, lively: t - x.scene!.stirred <= RULES.silent ? t : null, stirred: x.scene!.stirred, owed, overAt: null, view: null, length: between(RULES.still, unit(this.seed, `still${this.n}`)) };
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
      ...(together && does ? { tier: 1 as const } : {}), why: on.why, ...(s.acts.length ? { acts: s.acts } : {}), ...(s.speaks.length ? { speaks: s.speaks } : {}), ...(on.returning ? { returning: true as const } : {}), ...(on.side ? { side: true as const } : {}) };
  }
}
