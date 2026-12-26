// #10945: directors for Broadcast that stay while a scene develops and cut for a reason. They choose whom to show and when to
// leave; how a choice is filmed stays the stage's (broadcast-page.ts). What goes on comes from the world's own facts (scenes.ts).
//
// - `newsroom`: stays with a scene while it develops, 6 to 60 s, also through a pause in a talk; leaves when it has ended, or when another
//   is worth clearly more. How much more it takes falls with the time a scene has been shown, so one as good takes over at last.
// - `rota`: every scene in turn, the one not seen for the longest first, longer where more happens; only something big and new interrupts.
// - `ahead`: the newsroom, there before an act begins: who is about to reach a thing, and who is asked to join, count already.
//
// The same for all: nobody comes back within two minutes unless something new began there; the viewer's own Souls only where two scenes are as
// good as each other; the draw is among scenes nearly as good as the best, by the seed; no town view while a Soul does something.
// Every decision is made for a half second of the world's time, from what is true then, so the frame rate changes nothing.
import { activityScore, drawLandmark, type DirectorChoice, type DirectorInput, type Landmark, type ShotRecord, type SubjectChoice } from '../../WorldDirector.ts';
import type { WorldFacts } from '../world-facts.ts';
import { instrumentOf } from '../../v2-engine/take-bodies.ts';
import { DOING, Scenes, type Scene, type SceneBody } from './scenes.ts';

export type Name = 'newsroom' | 'rota' | 'ahead';

/** What Broadcast asks of a director; WorldDirector is the first. */
export type Director = {
  openingShown: boolean;
  choose(input: DirectorInput): DirectorChoice | null;
  reject(key: string, now: number, atOnce?: boolean): void;
  remember(r: ShotRecord): void;
  noteCut(now: number): void; noteFresh(now: number): void; restViews(now: number): void; reset(): void;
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
  /** A scene is left this long after it ended (s): the end is seen. */
  land: 1,
  /** Another scene must be worth so many times as much: `early` at `least` s, falling to `later` at `settled` s; from `long` s on the scene on
   *  screen counts for less, down to `tired` at `most` s, so that one just as good takes over near the end of its time. */
  early: 2, later: 1.35, settled: 15, long: 30, tired: .7,
  /** One Soul alone in whose doing nothing new has happened is left for whatever else goes on after `one[0]` s, for anything after `one[1]`. */
  one: [30, 60] as const,
  /** People silent after a talk are waited with, but not when something began elsewhere since this long before their last word (s). */
  begins: 10,
  /** After `most` s any other scene takes over that is worth the first share of it, half a minute later the second: a dance goes on for a
   *  while when there is only a walker to leave it for. */
  spent: [.4, .2] as const,
  /** A line or a movement that ends within this long is waited for, unless what waits is worth `big` times as much (s). */
  mid: 4, big: 2,
  /** The same Souls come back after this long, or when something new began among them (s). */
  back: 120,
  /** ... but where nobody else does anything, Souls who are talking again may be gone back to after this long (s). */
  again: 40,
  /** Drawn by the seed among scenes worth this share of the best; at the opening among more. As good as each other: within `tie`. */
  band: .8, opening: .55, tie: .9,
  /** One that is over for certain within this long is not gone to (s). */
  over: 4,
  /** Souls who only sit, stand, walk or sit down, and a town view, are shown for so long (s, drawn in the range), unless something begins. */
  idle: [14, 24] as const, view: [8, 12] as const,
  /** After this many such scenes in a row, a view. */
  run: 3,
  /** The rota: a scene's turn is `turn[0]` s and `turn[1]` s more for each point of its worth, within `turns`; what interrupts it began within
   *  `new` s and is worth `news` at least. */
  turn: [7, 5] as const, turns: [10, 45] as const, new: 10, news: 4.5,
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
type On = { key: string; since: number; scene: Scene | null; who: readonly string[]; targets: Set<string>; focus: string; level: number; worth: number; overAt: number | null; view: Landmark | null; length: number; returning: boolean; side: boolean; why: string; refused?: true };

/** A number in [0, 1) from the seed and some text: the same at every frame rate. */
function unit(seed: number, text: string): number {
  let h = (2166136261 ^ seed) | 0;
  for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 16777619);
  h = Math.imul(h ^ (h >>> 15), 0x2c1b3c6d); h ^= h >>> 12; h = Math.imul(h ^ (h >>> 7), 0x297a2d39); h ^= h >>> 15;
  return (h >>> 0) / 4294967296;
}
/** Whether a body can only sit or lie at a thing: getting there begins nothing. */
const rests = (facts: WorldFacts, id: string): boolean => { const x = facts.thing(id); return !!x?.slots && !x.moving && !instrumentOf(x.kind); };
const between = ([a, b]: readonly [number, number], x: number) => a + (b - a) * x;
const shared = (a: readonly string[], b: readonly string[]) => a.reduce((n, id) => n + +b.includes(id), 0);

export class Newsroom implements Director {
  get openingShown(): boolean { return this.plain.openingShown; }
  set openingShown(v: boolean) { this.plain.openingShown = v; }
  private readonly seed: number; private readonly name: Name; private readonly world: () => World | null; private readonly plain: Director;
  private readonly scenes: Scenes;
  /** `plain`: who directs where the page has no facts of what is shown: before the stream has come, and in the past. */
  constructor(seed: number, name: Name, world: () => World | null, plain: Director) { this.seed = seed | 0; this.name = name; this.world = world; this.plain = plain; this.scenes = new Scenes(name === 'ahead'); }

  private on: On | null = null;
  private n = 0; private step = -Infinity; private cutAt = -Infinity;
  private left: Left[] = []; private banned: { ids: readonly string[]; until: number }[] = [];
  private idles = 0; private viewed: string[] = []; private viewsRest = -Infinity;
  private looks = new Map<string, { at: number; ride: string | null; plays: string | null; soul: boolean; does: unknown; asleep: boolean }>();
  /** The rota: since when each Soul has done something without being shown. */
  private waits = new Map<string, number>();

  reset(): void { this.on = null; this.step = -Infinity; this.cutAt = -Infinity; this.left = []; this.banned = []; this.idles = 0; this.viewed = []; this.waits.clear(); this.looks.clear(); this.scenes.reset(); this.plain.reset(); }
  noteCut(now: number): void { this.cutAt = Math.max(this.cutAt, now); this.plain.noteCut(now); }
  noteFresh(now: number): void { this.plain.noteFresh(now); }
  restViews(now: number): void { this.viewsRest = now + RULES.rest; this.plain.restViews(now); }
  remember(r: ShotRecord): void { this.plain.remember(r); }
  reject(key: string, now: number, atOnce = false): void {
    this.plain.reject(key, now, atOnce);
    if (this.on?.key !== key) return;
    if (this.on.scene) this.banned.push({ ids: this.on.scene.core, until: now + RULES.ban });
    if (atOnce) this.cutAt = -Infinity;
    this.on.refused = true; this.step = -Infinity;
  }

  choose(input: DirectorInput): DirectorChoice | null {
    // (#10946: the scene the viewer stays on is no director's to leave)
    const w = input.past || input.stay || input.us === undefined ? null : this.world();
    if (!w || !w.facts.version) { this.on = null; return this.plain.choose(input); }
    const step = Math.floor(input.us! / 1e6 / RULES.grid + 1e-6);
    if (step !== this.step || !this.on) {
      // (a jump in time, back or far ahead: another world than the one it remembers)
      if (Number.isFinite(this.step) && (step < this.step || step - this.step > 60 / RULES.grid)) this.reset();
      this.step = step; this.banned = this.banned.filter((b) => b.until > input.now);
      this.decide(step * RULES.grid, input, w);
    }
    return this.shown(input);
  }

  private bodies(input: DirectorInput, w: World, t: number): SceneBody[] {
    const out: SceneBody[] = [];
    for (const b of input.bodies) {
      const node = w.nodeOf.get(b.id) ?? w.nodeOf.get(b.id.replace(/_[abc]$/, ''));
      if (!node) continue;
      let l = this.looks.get(node);
      if (!l || t - l.at >= RULES.look) { const f = w.facts.of(node); this.looks.set(node, l = { at: t - (l ? 0 : unit(this.seed, node)), ride: f?.ride?.moving ? f.ride.id : null, plays: f?.ride && instrumentOf(f.ride.kind) ? f.ride.id : null, soul: !!f?.soul, does: undefined, asleep: false }); }
      if (l.does !== b.activity) { l.does = b.activity; l.asleep = activityScore(b.activity).label === 'sleeping'; }
      if (l.soul) out.push({ id: b.id, node, p: b.p, ride: l.ride ?? (b.riding ? 'under ' + b.id : null), plays: l.plays, asleep: l.asleep });
    }
    return out;
  }

  private decide(t: number, input: DirectorInput, w: World): void {
    const scenes = this.scenes.at(w.facts.happenings, t, this.bodies(input, w, t), (id) => rests(w.facts, id) ? null : w.facts.at(id)), on = this.on;
    const here = on?.scene ? this.same(on.scene, scenes) : null;
    if (on?.scene) { if (here) { on.scene = here; on.level = Math.max(on.level, here.level); on.worth = Math.max(on.worth, here.worth); if (here.core.length > on.who.length) on.who = here.core; for (const b of here.begun) if (b.target) on.targets.add(b.target); } }
    this.wait(scenes, here, t);
    // (some of the Souls on screen by themselves are no other scene, but for what began among them after it was over)
    const mine = on?.scene ? this.seen(on, on.overAt ?? t) : null, rest = scenes.filter((s) => s !== here && !this.bans(s) && !this.returns(s, t, mine));
    const live = rest.filter((s) => s.level >= DOING.way && (s.ends === null || s.ends - t > RULES.over));
    let does = live.filter((s) => s.level >= DOING.pause);
    if (!does.length && !(here && here.level >= DOING.pause)) does = scenes.filter((s) => s !== here && s.core.length > 1 && s.quiet === null && s.begun.some((b) => b.talk) && !this.bans(s) && !this.left.some((l) => t - l.at < RULES.again && shared(l.core, s.core) > 0));
    const next = (l: Scene[]) => this.name === 'rota' ? this.next(l, input, t) : this.pick(l, RULES.band, input, t);
    if (!on) return void (this.go(this.pick(does, RULES.opening, input, t), t, input, 'opening') || this.go(this.pick(rest, RULES.opening, input, t), t, input, 'opening') || this.look(input, t) || this.go(this.pick(scenes, 0, input, t), t, input, 'opening'));
    const held = t - on.since, rejected = !!on.refused;
    if (!rejected && (held < RULES.least || input.now - this.cutAt < RULES.least + .01)) return;
    if (on.view) {
      const over = rejected || held >= on.length;
      if (!this.go(next(does), t, input, 'began') && over && !this.go(this.pick(rest, RULES.band, input, t), t, input, 'idle') && !this.look(input, t) && rejected) this.go(this.pick(scenes, 0, input, t), t, input, 'nobody else');
      return;
    }
    // what it was shown for is over: nobody of it does as much any more
    const ended = !here || (on.level >= DOING.pause && here.level < DOING.pause);
    if (!ended) on.overAt = null; else on.overAt ??= t;
    if (rejected || (ended && t - on.overAt! >= RULES.land)) {
      if (this.go(next(does), t, input, 'ended') || this.go(this.pick(live, RULES.band, input, t), t, input, 'ended')) return;
      if (rejected || !here || held >= on.length) this.quiet(rest, rejected ? null : here, t, input, scenes);
      // (nothing else to show: the same again, from another side; never nothing)
      const again = here ?? this.pick(scenes, 0, input, t);
      if (again && this.on === on && (rejected || !here)) this.set({ scene: again, focus: again.lead, side: true, returning: true, why: 'again' }, t);
      return;
    }
    if (ended) return;
    if (here!.level < DOING.pause) { // they only sit, stand or walk: until somebody somewhere does something, or their time is up
      if (!this.go(next(does), t, input, 'began') && held >= on.length) this.quiet(rest, here, t, input, scenes);
      return;
    }
    // silent after a talk: they are waited with, until something begins elsewhere
    const begins = here!.quiet === null ? [] : does.filter((s) => s.quiet === null && s.begun.some((b) => b.at > t - here!.quiet! - RULES.begins));
    if (begins.length) return void this.go(next(begins), t, input, 'began');
    // one alone, and nothing new
    if (on.who.length === 1 && held >= RULES.one[0] && t - here!.news >= RULES.one[0] && !this.waitsFor(here!, live, held, t)) {
      if (this.go(next(does), t, input, 'long') || this.go(this.pick(live, RULES.band, input, t), t, input, 'long')) return;
      if (held >= RULES.one[1]) return this.quiet(rest, here, t, input, scenes);
    }
    if (this.name === 'rota') this.rota(live, here!, held, t, input); else this.stay(live, here!, held, t, input);
  }

  /** The newsroom: what else is worth clearly more. */
  private stay(live: Scene[], here: Scene, held: number, t: number, input: DirectorInput): void {
    const R = RULES, early = Math.min(1, Math.max(0, (held - R.least) / (R.settled - R.least))), late = Math.min(1, Math.max(0, (held - R.long) / (R.most - R.long)));
    const bar = held >= R.most ? here.worth * between(R.spent, Math.min(1, (held - R.most) / 30)) : here.worth * (R.early + (R.later - R.early) * early) * (1 + (R.tired - 1) * late);
    const better = live.filter((s) => s.worth >= bar);
    if (!better.length || this.waitsFor(here, better, held, t)) return;
    this.go(this.pick(better, R.band, input, t), t, input, held >= R.most ? 'long' : 'better');
  }
  /** The rota: its turn is over, or something big has just begun. */
  private rota(live: Scene[], here: Scene, held: number, t: number, input: DirectorInput): void {
    const R = RULES, big = live.filter((s) => s.worth >= Math.max(R.news, R.big * here.worth * .8) && s.begun.some((b) => t - b.at < R.new));
    if (big.length) return void this.go(this.pick(big, R.band, input, t), t, input, 'news');
    if (held < Math.min(R.turns[1], Math.max(R.turns[0], R.turn[0] + R.turn[1] * this.on!.worth)) || !live.length || (held < R.most && this.waitsFor(here, live, held, t))) return;
    this.go(this.next(live, input, t), t, input, 'turn');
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
    if (here && (here.members.length > 1 || here.level >= DOING.pause)) { const i = here.members.indexOf(this.on!.focus), ids = [...here.members].sort(); this.set({ scene: here, focus: ids[(ids.indexOf(here.members[Math.max(0, i)]) + 1) % ids.length], side: true, returning: true, why: 'turn' }, t); }
    else if (here) this.on!.length = t - this.on!.since + between(RULES.idle, unit(this.seed, `idle${this.n}+`)); else if (!this.look(input, t)) this.go(this.pick(all.filter((s) => s !== here && !this.bans(s)), 0, input, t), t, input, 'nobody else');
  }
  /** A town view, when there is one and views do not rest. */
  private look(input: DirectorInput, t: number): boolean {
    if (!input.landmarks.length || input.now < this.viewsRest) return false;
    const v = drawLandmark(input, this.viewed, () => unit(this.seed, `view${this.n}`), new Set(this.viewed));
    if (!v) return false;
    this.leave(t); this.viewed = [...this.viewed, v.id].slice(-6); this.idles = 0;
    this.on = { key: 'landmark:' + v.id, since: t, scene: null, who: [], targets: new Set(), focus: '', level: 0, worth: 0, overAt: null, view: v, length: between(RULES.view, unit(this.seed, `long${this.n++}`)), returning: false, side: false, why: 'view' };
    return true;
  }

  /** The scene on screen as it is now: the one that holds most of its Souls, half of them at least. */
  private same(was: Scene, scenes: Scene[]): Scene | null {
    let best: Scene | null = null, most = 0;
    for (const s of scenes) { const n = shared(was.core, s.members) + (s.level >= DOING.pause ? .5 : 0) + (s.members.includes(this.on!.focus) ? .1 : 0); if (n > most) { most = n; best = s; } }
    return best && 2 * shared(was.core, best.members) >= was.core.length ? best : null;
  }
  private bans(s: Scene): boolean { return this.banned.some((b) => 2 * shared(b.ids, s.core) >= Math.min(b.ids.length, s.core.length)); }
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
  /** The rota's next: who has waited longest while doing something; as long as each other: drawn. */
  private next(live: Scene[], input: DirectorInput, t: number): Scene | null {
    const since = (s: Scene) => Math.min(...s.core.map((id) => this.waits.get(id) ?? t)), does = live.filter((s) => s.level >= DOING.pause), from = does.length ? does : live;
    const first = Math.min(...from.map(since));
    return this.pick(from.filter((s) => since(s) - first < 10), 0, input, t);
  }
  private wait(scenes: Scene[], here: Scene | null, t: number): void {
    const does = new Set<string>();
    for (const s of scenes) if (s !== here && s.level >= DOING.way) for (const id of s.core) { does.add(id); if (!this.waits.has(id)) this.waits.set(id, t); }
    for (const id of this.waits.keys()) if (!does.has(id)) this.waits.delete(id);
  }

  private leave(t: number): void {
    if (this.on?.scene) this.left.push(this.seen(this.on, t));
  }
  private seen(on: On, t: number): Left {
    const s = on.scene!;
    return { core: on.who, members: [...new Set([...on.who, ...s.members])], at: t, targets: on.targets };
  }
  private go(s: Scene | null, t: number, _input: DirectorInput, why: string): boolean {
    if (!s) return false;
    this.leave(t); this.idles = s.level < DOING.pause ? this.idles + 1 : 0;
    this.set({ scene: s, focus: s.lead, side: false, returning: this.left.some((l) => shared(l.core, s.core) > 0), why }, t);
    return true;
  }
  private set(x: Pick<On, 'scene' | 'focus' | 'side' | 'returning' | 'why'>, t: number): void {
    this.on = { ...x, key: `scene:${++this.n}`, since: t, who: x.scene!.core, targets: new Set(x.scene!.begun.flatMap((b) => b.target ?? [])), level: x.scene!.level, worth: x.scene!.worth, overAt: null, view: null, length: between(RULES.idle, unit(this.seed, `idle${this.n}`)) };
  }

  /** What is on, as Broadcast takes it. */
  private shown(input: DirectorInput): DirectorChoice | null {
    const on = this.on;
    if (!on) return null;
    if (on.view) return { kind: 'landmark', key: on.key, label: on.view.label, score: 0, landmark: on.view, since: on.since, bridge: true };
    const s = on.scene;
    if (!s) return null;
    const drawn = s.members.filter((id) => input.bodies.some((b) => b.id === id));
    if (!drawn.includes(on.focus)) on.focus = drawn.includes(s.lead) ? s.lead : drawn[0] ?? on.focus;
    const does = s.level >= DOING.pause, together = drawn.length > 1;
    return { kind: 'subjects', key: on.key, label: does ? together ? 'together' : 'busy' : s.level >= DOING.way ? 'walking' : 'idle', score: Math.round(s.worth * 100) / 100, focus: on.focus,
      members: [on.focus, ...drawn.filter((id) => id !== on.focus)].slice(0, 6), phase: does ? 'working' : s.level >= DOING.way ? 'walking' : 'idle', twoShot: false, stays: true,
      ...(together && does ? { tier: 1 as const } : {}), why: on.why, ...(on.returning ? { returning: true as const } : {}), ...(on.side ? { side: true as const } : {}) };
  }
}
