// #10945: the scenes of a world at one moment, and what each is worth to a viewer, for the directors beside this file. A scene is some
// Souls joined by a talk, an activity, a thing handed over or a ride, or who do something side by side; or one Soul; or idle Souls who
// stand together. What a scene is worth comes from facts alone, never from the name of a kind: how many take part, whether they
// do something or only sit and stand, whether anybody spoke or moved lately, and for how long nothing new has happened.
// Plain data in and out: no page, no clock. Times are the world's, in seconds.
import type { Happening, Happenings } from '../happenings.ts';
import { lively, share, type Span } from './lively.ts';

/** What the page knows of a body. `node`: its id in the world's facts; `ride`: the moving thing that holds it. */
export type SceneBody = { id: string; node: string; p: readonly number[]; asleep?: boolean; ride?: string | null };
/** Something in a scene that began: together, or by one Soul at a thing (`target`). */
export type Begun = { id: string; at: number; who: readonly string[]; target: string | null; together: boolean; talk: boolean };
export type Scene = {
  /** Every Soul in it, who does most first. */
  members: string[];
  /** Those who do something; everybody where nobody does. */
  core: string[];
  worth: number;
  /** The most any one of them does (`DOING`), and the least that counts as doing something is `DOING.way`. */
  level: number;
  begun: Begun[];
  /** All of an activity one of them is on the way to, or in: those already there too. */
  kin: string[];
  /** One of them has joined others for something that has not begun yet. */
  soon: boolean;
  /** Who spoke or moved last. */
  lead: string;
  /** Who speaks or moves now, and for a second more where that is known: who speaks first. */
  acts: string[]; /** Who is in the middle of a line. */ speaks: string[];
  /** When it last stirred (now, where it does): one of those who are in it spoke, walked, rode, moved with more than their eyes, or something
   *  began, ended, was joined or left in it. Who sits, stands or looks on stirs nothing, whatever they have joined; nor does who only sits down
   *  or gets up, nor anybody who only passes. Small movements in company, a sip, a nod, count only where they fill enough of the time (lively.ts). */
  stirred: number;
  /** When somebody in it last spoke (now, where somebody does); -Infinity: not lately. */
  said: number;
  /** Somebody in it has just begun an act that may last, or be over in a moment. */
  starts: boolean;
  /** When something new was last seen or heard of it. */
  news: number;
  /** For how long nobody has said a word, where all they do is sit after a talk that may go on; null: they do more than that. */
  quiet: number | null;
  /** Until when somebody is in the middle of a line or a movement; null: nobody is, or nobody can say till when. */
  until: number | null;
  /** It is over by then for certain (every thing done in it ends); null: not known. */
  ends: number | null;
};

/** What one Soul does: `idle` sits or stands; `way` walks, or does something over in a moment; `does` something of its own or with
 *  others; `pause` its talk has fallen quiet and nobody has left; `stirs` it speaks or moves in what it does with others. */
export const DOING = { asleep: .05, idle: .5, way: 1, pause: 1.8, does: 2, stirs: 3 };
/** Who joined others for something is about to begin it, for SOON s after the last of them joined. Under BRIEF s a thing is over before a viewer has found it. Who moved within STIR s, or spoke within TALK s, still stirs. People at a table are
 *  silent for up to PAUSE s and go on. A line to nobody by name, with a Soul within NEAR m, may open a talk: the two are watched for OPENS s. A thing handed over is on for GIVE s. Who talks again within
 *  SAME s goes on with the talk they were in: it began when they first came into it. */
export const BRIEF = 4, SOON = 60, STIR = 10, TALK = 25, PAUSE = 30, OPENS = 12, GIVE = 3, SAME = 60;
/** Side by side: within NEAR m, on one floor; no more than CROWD Souls are one scene for that reason alone. Members of an activity who are farther
 *  than REACH m from its middle are still on their way. */
export const NEAR = 3.5, FLOOR = 2.5, CROWD = 8, REACH = 12;
/** Interest falls to LEAST while nothing new happens, half of the way every HALF s. */
export const LEAST = .6, HALF = 25;

const S = 1e6;
/** Whether more of a body moves than its eyes (where nobody says what moves: yes). */
const bodily = (x: Happening) => !x.limbs || x.limbs.some((l) => !/(^|:)eyes$/.test(l));
export class Scenes {
  /** Who was in each activity when last asked, when that last changed, and whether it grew. */
  private crews = new Map<string, { who: string; n: number; more: boolean; at: number }>();
  /** What holds each Soul that is held, and since when (from the first look on: long ago). */
  private holds = new Map<string, { thing: string; at: number }>(); private looked = false;
  /** Since when each Soul has been in talk after talk, and when it last was. */
  private talks = new Map<string, { at: number; last: number }>();
  /** When small movements last made the company of each Soul lively, and whether they do now. */
  private small = new Map<string, { at: number; on: boolean }>();
  reset(): void { this.small.clear(); this.talks.clear(); this.crews.clear(); this.holds.clear(); this.looked = false; }

  at(h: Pick<Happenings, 'now' | 'over'>, t: number, bodies: readonly SceneBody[]): Scene[] {
    const n = bodies.length, level = new Float64Array(n), stir = new Float64Array(n).fill(-Infinity), spoke = new Float64Array(n).fill(-Infinity), news = new Float64Array(n).fill(-Infinity), kin = new Map<number, Set<string>>(), soon = new Set<number>(), joint = new Uint8Array(n), walks = new Uint8Array(n);
    /** When each last stirred; last made a movement too short to count by itself; and all their movements of late. */
    const life = new Float64Array(n).fill(-Infinity), short = new Float64Array(n).fill(-Infinity), moved: Span[][] = bodies.map(() => []), starts = new Uint8Array(n), works = new Uint8Array(n), acts = new Uint8Array(n), lives = (i: number, at: number) => { if (at <= t && at > life[i]) life[i] = at; };
    const up = new Int32Array(n), size = new Int32Array(n).fill(1), index = new Map<string, number>(), begun: (Begun & { of: number })[] = [], until = new Float64Array(n), ends = new Float64Array(n);
    for (let i = 0; i < n; i++) { index.set(bodies[i].node, i); up[i] = i; level[i] = bodies[i].asleep ? DOING.asleep : bodies[i].ride ? DOING.does : DOING.idle; if (level[i] >= DOING.does) ends[i] = Infinity; }
    const root = (i: number) => { while (up[i] !== i) i = up[i] = up[up[i]]; return i; };
    const join = (a: number, b: number) => { const x = root(a), y = root(b); if (x !== y) { up[y] = x; size[x] += size[y]; } };
    const far = (a: number, b: number) => { const p = bodies[a].p, q = bodies[b].p; const x = p[0] - q[0], z = p[2] - q[2]; return Math.abs(p[1] - q[1]) > FLOOR ? Infinity : Math.sqrt(x * x + z * z); };
    const raise = (i: number, v: number) => { if (v > level[i]) level[i] = v; };
    const heard = (i: number, at: number) => { if (at <= t && at > news[i]) news[i] = at; };
    const here = (x: Happening) => { const out: number[] = []; for (const b of x.who) { const i = index.get(b); if (i !== undefined) out.push(i); } return out; };
    const s = (us: number | null) => us === null ? -Infinity : us / S;
    /** Till when a Soul goes on with what it does: the longest of its things. */
    const goes = (i: number, end: number) => { if (end > ends[i]) ends[i] = end; };
    const known = (x: Happening) => x.ended ? x.ended.at / S : x.ends.sure === 'known' ? x.ends.at! / S : Infinity;
    const together = (who: number[], v: number, x: Happening, from: number) => {
      for (const i of who) { raise(i, v); joint[i] = 1; goes(i, known(x)); heard(i, from); lives(i, from); if (i !== who[0]) join(who[0], i); }
      if (who.length > 1 && Number.isFinite(from)) begun.push({ id: x.id, at: x.what === 'talk' ? talking(who, from, true) : from, who: who.map((i) => bodies[i].id), target: x.target, together: true, talk: x.what === 'talk', of: who[0] });
    };
    /** Who said something lately; when the activity a Soul was in to its end was over: its last round of that movement is no doing of its own. */
    const said = new Set<number>(), done = new Float64Array(n).fill(-Infinity);
    /** When a talk of these began: for its latest comer. */
    const talking = (who: number[], at: number, on: boolean): number => {
      let from = -Infinity;
      for (const i of who) { let x = this.talks.get(bodies[i].id); if (!x || at - x.last > SAME) this.talks.set(bodies[i].id, x = { at, last: at }); if (on) x.last = t; if (x.at > from) from = x.at; }
      return from;
    };
    const now = h.now(t * S), over = h.over((t - PAUSE) * S, t * S);
    /** Who is in one movement of BRIEF s or more, or has made movement after movement for so long: more than sitting down or picking up. */
    const long = new Uint8Array(n);
    for (const x of now) if (x.what === 'move' && (known(x) - s(x.since) >= BRIEF || t - s(x.since) >= BRIEF)) for (const i of here(x)) long[i] = 1;
    for (const x of now) if (x.what === 'walk') for (const i of here(x)) { walks[i] = 1; lives(i, t); raise(i, DOING.way); goes(i, known(x)); heard(i, s(x.since)); }
    // one who has just got on a thing that moves has begun something
    for (let i = 0; i < n; i++) {
      const b = bodies[i], thing = b.ride;
      if (!thing) { this.holds.delete(b.id); continue; }
      let x = this.holds.get(b.id); if (x?.thing !== thing) this.holds.set(b.id, x = { thing, at: this.looked ? t : -Infinity });
      heard(i, x.at); lives(i, t); if (x.at > -Infinity) begun.push({ id: thing, at: x.at, who: [b.id], target: thing, together: false, talk: false, of: i });
    }
    this.looked = true;
    for (const [id, x] of this.talks) if (t - x.last > SAME) this.talks.delete(id);
    for (const [id, x] of this.small) if (t - x.at > SAME) this.small.delete(id);
    if (this.holds.size > n) { const there = new Set(bodies.map((b) => b.id)); for (const id of this.holds.keys()) if (!there.has(id)) this.holds.delete(id); }
    // what was over lately: a word or a movement still counts for a while; what ended is news; a talk that fell quiet may go on
    for (const { happening: x, at } of over) {
      const who = here(x), end = at / S;
      if (!who.length) continue;
      if (x.what === 'walk') for (const i of who) lives(i, end);
      if (x.what === 'line') for (const i of who) lives(i, end);
      if (x.what === 'move' && bodily(x)) for (const i of who) if (moved[i].push([s(x.since), end]), end - s(x.since) >= BRIEF) lives(i, end); else short[i] = Math.max(short[i], end);
      if (x.what === 'line' || x.what === 'move') { if (x.what === 'line' || end - s(x.since) >= 1) for (const i of who) { if (x.what === 'line') { if (t - end <= OPENS) said.add(i); spoke[i] = Math.max(spoke[i], end); heard(i, s(x.since)); } else stir[i] = Math.max(stir[i], end); } }
      else if (x.what === 'give') { if (t - end < GIVE) together(who, DOING.way, x, end); }
      else if (x.what === 'talk' && !x.ended) {
        const quiet = end - 8; // (happenings.ts TALK_QUIET_US after its last line)
        for (const i of who) heard(i, quiet);
        if (who.length > 1 && t - quiet < PAUSE && !who.some((i) => walks[i] || far(i, who[0]) > REACH)) for (const i of who) { raise(i, DOING.pause); joint[i] = 1; ends[i] = Infinity; join(who[0], i); }
        if (who.length > 1 && x.since !== null) begun.push({ id: x.id, at: talking(who, s(x.since), false), who: who.map((i) => bodies[i].id), target: null, together: true, talk: true, of: who[0] });
      } else if ((x.what === 'act' || x.what === 'activity' || x.what === 'talk') && x.begun !== null && end - s(x.begun) >= BRIEF) for (const i of who) { heard(i, end); if (x.what !== 'talk') lives(i, end); if (x.what === 'activity') done[i] = Math.max(done[i], end); }
    }
    for (const x of now) {
      const who = here(x);
      if (!who.length) continue;
      const began = s(x.begun), brief = (x.what === 'act' && t - began < BRIEF && !who.some((i) => long[i])) || known(x) - (began === -Infinity ? s(x.since) : began) < BRIEF;
      if (x.what === 'line' || x.what === 'move') {
        const end = known(x), more = end - s(x.since) >= 1;
        for (const i of who) {
          if (x.what === 'line') lives(i, t); else if (bodily(x)) { moved[i].push([s(x.since), t]); if (long[i]) lives(i, t); else short[i] = t; }
          if (end - t >= 1 && (x.what === 'line' || (more && bodily(x)))) acts[i] = Math.max(acts[i], x.what === 'line' ? 2 : 1);
          if (x.what === 'line') { spoke[i] = t; said.add(i); } else if (more) stir[i] = t;
          if (Number.isFinite(end)) until[i] = Math.max(until[i], end);
          raise(i, x.what === 'move' && (brief || done[i] > s(x.since)) ? DOING.way : DOING.does); goes(i, end);
          if (x.what === 'line' || !brief) heard(i, s(x.since));
        }
      } else if (x.what === 'act') {
        const on = x.begun !== null && began <= t;
        for (const i of who) {
          raise(i, on && !brief ? DOING.does : DOING.way); goes(i, known(x)); heard(i, on ? began : s(x.since)); if (on && bodily(x)) if (!brief) { lives(i, began); works[i] = 1; } else if (known(x) - began >= BRIEF) starts[i] = 1;
          if (on && !brief && Number.isFinite(began)) begun.push({ id: x.id, at: began, who: [bodies[i].id], target: x.target, together: false, talk: false, of: i });
        }
      } else if (x.what === 'talk') together(who, DOING.does, x, s(x.since));
      else if (x.what === 'activity') {
        const names = x.who.join(), was = this.crews.get(x.id), on = x.begun !== null && began <= t;
        if (was?.who !== names) this.crews.set(x.id, { who: names, n: x.who.length, more: !!was && x.who.length > was.n, at: was ? t : on ? began : s(x.since) });
        // (who has joined and is still far off is on the way there: no part of the picture yet)
        const mid = [0, 2].map((k) => { const v = who.map((i) => bodies[i].p[k]).sort((a, b) => a - b); return v[v.length >> 1]; });
        const at = who.filter((i) => Math.hypot(bodies[i].p[0] - mid[0], bodies[i].p[2] - mid[1]) <= REACH);
        together(at, on && !brief ? DOING.does : DOING.way, x, on ? began : s(x.since));
        const crew = this.crews.get(x.id)!, all = new Set(who.map((i) => bodies[i].id));
        for (const i of at) { heard(i, crew.at); lives(i, crew.at); }
        for (const i of who) { kin.set(i, all); if (!on && who.length > 1 && t - (crew.at > -Infinity ? crew.at : s(x.since)) < SOON) soon.add(i); }
        if (crew.more && at.length > 1) begun.push({ id: x.id, at: crew.at, who: at.map((i) => bodies[i].id), target: null, together: true, talk: false, of: at[0] });
      }
    }
    // one at work is busy by what is seen to move, a short movement too, not by how long the act goes on: after its first touch most only wait (a workbench, an easel). In company short movements count once they fill enough of the time, as for the rest (below)
    for (let i = 0; i < n; i++) if (works[i] && !joint[i]) lives(i, short[i]);
    for (const i of said) if (!joint[i] && !walks[i]) {
      let k = -1, d = NEAR;
      for (let j = 0; j < n; j++) if (j !== i && !walks[j] && !bodies[j].asleep) { const e = far(i, j); if (e <= d) { d = e; k = j; } }
      if (k >= 0) for (const j of [i, k]) { raise(j, DOING.pause); joint[j] = 1; goes(j, Infinity); join(i, j); }
    }
    for (const id of this.crews.keys()) if (!now.some((x) => x.id === id)) this.crews.delete(id);
    // the same ride, then side by side: those who do something, then the idle beside them, then the idle beside one another
    const rides = new Map<string, number>();
    for (let i = 0; i < n; i++) { const r = bodies[i].ride; if (r) { const a = rides.get(r); if (a === undefined) rides.set(r, i); else join(a, i); } }
    const does: number[] = [], rest: number[] = [];
    for (let i = 0; i < n; i++) if (!bodies[i].ride) { if (level[i] >= DOING.pause) does.push(i); else if (!walks[i] && level[i] < DOING.way) rest.push(i); }
    const xs = Float64Array.from(bodies, (b) => b.p[0]);
    const beside = (a: number, b: number) => { if (far(a, b) <= NEAR && root(a) !== root(b) && size[root(a)] + size[root(b)] <= CROWD) join(a, b); };
    const pairs = (l: number[]) => { l.sort((a, b) => xs[a] - xs[b]); for (let a = 0; a < l.length; a++) for (let b = a + 1; b < l.length && xs[l[b]] - xs[l[a]] <= NEAR; b++) beside(l[a], l[b]); };
    pairs(does);
    const alone: number[] = [];
    for (const i of rest) { let best = -1, d = NEAR; for (const a of does) { const e = far(i, a); if (e <= d) { d = e; best = a; } } if (best >= 0) join(best, i); else alone.push(i); }
    pairs(alone);

    const own = new Float64Array(n), sets = new Map<number, number[]>();
    for (let i = 0; i < n; i++) {
      own[i] = joint[i] && ((level[i] >= DOING.does && t - stir[i] <= STIR) || (level[i] >= DOING.pause && t - spoke[i] <= TALK)) ? DOING.stirs : level[i];
      const r = root(i), l = sets.get(r); if (l) l.push(i); else sets.set(r, [i]);
    }
    const out: Scene[] = [], of = new Map<number, Scene>();
    for (const [r, l] of sets) {
      l.sort((a, b) => own[b] - own[a] || Math.max(stir[b], spoke[b]) - Math.max(stir[a], spoke[a]) || (bodies[a].id < bodies[b].id ? -1 : 1));
      let sum = 0, stirred = -Infinity, last = -Infinity, word = -Infinity, does = false, end = -Infinity, mid = -Infinity, lead = l[0];
      const most = own[l[0]], core = most >= DOING.way ? l.filter((i) => own[i] >= DOING.way) : l;
      l.forEach((i, k) => { sum += own[i] / (k + 1); if (news[i] > last) last = news[i]; if (until[i] > t && until[i] > mid) mid = until[i]; if (level[i] >= DOING.does) does = true; if (spoke[i] > word) word = spoke[i]; });
      for (const i of core) { if (life[i] > stirred) stirred = life[i]; if (ends[i] > end) end = ends[i]; if (spoke[i] > spoke[lead] || (spoke[i] === spoke[lead] && stir[i] > stir[lead])) lead = i; }
      // (who is in company: small movements count once they fill enough of the time)
      const with_ = core.filter((i) => joint[i]), ids = with_.map((i) => bodies[i].id);
      if (with_.length) {
        const was = ids.map((id) => this.small.get(id)).filter((x) => x !== undefined), on = lively(share(with_.flatMap((i) => moved[i]), t), was.some((x) => x.on));
        const at = Math.max(...was.map((x) => x.at), on ? Math.max(...with_.map((i) => short[i])) : -Infinity);
        if (at > -Infinity) for (const id of ids) this.small.set(id, { at, on });
        if (at <= t && at > stirred) stirred = at;
      }
      const fresh = LEAST + (1 - LEAST) * .5 ** (Math.max(0, t - last) / HALF);
      const sc: Scene = { members: l.map((i) => bodies[i].id), core: core.map((i) => bodies[i].id), worth: sum * fresh, level: most, begun: [], kin: [...new Set(core.flatMap((i) => [...kin.get(i) ?? []]))], soon: l.some((i) => soon.has(i)), lead: bodies[lead].id, acts: l.filter((i) => acts[i]).sort((a, b) => acts[b] - acts[a]).map((i) => bodies[i].id), speaks: l.filter((i) => spoke[i] === t).map((i) => bodies[i].id), stirred, said: word, starts: l.some((i) => starts[i]), news: last, quiet: !does && level[l[0]] === DOING.pause ? t - word : null, until: mid > t ? mid : null, ends: most >= DOING.way && Number.isFinite(end) && end > t ? end : null };
      out.push(sc); of.set(r, sc);
    }
    for (const { of: i, ...b } of begun) of.get(root(i))!.begun.push(b);
    return out;
  }
}
