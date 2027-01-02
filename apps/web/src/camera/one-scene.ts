// Broadcast by itself follows one scene at a time, and this alone says which and for how long. It picks the most eventful of the scenes
// that go on (scene-channels.ts) and stays with its people; the planner's sequences cut between them meanwhile
// (broadcast-sequences.ts). With nobody awake there is no scene, and the director's own programme (WorldDirector.ts) is on.
// Plain data, no page, no clock of its own; WorldBroadcast.ts asks through scene-stay.ts.
import { stillOn, type Scene } from './scene-channels.ts';

export const SCENE = {
  /** A scene is followed this long (s): at least, at most, and what each further one who takes part, talk, and each line of the last
   *  `lately` s (up to `lines`) adds. With nothing else going on it is followed on. */
  least: 45, most: 120, /** With nothing going on: a longer, calm look at somebody awake. */ still: 75, person: 15, talk: 15, line: 4, lines: 5, lately: 30,
  /** Somebody takes part who said something this long ago at most (s: a mind thinks between two lines), or did something; who walks too, but
   *  that alone begins no scene while anybody does more. */
  said: 20, did: 10,
  /** Before `least` a pause ends nothing: only when its people have parted, gone or fallen asleep is it over. After that also when nobody
   *  of it takes part. It is left so much later (s). */
  after: 5,
  /** It is left once those who speak have said their line, and it was read: at most this long is waited (s). */
  finish: 12,
  /** One just begun is not gone to yet (s): people pass one another. (With none on screen nothing is waited for.) */
  settled: 2,
  /** Whoever was shown counts for less for so long (s), by so much at first; the scene left is not gone back to while there is another. */
  again: 180, less: 3.5,
  /** So does a place (`near` m round it) for so long after, by up to `stale` once it has been on screen for a minute: one table is not the whole world. */
  seen: 600, stale: 3, near: 8,
  /** One alone is gone to once it has been at it for so long (s), and not while it only walks by: a visit of a few seconds is none. What is on
   *  screen goes on meanwhile, up to twice its time. */
  steady: 15,
  /** Who stands no further apart than this (m) has not parted, whatever they do in between: before `least` the scene goes on with them. */
  beside: 25,
  /** `least` is for a scene in which something happens, or did since it was gone to: a pause in it ends nothing. One in which nobody has done
   *  anything gives way to who talks or does something after so long (s); one alone who is busy, to some who have begun something together since, and talk. */
  idle: 10, alone: 30,
  /** A scene no picture is found of is not chosen again for so long (s), nor what else its people do. */
  barred: 90,
  /** The one thing a scene is left for before its time: so many who do something together, `times` as many as in the scene on screen, begun
   *  up to `fresh` s ago. Never because others begin to talk. */
  big: 5, times: 2, fresh: 20,
} as const;

/** What the page knows of one Soul now. `did`, `said`: when last it did something, began a line (s, -Infinity: never). */
export type Part = { /** And out of the water. */ awake: boolean; did: number; said: number; walks: boolean; p: readonly number[] };
export type People = (id: string) => Part | null;
/** How eventful a scene is: 4 they do something together and talk, 3 do something together, 2 talk, 1 one is busy or speaks,  .5 somebody walks,
 *  .3 some who are awake are together, .2 one is awake, 0 nobody. `of`: who takes part. `heat`: among equals, the more the better, under 1. */
export type Event = { rank: number; of: string[]; talks: boolean; heat: number };

const together = (s: Pick<Scene, 'key'>) => /^(activity|game|pair|ride|floor):/.test(s.key);
export function eventOf(s: Pick<Scene, 'key' | 'members'>, people: People, now: number, lines = 0): Event {
  const who = s.members.flatMap(id => { const p = people(id); return p?.awake ? [{ id, ...p }] : []; });
  const said = who.filter(p => now - p.said < SCENE.said), did = who.filter(p => now - p.did < SCENE.did), walk = who.filter(p => p.walks);
  const joint = together(s) ? who.length > 1 : did.length > 1, talks = said.length > 0 && who.length > 1;
  const of = (together(s) ? who : who.filter(p => said.includes(p) || did.includes(p))).map(p => p.id);
  const rank = joint ? talks ? 4 : 3 : talks ? 2 : of.length ? 1 : walk.length ? .5 : who.length > 1 ? .3 : who.length ? .2 : 0;
  return { rank, of: of.length ? of : (walk.length ? walk : who).map(p => p.id), talks, heat: .6 * Math.min(1, lines / 6) + .35 * Math.min(1, Math.max(0, who.length - 1) / 5) };
}
/** How long a scene is followed: the more who take part, talk and do, the longer (s). */
export const lengthOf = (e: Event, lines: number): number =>
  e.rank < 1 ? SCENE.still : Math.min(SCENE.most, SCENE.least + SCENE.person * Math.max(0, e.of.length - 1) + (e.talks ? SCENE.talk : 0) + SCENE.line * Math.min(SCENE.lines, lines));

/** A scene that was followed, for the record of a page (`__soulsScenes`): why it was left, and how many there were to choose from. */
export type Followed = { id: string; from: number; to: number | null; rank: number; people: string[]; key: string; why: string; others: number };

export class OneScene {
  /** The scene followed, or null. `leaving`: it is being left: what begins to be said now is not waited for. */
  on: string | null = null; leaving = false;
  readonly log: Followed[] = [];
  private since = 0; private length = 0; private rank = 0; private several = false;
  private quietAt: number | null = null; private apartAt: number | null = null; private wish: { at: number; why: string } | null = null;
  private readonly shown = new Map<string, number>(); private readonly heard = new Map<string, number[]>();
  reset(): void { this.on = null; this.leaving = false; this.quietAt = this.wish = null; this.shown.clear(); this.heard.clear(); this.steady.clear(); this.barred.clear(); this.at = null; this.places = []; }
  /** Whom no picture was found of, and until when they are not gone to; where the scene is, or was last. */
  private readonly barred = new Map<string, number>(); private at: readonly number[] | null = null;
  /** The scene followed could not be filmed: it is given up. */
  giveUp(members: readonly string[], now: number): void { for (const id of members) this.barred.set(id, now + SCENE.barred); this.end(now, 'not to be filmed'); }
  /** These were on screen now, by whatever choice. */
  saw(ids: readonly string[], now: number): void { for (const id of ids) this.shown.set(id, now); }
  /** Who did something together already when the scene on screen was chosen. */
  private joint = new Set<string>();
  /** Since when each scene has somebody at something who does not only walk. */
  private readonly steady = new Map<string, number>();
  /** Where the camera was, until when, and for how long in all (s). */
  private places: { p: readonly number[]; at: number; s: number }[] = [];
  private placeOf(p: readonly number[], now: number) { return this.places.filter(x => now - x.at < SCENE.seen && Math.hypot(x.p[0]! - p[0]!, x.p[2]! - p[2]!) < SCENE.near).sort((a, b) => b.at - a.at)[0] ?? null; }
  private sawPlace(p: readonly number[], now: number): void {
    const was = this.placeOf(p, now); if (was) { was.s += Math.min(1, Math.max(0, now - was.at)); was.at = now; return; }
    this.places = this.places.filter(x => now - x.at < SCENE.seen); this.places.push({ p: [...p], at: now, s: 0 });
  }
  /** How little new a scene is: its people, and its place. */
  private known(s: Scene, now: number): number {
    const who = s.members.reduce((n, id) => n + Math.max(0, 1 - (now - (this.shown.get(id) ?? -Infinity)) / SCENE.again), 0) / s.members.length, at = this.placeOf(s.place, now);
    return SCENE.less * who + (at ? SCENE.stale * (1 - (now - at.at) / SCENE.seen) * Math.min(1, at.s / 60) : 0);
  }
  private lines(ids: readonly string[], people: People, now: number): number {
    let n = 0;
    for (const id of ids) {
      const at = people(id)?.said ?? -Infinity, all = (this.heard.get(id) ?? []).filter(t => now - t < SCENE.lately);
      if (now - at < SCENE.lately && !all.some(t => Math.abs(t - at) < .6)) all.push(at);
      if (all.length) this.heard.set(id, all); else this.heard.delete(id);
      n += all.length;
    }
    return n;
  }
  /** The scene to follow now. `talking(since)`: somebody on screen is in a line begun before `since`, or its words are still being read;
   *  `first`: who is on screen as it begins. */
  pick(scenes: readonly Scene[], people: People, now: number, talking: (since: number) => boolean, first: string | null = null): string | null {
    const all = scenes.map(s => { const lines = this.lines(s.members, people, now); return { s, lines, e: eventOf(s, people, now, lines) }; });
    for (const [id, until] of this.barred) if (until <= now) this.barred.delete(id);
    const open = all.filter(x => x.s.id === this.on || !x.s.members.every(id => this.barred.has(id)));
    const busy = open.filter(x => x.e.rank >= 1), choose = (busy.length ? busy : open.filter(x => x.e.rank > 0)).filter(x => this.on === null || now - x.s.born >= SCENE.settled);
    // (among equals the one where more is said)
    const worth = (x: typeof all[number]) => x.e.rank + x.e.heat - this.known(x.s, now);
    const best = (from: typeof all) => from.reduce<typeof all[number] | null>((a, b) => a && (worth(a) > worth(b) || worth(a) === worth(b) && a.s.born <= b.s.born) ? a : b, null);
    for (const x of all) if (x.e.rank < 1 || x.s.members.every(id => people(id)?.walks)) this.steady.delete(x.s.id); else if (!this.steady.has(x.s.id)) this.steady.set(x.s.id, now);
    for (const id of this.steady.keys()) if (!all.some(x => x.s.id === id)) this.steady.delete(id);
    // (its people are in other scenes now and still beside each other: the one with most of them is it; after `least` only with two of them or more)
    const of = this.log.at(-1)?.people ?? [], held = now - this.since < SCENE.least, by = (x: typeof all[number]) => x.s.members.filter(id => of.includes(id)).length;
    const left = all.find(x => x.s.id === this.on);
    const apart = this.on !== null && (!left || this.several && left.s.members.length < 2); this.apartAt = apart ? this.apartAt ?? now : null;
    // (while one of them is left, the picture that has just come and the line that is being said have their time first)
    if (apart && !(left && now - this.apartAt! < SCENE.finish && talking(this.apartAt!))) {
      const at = this.at, to = all.filter(x => x.e.rank > 0 && by(x) >= (held && !left ? 1 : 2) && (!at || Math.hypot(x.s.place[0]! - at[0]!, x.s.place[2]! - at[2]!) < SCENE.beside)).sort((a, b) => by(b) - by(a))[0]; if (to) this.becomes(to.s.id);
    }
    // (some who have begun something together since this one was gone to, and talk)
    const begun = (x: typeof all[number] | null) => x?.e.rank === 4 && !this.joint.has(x.s.id);
    const cur = this.on === null ? null : all.find(x => x.s.id === this.on) ?? null, others = choose.filter(x => x.s.id !== this.on);
    const worthy = others.filter(x => x.e.rank >= 2 || busy.length === 0 || now - (this.steady.get(x.s.id) ?? now) >= SCENE.steady);
    if (this.on !== null) {
      if (cur) {
        this.sawPlace(cur.s.place, now); this.at = [...cur.s.place];
        // (its length grows while it grows, and does not shrink in a pause)
        this.length = Math.max(this.length, lengthOf(cur.e, cur.lines)); this.rank = Math.max(this.rank, cur.e.rank); if (cur.s.members.length > 1) this.several = true;
        const on = this.log.at(-1); if (on) { on.rank = this.rank; on.others = Math.max(on.others, others.length); for (const id of cur.e.of) if (!on.people.includes(id)) on.people.push(id); }
      }
      const age = now - this.since, near = !!cur && cur.s.members.length > 1;
      // (they go on together, on foot say: the same scene)
      // (nor have they parted who stand beside each other still, each for himself a moment: they fetch the rackets and go to the two ends of a court, say)
      const beside = this.several && held && !!cur && !near && scenes.some(x => x.id !== this.on && x.members.some(id => of.includes(id)) && Math.hypot(x.place[0]! - cur.s.place[0]!, x.place[2]! - cur.s.place[2]!) < SCENE.beside);
      // (a scene is its people and their place, not the last line: a pause ends it only after `least`)
      const there = !!cur && stillOn(cur.s, now) && (!this.several || near || beside), awake = !!cur && cur.e.rank >= (near ? .3 : .2);
      const over = !there || !(held ? awake : beside || cur!.e.rank >= (this.rank < 1 ? .2 : near ? .5 : 1));
      this.quietAt = over ? this.quietAt ?? now : null;
      const large = others.find(x => x.e.rank >= 3 && x.e.of.length >= SCENE.big && x.e.of.length >= SCENE.times * (cur?.e.of.length ?? 0) && now - x.s.born < SCENE.fresh);
      // (nobody of it is in the world any more: nothing to wait for)
      const nobody = of.length > 0 && !of.some(id => people(id));
      const why = this.quietAt !== null && (nobody || now - this.quietAt >= SCENE.after) ? cur && near ? 'over' : 'gone' : large ? 'big' : age >= this.length * (worthy.length ? 1 : 2) ? 'time' : this.rank < 1 && age >= SCENE.idle && busy.length && worthy.length || this.rank < 2 && age >= SCENE.alone && begun(best(worthy)) ? 'somebody busy' : null;
      // (nothing else goes on: it is followed on, and with nothing left of it the director has the camera)
      if (!why || !others.length && !(this.quietAt !== null && why !== 'time' && (!cur || cur.e.rank === 0))) { this.wish = null; this.leaving = false; if (cur) this.saw(cur.s.members, now); return this.on; }
      this.wish ??= { at: now, why }; this.leaving = true; if (cur) this.saw(cur.s.members, now);
      if (now - this.wish.at < SCENE.finish && talking(this.wish.at)) return this.on;
      this.end(now, this.wish.why);
    }
    const next = (first !== null ? choose.find(x => x.s.members.includes(first) && !others.some(o => o.e.rank > x.e.rank + 1)) : null) ?? best(worthy.length ? worthy : others);
    if (next) {
      this.on = next.s.id; this.since = now; this.length = lengthOf(next.e, next.lines); this.rank = next.e.rank; this.several = next.s.members.length > 1; this.joint = new Set(all.filter(x => x.e.rank >= 3).map(x => x.s.id));
      this.log.push({ id: next.s.id, from: now, to: null, rank: next.e.rank, people: [...next.e.of], key: next.s.key, why: '', others: others.length - 1 }); if (this.log.length > 400) this.log.shift();
    }
    return this.on;
  }
  /** Its people are all in another scene now: that one is it. */
  becomes(id: string): void { this.on = id; }
  /** It is over, or somebody else chooses now. */
  end(now: number, why: string): void {
    const on = this.log.at(-1); if (this.on !== null && on && on.to === null) { on.to = now; on.why = why; }
    this.on = null; this.leaving = false; this.quietAt = this.wish = null;
  }
}
