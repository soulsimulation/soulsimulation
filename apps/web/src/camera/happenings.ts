// #10941: what is going on in the world, for the camera: what each Soul and each group is doing, since when, whether and when it
// ends, how it ended, and what is announced. It observes only, needs no browser, and knows no clock of its own: every question
// names the world time (µs) it is asked of. The page's records run ahead of its picture by 0.6 to 1.1 s, so ask of the picture's time and
// what ends or begins just after it is known already.
//
//   const h = new Happenings(hears); // `hears(speaker, reach mm, to)`: the bodies a line said aloud to `to` (or null) reaches now
//                                    // (WorldFacts has it); without it, a line reaches the one it names and nobody else
//   h.snapshot(s);                 // the whole state as the page first has it (or has it again), with the events of the parts it stands for
//   h.part(p);                     // each part, in order: its events (`told`, v2-engine/source/told-record.ts), its nodes, what it removed
//
//   h.now(t)                       // what goes on at t
//   h.begun(since, t)              // what began after `since`, up to t
//   h.over(since, t)               // what ended after `since`, up to t, and how
//   h.next(t, within)              // what is known, or fairly guessed, to end or begin after t, within so long; soonest first
//   h.announced(t)                 // who is asked to what, who is on the way to what
//   h.of(body, t)                  // what goes on at t that this body takes part in
import { USES, type NodeRec } from '../v2-engine/source/source.ts';
import { isTalk, type Told } from '../v2-engine/source/told-record.ts';

const S = 1_000_000;
/** A public talk is over when nobody of it has spoken for this long since its last line's end (µs), or when one walks off. The
 *  world cannot say it: minds decide to go on. A line that names nobody is answered within the same time. */
export const TALK_QUIET_US = 8 * S;
/** What has ended is kept this long. */
export const KEEP_US = 60 * S;
/** A walk's latest end is its route's time, plus half of that again (at least 5 s), plus 15 s (worldd acts.rs `walk_span`). */
const WALK_LEAST_US = 5 * S, WALK_MORE_US = 15 * S;
/** A move planned longer than this is a repeated one (a dance): its plan is the latest it can end (sim forms/mod.rs `REWRITE_US`). */
const LONG_MOVE_US = 12 * S;
/** A move of the same name goes on when the next begins so soon after it (a dance's next round, on the beat). */
const GOES_ON_US = 2.5 * S;

/** `walk` a way on foot · `act` a use of a thing or a gesture, its walk there included · `move` one movement of it · `seat` sitting or
 *  lying · `line` one line said aloud · `talk` lines that answer one another · `turn` something said in private, at one moment: by the
 *  first of `who`, among them all; its words, its length and the talk it is of are not told · `offer` an invitation · `activity` a joint
 *  one, a private talk never · `give` a thing handed over, at one moment. */
export type What = 'walk' | 'act' | 'move' | 'seat' | 'line' | 'talk' | 'turn' | 'offer' | 'activity' | 'give';
/** When it ends. `known`: at `at`, unless it is cut. `guess`: about `at`. `open`: the world doesn't know either. `by`: the latest it
 *  goes on if nothing more is told of it, null when there is none. */
export type Ends = { sure: 'known' | 'guess' | 'open'; at: number | null; by: number | null };
export type Happening = {
  /** Its own for as long as it is kept. */
  id: string;
  what: What;
  /** Plain name of the move, of the kind of activity or offer (`wave`, `dance`); null while not known. */
  name: string | null;
  /** The bodies that do it: a talk's speakers and those spoken to, an activity's members, an offer's asker. */
  who: string[];
  /** The body or thing walked to, used, aimed at, offered or given; whom a line is said to. */
  target: string | null;
  /** Null: since before the page looked. */
  since: number | null;
  /** When what it is for began: an act's first move after the walk there, a seat's first touch, an activity's start. Null: not yet, or
   *  not told. */
  begun: number | null;
  ends: Ends;
  /** As told, or as worked out for a talk; null while nothing says so. It may lie ahead of the picture. Of an offer only `over`. */
  ended: { at: number; how: string } | null;
  /** An offer: those asked who have not answered. */
  asked?: string[];
};
/** What is announced: `offer` those in `who` are asked; `use` one walks to the thing it will use; `reach` one walks to a body or thing;
 *  `join` one who joined the activity `of` is still on the way. `at`: about when, null when not known. */
export type Announced = { what: 'offer' | 'use' | 'reach' | 'join'; who: string[]; target: string | null; at: number | null; of: Happening };
export type Over = { happening: Happening; at: number; how: string };
export type Next = { happening: Happening; what: 'begins' | 'ends'; at: number; sure: 'known' | 'guess' };

type Node = Pick<NodeRec, 'id' | 'kind'> & Partial<Pick<NodeRec, 'parent' | 'slot' | 'soul' | 'links' | 'crewMembers' | 'fields'>>;
/** What it needs of a part (v2-engine/source `PartRec`); a recording gives the same. */
export type PartLike = { from?: number; to: number; nodes: readonly Node[]; removed: readonly string[]; told?: readonly Told[] };

const plain = (name: string) => name.split('@')[0].split(':').pop() || null;
const plainOr = (name: string) => plain(name) ?? name;
const open = (by: number | null = null): Ends => ({ sure: 'open', at: null, by });
const at = (t: number): Ends => ({ sure: 'known', at: t, by: t });
/** When it is over, as far as told: Infinity while nothing says so. */
export const endOf = (h: Happening): number => h.ended?.at ?? h.ends.by ?? Infinity;
/** How it ended: as told, else by itself. */
const howOf = (h: Happening): string => h.ended?.how ?? (h.ends.sure === 'known' ? 'done' : h.what === 'talk' ? 'quiet' : h.what === 'offer' ? 'over' : 'timed-out');
const goes = (h: Happening, t: number) => (h.since ?? -Infinity) <= t && t < endOf(h);

export class Happenings {
  /** Goes up with every snapshot and part. */
  version = 0;
  /** How far the world has been told (µs); null before the first part. */
  to: number | null = null;
  private all = new Map<string, Happening>();
  private n = 0;
  /** The acts done to their end, by name: for who reads what was done (the world's log), no happening of their own. */
  private acts: Extract<Told, { t: 'done' }>[] = [];
  private walks = new Map<string, Happening>();
  /** Each body's seat, and the one it moved over from. */
  private seats = new Map<string, Happening>();
  private leftSeats = new Map<string, Happening>();
  /** The latest act and move of each run, by body and run; the latest act of each body. */
  private runs = new Map<string, Happening>();
  private moves = new Map<string, Happening>();
  private lastAct = new Map<string, Happening>();
  /** A deadline told just before the start it is for. */
  private due = new Map<string, { at: number; by: number }>();
  private talks: Happening[] = [];
  /** The lines said lately, and whom each reached: one who answers begins a talk with its speaker, or comes into theirs. */
  private lines: { body: string; to: string | null; until: number; reached: ReadonlySet<string> }[] = [];
  private readonly hears: (speaker: string, reach: number, to: string | null) => Iterable<string>;
  private offers = new Map<string, Happening>();
  private groups = new Map<string, Happening>();
  /** When each member joined, by activity. */
  private joined = new Map<string, Map<string, number>>();

  constructor(hears: (speaker: string, reach: number, to: string | null) => Iterable<string> = (_speaker, _reach, to) => to ? [to] : []) { this.hears = hears; }

  /** The whole state. What was told of and is not in it is over. `told`: the events of the parts it stands for, up to `to`; unless they are
   *  `all` since the last part, every walk and gesture from before them is over too. Who hears a line in them is taken by where the bodies
   *  are in this state. */
  snapshot(s: { nodes: readonly Node[]; removed: readonly string[]; told?: { rows: readonly Told[]; to: number; all: boolean } }): void {
    const crews = new Set<string>(), uses = new Map<string, string>(), here = new Set<string>(), seated = new Map<string, string | null>();
    for (const n of s.nodes) {
      here.add(n.id);
      if (n.crewMembers && !isTalk(n.kind)) crews.add(n.id);
      if (n.slot !== null && n.slot !== undefined) seated.set(n.id, n.parent ?? null);
      if (n.soul || plain(n.kind) === 'body') for (const [type, other] of n.links ?? []) if (USES.has(type.split('@')[0])) uses.set(n.id, other);
    }
    if (!s.told?.all) for (const h of this.all.values()) {
      const held = h.what === 'activity' ? crews.has(h.id) : h.what === 'act' ? uses.get(h.who[0]) === h.target && h.target !== null : h.what === 'seat' ? seated.has(h.who[0]) && (h.target === null || seated.get(h.who[0]) === h.target) : h.what !== 'walk' && h.what !== 'move' && here.has(h.who[0]);
      if (!held) this.end(h, this.to ?? 0, 'unseen');
    }
    if (s.told) {
      for (const e of s.told.rows) this.tell(e);
      const to = this.to = Math.max(this.to ?? -Infinity, s.told.to);
      for (const h of this.all.values()) if (h.what === 'activity' ? !crews.has(h.id) : !here.has(h.who[0]) || (h.what === 'seat' && h.target !== null && !here.has(h.target))) this.end(h, to, 'unseen');
      this.forget(to - KEEP_US);
    }
    for (const n of s.nodes) if (n.crewMembers) this.crew(n, null);
    for (const [body, thing] of uses) if (!this.lastAct.has(body)) this.lastAct.set(body, this.add({ what: 'act', who: [body], target: thing }));
    this.version++;
  }

  part(p: PartLike): void {
    this.to = p.to;
    // (an activity's node comes with the event that made it, which does not name it)
    let made: number | null = null;
    for (const e of p.told ?? []) { if (e.t === 'proposed' || e.t === 'offer' || e.t === 'joined') made = e.at; this.tell(e); }
    for (const n of p.nodes) if (n.crewMembers) this.crew(n, made ?? p.from ?? p.to);
    for (const id of p.removed) {
      const g = this.groups.get(id);
      if (g) this.end(g, Math.min(this.lastLeft.get(id) ?? p.to, p.to), 'souls:left');
      for (const h of this.all.values()) {
        // (the world lets nobody take away a thing one sits on, and writes no rise for one whose seat was gone when it started again)
        if (h.what === 'seat' && h.target === id) this.end(h, p.to, 'thing-gone');
        if (!h.who.includes(id) || h.what === 'activity') continue;
        if (h.what === 'talk') this.leaves(h, id, p.to, 'gone'); else this.end(h, p.to, 'gone');
      }
    }
    this.forget(p.to - KEEP_US);
    this.version++;
  }
  /** When somebody last left each activity: the last one's leave is its end, and its node goes with it. */
  private lastLeft = new Map<string, number>();

  // --- questions

  now(t: number): Happening[] { return [...this.all.values()].filter((h) => goes(h, t)); }
  of(body: string, t: number): Happening[] { return this.now(t).filter((h) => h.who.includes(body)); }
  begun(since: number, t: number): Happening[] { return [...this.all.values()].filter((h) => h.since !== null && h.since > since && h.since <= t); }
  over(since: number, t: number): Over[] {
    const out: Over[] = [];
    for (const h of this.all.values()) { const e = endOf(h); if (e > since && e <= t) out.push({ happening: h, at: e, how: howOf(h) }); }
    return out.sort((a, b) => a.at - b.at);
  }
  /** The acts that were done after `since`, up to `t`, by name. */
  done(since: number, t: number): readonly Extract<Told, { t: 'done' }>[] { return this.acts.filter((a) => a.at > since && a.at <= t); }
  next(t: number, within: number): Next[] {
    const out: Next[] = [], soon = (x: number | null): x is number => x !== null && x > t && x <= t + within;
    for (const h of this.all.values()) {
      if (soon(h.since)) out.push({ happening: h, what: 'begins', at: h.since, sure: 'known' });
      if (h.ended) { if (soon(h.ended.at)) out.push({ happening: h, what: 'ends', at: h.ended.at, sure: 'known' }); }
      else if (soon(h.ends.at) && h.ends.sure !== 'open') out.push({ happening: h, what: 'ends', at: h.ends.at, sure: h.ends.sure });
    }
    return out.sort((a, b) => a.at - b.at);
  }
  announced(t: number): Announced[] {
    const out: Announced[] = [];
    for (const h of this.all.values()) {
      if (!goes(h, t)) continue;
      if (h.what === 'offer' && h.asked!.length) out.push({ what: 'offer', who: h.asked!, target: h.target, at: null, of: h });
      else if (h.what === 'act' && h.target !== null && h.since !== null && (h.begun === null || h.begun > t)) out.push({ what: 'use', who: h.who, target: h.target, at: h.begun, of: h });
      else if (h.what === 'walk' && h.target !== null) out.push({ what: 'reach', who: h.who, target: h.target, at: h.ends.at, of: h });
      else if (h.what === 'activity') for (const [body, since] of this.joined.get(h.id) ?? []) {
        const w = this.walks.get(body);
        if (w && goes(w, t) && w.since! >= since) out.push({ what: 'join', who: [body], target: h.id, at: w.ends.at, of: h });
      }
    }
    return out;
  }

  // --- what is told

  private add(h: Partial<Happening> & Pick<Happening, 'what' | 'who'>): Happening {
    const x: Happening = { id: `${h.what}-${++this.n}`, name: null, target: null, since: null, begun: null, ends: open(), ended: null, ...h };
    this.all.set(x.id, x);
    return x;
  }
  /** It ends then, unless it had already. */
  private end(h: Happening | undefined, t: number, how: string): void { if (h && endOf(h) > t) h.ended = { at: t, how: h.what === 'offer' ? 'over' : how }; }

  private tell(e: Told): void {
    switch (e.t) {
      case 'walk': {
        this.end(this.walks.get(e.body), e.at, 'replaced');
        this.walks.set(e.body, this.add({ what: 'walk', who: [e.body], target: e.to, since: e.at }));
        return;
      }
      case 'walked': {
        const w = this.walks.get(e.body);
        this.cut(e.body, e.at, e.how);
        if (w && w.what === 'walk' && w.ends.by === null && !w.ended) this.stands(e.body, w.since!); // over before its deadline was told
        return this.end(w, e.at, e.how);
      }
      case 'due': {
        const w = this.walks.get(e.body), a = this.lastAct.get(e.body);
        if (w && w.ends.by === null && !w.ended) {
          const more = e.by - e.at - WALK_MORE_US;
          if (more < WALK_LEAST_US) { w.what = 'act'; w.begun = w.since; w.ends = open(e.by); } // no route: it sits, lies down or gets up
          else {
            w.ends = { sure: 'guess', at: e.at + Math.min(more - WALK_LEAST_US, more / 1.5), by: e.by };
            this.stands(e.body, w.since!);
            // only now is it known to have a way to go, and so to leave whom it talks with; one that sits down stays with them
            for (const k of this.talks) if (goes(k, w.since!) && k.who.includes(e.body) && !(w.target && k.who.includes(w.target))) this.leaves(k, e.body, w.since!, 'walked-off');
          }
        } else if (a && a.since === e.at && a.ends.by === null && !a.ended) a.ends = open(e.by);
        else this.due.set(e.body, { at: e.at, by: e.by });
        return;
      }
      case 'act': {
        const d = this.due.get(e.body), was = this.lastAct.get(e.body), ends = open(d?.at === e.at ? d.by : null);
        // A body does one act at a time. One the page's first picture showed already, whose start is told after it, is that same act.
        const same = was && was.since === null && !was.ended && was.target === e.thing;
        if (!same) this.end(was, e.at, 'replaced');
        const a = same ? Object.assign(was, { since: e.at, ends }) : this.add({ what: 'act', who: [e.body], target: e.thing, since: e.at, ends });
        this.due.delete(e.body); this.lastAct.set(e.body, a); this.runs.set(`${e.body} ${e.run}`, a);
        return;
      }
      case 'acted': {
        const k = `${e.body} ${e.run}`, a = this.runs.get(k) ?? this.lastAct.get(e.body);
        this.end(a, e.at, e.how); this.end(this.moves.get(k), e.at, e.how); this.cut(e.body, e.at, e.how);
        this.runs.delete(k); this.moves.delete(k);
        if (this.lastAct.get(e.body) === a) this.lastAct.delete(e.body);
        return;
      }
      case 'done': return void this.acts.push(e);
      case 'move': return this.move(e.move, e.at);
      case 'said': {
        this.add({ what: 'line', who: [e.body], target: e.to, since: e.at, begun: e.at, ends: at(e.at + e.length) });
        // hearers the world wrote down are those, and the one it names when that one is near enough
        const to = e.to === e.body ? null : e.to, near = [...this.hears(e.body, e.reach, to)];
        return this.said(e.body, to, new Set(e.heard.length ? [...e.heard, ...near.filter((b) => b === to)] : near), e.at, e.at + e.length);
      }
      case 'private': return void this.add({ what: 'turn', who: [...new Set([e.body, ...e.members])], since: e.at, begun: e.at, ends: at(e.at) });
      case 'offer': return void this.offers.set(e.offer, this.add({ what: 'offer', name: plain(e.kind), who: [e.by], asked: e.asked, target: e.thing, since: e.at }));
      case 'over': return this.end(this.offers.get(e.offer), e.at, 'over');
      case 'joined': return; // (who joined, the activity's node says)
      case 'started': this.group(e.activity, e.at).begun ??= e.at; return;
      case 'left': this.lastLeft.set(e.activity, e.at); return;
      case 'closed': return this.end(this.groups.get(e.activity), e.at, e.why);
      case 'given': this.add({ what: 'give', who: [e.from, e.to], target: e.thing, since: e.at, begun: e.at, ends: at(e.at) });
    }
  }

  private move(m: Extract<Told, { t: 'move' }>['move'], told: number): void {
    const last = m.ends[m.ends.length - 1], name = plainOr(m.name), k = `${m.body} ${m.run ?? ''}`;
    const was = this.moves.get(k), same = was && was.name === name;
    if (m.ended) { // the record again, let go or cut: a held hand's plan had ended before
      if (same && was.since! <= m.start && (!was.ended || was.ended.at > m.ended.at)) was.ended = { at: m.ended.at, how: m.ended.how };
      const seat = this.seats.get(m.body);
      if (name === 'sit' || name === 'lie') this.cut(m.body, m.ended.at, m.ended.how);
      else if (name === 'rise' && seat?.ended?.how === 'rose' && m.ended.at < m.ends[0]) seat.ended = null; // not on its feet yet: it sits still
      return;
    }
    const long = last - m.start > LONG_MOVE_US, ends: Ends = long ? { sure: 'guess', at: last, by: last } : at(last);
    if (same && m.start - endOf(was) < GOES_ON_US && m.start >= was.since!) was.ends = ends;
    else this.moves.set(k, this.add({ what: 'move', name, who: [m.body], target: m.target, since: m.start, begun: m.start, ends }));
    const a = m.run === undefined ? undefined : this.runs.get(k);
    if (a) { a.begun ??= m.start; a.name ??= name; a.target ??= m.target; }
    if (name === 'sit' || name === 'lie') {
      const from = this.seats.get(m.body);
      if (from && endOf(from) > told) { this.end(from, told, 'replaced'); this.leftSeats.set(m.body, from); } else this.leftSeats.delete(m.body);
      this.seats.set(m.body, this.add({ what: 'seat', name, who: [m.body], target: m.target, since: m.start, begun: m.ends[0] }));
    } else if (name === 'rise') this.end(this.seats.get(m.body), last, 'rose');
  }

  /** What `body` did stopped at `t`: a sit that had not touched its seat yet gives it back, and one who was moving over stays where it
   *  sat; one that had touched it sits (sim slots/mod.rs `cancelled`). */
  private cut(body: string, t: number, how: string): void {
    const s = this.seats.get(body), from = this.leftSeats.get(body);
    if (!s || s.ended || !(s.since! < t && t < s.begun!)) return;
    this.end(s, t, how);
    if (from?.ended?.how === 'replaced') { from.ended = null; this.seats.set(body, from); this.leftSeats.delete(body); }
  }

  /** One whose walk begins sits nowhere, also when that walk cut its sit or its rise short. */
  private stands(body: string, t: number): void { const s = this.seats.get(body); if (s && s.since! <= t) this.end(s, t, 'walked-off'); }

  /** A line belongs to the talk its speaker or the one it names is in; one it names but does not reach has no part in it. One that names
   *  nobody answers whoever was just heard by its speaker, hears it now, and had named nobody else: it comes into that one's talk, or
   *  the two begin one. To have been reached is not to talk.
   *  Its limits: words are not read, so two pairs within reach of one another who name nobody are one talk of four, and a dense crowd one
   *  large talk; a talk of people who name nobody begins with its second line; who is where, and in which activity, is taken at the end
   *  of the line's part, up to half a second after it was said. */
  private said(body: string, to: string | null, reached: ReadonlySet<string>, from: number, end: number): void {
    const ends = (was: number): Ends => { const q = Math.max(was, end + TALK_QUIET_US); return { sure: 'guess', at: q, by: q }; };
    this.lines = this.lines.filter((l) => l.until > from);
    const going = this.talks.filter((k) => goes(k, from)), at = (who: string[]) => {
      let best: Happening | null = null, most = 0;
      for (const k of going) { const n = who.filter((b) => k.who.includes(b)).length; if (n > most) { best = k; most = n; } }
      return best;
    };
    let who = to && reached.has(to) ? [body, to] : [body], k = at(who);
    if (!k && !to) {
      const answered = this.lines.filter((l) => l.body !== body && (!l.to || l.to === body) && l.reached.has(body) && reached.has(l.body)).at(-1);
      if (answered) { who = [answered.body, body]; k = at(who); }
    }
    if (k) { k.ends = ends(k.ends.by!); for (const b of who) if (!k.who.includes(b)) k.who.push(b); }
    else if (who.length > 1) this.talks.push(this.add({ what: 'talk', who, since: from, begun: from, ends: ends(0) }));
    this.lines.push({ body, to, until: end + TALK_QUIET_US, reached });
  }
  /** One leaves a talk: two stay in it, or it is over. */
  private leaves(k: Happening, body: string, t: number, how: string): void {
    if (k.who.length > 2) k.who = k.who.filter((b) => b !== body); else this.end(k, t, how);
  }

  private group(id: string, since: number | null): Happening {
    let g = this.groups.get(id);
    if (!g) { this.groups.set(id, g = { id, what: 'activity', name: null, who: [], target: null, since, begun: null, ends: open(), ended: null }); this.all.set(id, g); }
    return g;
  }
  /** An activity's node as it is now: its kind, its members, whether it has started. */
  private crew(n: Node, t: number | null): void {
    if (isTalk(n.kind)) return; // a private talk: when it began and ended is not the camera's
    const g = this.group(n.id, t), j = this.joined.get(n.id) ?? new Map<string, number>();
    this.joined.set(n.id, j);
    g.name = plain(n.kind);
    g.who = n.crewMembers!.map((m) => m.body);
    if (n.parent !== undefined) g.target = n.parent;
    for (const b of g.who) if (!j.has(b)) j.set(b, t ?? -Infinity);
    for (const b of j.keys()) if (!g.who.includes(b)) j.delete(b);
    if (g.begun === null && n.fields?.[2] === 2) g.begun = t;
    for (const o of this.offers.values()) if (o.asked!.length && g.who.includes(o.who[0]) && !o.ended) {
      o.asked = o.asked!.filter((b) => !g.who.includes(b));
      if (!o.asked.length) this.end(o, t ?? this.to ?? 0, 'over');
    }
  }

  private forget(before: number): void {
    for (const [id, h] of this.all) if (endOf(h) < before) this.all.delete(id);
    const gone = (h: Happening) => !this.all.has(h.id);
    for (const m of [this.walks, this.seats, this.leftSeats, this.runs, this.moves, this.lastAct, this.offers, this.groups]) for (const [k, h] of m) if (gone(h)) m.delete(k);
    this.talks = this.talks.filter((h) => !gone(h));
    for (const m of [this.joined, this.lastLeft]) for (const id of m.keys()) if (!this.groups.has(id)) m.delete(id);
    for (const [b, d] of this.due) if (d.at < before) this.due.delete(b);
    if (this.acts.length && this.acts[0].at < before) this.acts = this.acts.filter((a) => a.at >= before);
  }
}
