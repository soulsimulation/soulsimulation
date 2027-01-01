// R2 (0.133): past time on the old page for a moved world. The old page's rewind (LiveWorld's seek and its playing
// forward) asks for recorded chunks of a window of take ticks; for a world the new engine runs, this answers them from
// the world's public history export (history-worker.ts, copied from the v2 page): each bundle's state and motion
// samples are played through a bridge of their own (bridge.ts, the live stream's), so a past chunk is made exactly as
// a live one. Nothing here draws.
import { decode } from 'cborg';
import type {CarriedParts} from './take-parts.ts';
import type {thingsHeld,weatherIn} from './history-feed.ts';
import type {activitiesOf} from './past-activities.ts';
import { BEHIND_US, ralliesReady, V2Bridge, waysReady } from './bridge.ts';
import { MovedBodies, type MovedBody } from './moved-bodies.ts';
import { seededLooksReady, type CatalogueBody } from './take-bodies.ts';
import { TICK_US, TICKS, type Frame, type RecordedChunk } from './takes.ts';
import type { HistoryMsg, Seeked } from './history-worker.ts';
import type { FieldSet, PastWindow, ThingsPast } from './things-then.ts';
import { facingAt, facingKey, keepPlaces, placeAt, seatKey } from './course-samples.ts';
import { ringTurn, setPastTurns, type SeatTurn } from './seat-turns.ts';
import type { GesturesAt } from './history-nodes.ts';
import { DAY_US, dayIndexKey, headerKey, yearCountsKey } from './history-keys.ts';
import { notYet, notYetError } from './not-yet.ts';
import { once } from './history-keep.ts';
import { keepHistory, v2History } from './history-now.ts';
import { groundTime } from './ground-time.ts';
import { pinnedHourAt, skyPaletteAt } from './pinned-hour.ts';
import type { GroundPast, GroundSpan } from './ground-versions.ts';
import type { Struck } from '../gen-mesh/struck.ts';
import { loadAlone } from '../start/quietly.ts';

/** The world's history export, from the page's config: the route's `v2History`, else beside the stream's `views/`. */
export function historyBase(stream: string, config: unknown): string | null {
  const h = (config as { v2History?: unknown } | undefined)?.v2History;
  if (typeof h === 'string' && /^\/s\/[A-Za-z0-9._/-]+\/$/.test(h)) return h;
  const i = stream.indexOf('/views/');
  return i > 0 ? `${stream.slice(0, i)}/history/` : null;
}

/** Whether the browser asks to save data: then a minute (about 1.8 MB) is read when it is asked for, never on a guess. */
const savesData = () => !!(globalThis.navigator as { connection?: { saveData?: boolean } } | undefined)?.connection?.saveData;
/** How far the bridge is moved on at a time, so it makes every chunk on the way (it keeps its newest twelve). */
const STEP_US = 6 * TICKS * TICK_US;
/** How long before a moment the page's window of it starts (WorldGeometry.ts rewindWindow). */
const LEAD_US = 10_000_000;

/** One past window's chunks, made from history bundles. */
export class V2History {
  private seq = 0;
  private waiting = new Map<number, (s: Seeked | Error) => void>();
  private worker: Worker | null = null;
  readonly base: string;
  private readonly make: () => Worker;
  private readonly frame: Omit<Frame, 'datetime'>;
  /** V6 (0.133): `hour=HH:MM`, as the live bridge has it: the past is drawn in that light too, its clock unchanged. */
  private readonly hour: string | undefined;
  private carryWindows:{from:number;to:number;activity:ReturnType<typeof activitiesOf>;parts:CarriedParts;bodies:ReadonlyMap<string,string>;things:ReturnType<typeof thingsHeld>;weather:ReturnType<typeof weatherIn>;changes:number[];sets:FieldSet[];way:PastWindow['way'];struck:()=>readonly Struck[]}[]=[];
  carry(at:number){for(let i=this.carryWindows.length-1;i>=0;i--){const w=this.carryWindows[i];if(w.from<=at&&at<=w.to)return w;}return null;}
  /** #10225: the weather at world µs `at` of a past window that is held, as the world had it then; null: its history says none. */
  weather(at: number) { return this.carry(at)?.weather.filter((w) => w[0] <= at).at(-1)?.[1] ?? null; }
  /** #11306: the hour its creator had pinned the sky at at world µs `at` (minutes after midnight); null: none, or not held. */
  pinnedHour(at: number) { return this.hour ? null : pinnedHourAt(this.carry(at)?.parts.recorded, at); }
  /** #11482: the palette its sky had then; null: not held. */
  skyPalette(at: number) { return skyPaletteAt(this.carry(at)?.parts.recorded, at); }
  /** #11033: what struck a sound in the past window that holds world µs `at`, oldest first; null when none that is held does.
   *  #11231: and in those before it, up to five seconds earlier: what was struck there still swings in this one. */
  struck(at: number): readonly Struck[] | null {
    const own = this.carry(at)?.struck(), all = own ? [...own] : []; if (!own) return null;
    for (const w of this.carryWindows) if (w.from <= at && w.to > at - 5e6) for (const s of w.struck()) if (s.at <= at && s.at > at - 5e6 && !all.some((o) => o.at === s.at && o.place.every((v, i) => Math.abs(v - s.place[i]) < .5))) all.push(s);
    return all.length > own.length ? all.sort((x, y) => x.at - y.at) : own;
  }
  /** #11025: the rings of seats of the windows read last, and where each seat was. */
  private ringWindows: { from: number; to: number; rings: ReturnType<V2Bridge['ringsHeld']>; places: Map<string, number[]> }[] = [];
  /** How far round the seats of thing `entity` were at world µs `t`; null outside the windows held, and of what has no such ring. */
  turn(entity: string, t: number): SeatTurn | null {
    const w = this.ringWindows.filter((x) => x.from <= t && t < x.to).at(-1), ring = w?.rings.find((r) => r.entity === entity);
    const now = ring && [...ring.rests.keys()].map((slot) => placeAt(w!.places.get(seatKey(ring.id, slot)), t));
    return now?.every((p) => p !== null) ? ringTurn([...ring!.rests.values()], now) : null;
  }
  /** #10179: what the world itself moved over the windows read last. */
  private movedWindows: { from: number; to: number; bodies: MovedBodies }[] = [];
  /** The things the world itself moved that were there at world time `t`, ms, a moment the page shows from the past. */
  moved(t: number): MovedBody[] {
    for (let i = this.movedWindows.length - 1; i >= 0; i--) {
      const w = this.movedWindows[i];
      if (w.from <= t && t <= w.to) return w.bodies.at(t);
    }
    return [];
  }
  /** #10378: the times whose own minutes the world no longer keeps, as the past windows read last met them: from the end
   *  of a minute that stayed (`at` its start) to the next one. */
  private readonly gaps: { at: number; from: number; to: number }[] = [];
  /** The start (µs) of the minute the world is shown as at `at` (µs), when what happened after that minute is no longer
   *  kept; null: the picture is `at`'s own. */
  asItWasAt(at: number): number | null { return this.gaps.find((g) => g.from <= at && at < g.to)?.at ?? null; }
  private met(s: Seeked): void {
    const old = this.gaps.findIndex((g) => g.at === s.start);
    if (old >= 0) this.gaps.splice(old, 1);
    if (s.thinned) this.gaps.push({ at: s.start, from: s.start + s.length, to: s.next ?? Infinity });
    if (this.gaps.length > 24) this.gaps.shift();
  }
  /** The world's things as they were, on the page's picture (things-then.ts); null until a past window is read. */
  things: ThingsPast | null = null;
  /** #11079: what today's thing `id` was like at the moment shown, for its sound (things-then.ts `was`). */
  was(id: string) { return this.things?.was(id); }
  private readonly parts:CarriedParts|undefined;
  private readonly begun = new Map<number, GesturesAt[]>();
  private ground: GroundPast | null = null;
  private readonly grounds = new WeakMap<Seeked, GroundSpan>();
  constructor(base: string, make: () => Worker, frame: Omit<Frame, 'datetime'>, hour?: string,parts?:CarriedParts) { this.base = base; this.make = make; this.frame = frame; this.hour = hour; this.parts=parts; }
  /** The world's body catalogue, as the live bridge is given it (use-v2-souls.ts): without it every past body was drawn
   *  as a default person, a preset's hover lift still applied (#5780). */
  private catalogue: readonly CatalogueBody[] | null = null;
  looks(bodies: readonly CatalogueBody[]): void { this.catalogue = bodies; }
  /** The catalogue on its way: a past chunk is made once and kept, so a window asked for before it is in (a link to a
   *  moment, opened cold: #10637) waits for it, `most` ms at most: without it the past is drawn in default people. */
  private coming: Promise<unknown> = Promise.resolve();
  looksComing(p: Promise<unknown>, most = 10_000): void {
    let late: ReturnType<typeof setTimeout> | undefined;
    this.coming = Promise.race([p.catch(() => {}), new Promise((ok) => { late = setTimeout(ok, most); })]).finally(() => clearTimeout(late));
  }

  /** The world's first moment (µs), else the moment asked for: no seek walks to a day before it. */
  private floor: number | undefined;
  private headerAsked = false;
  private post(m: { seq: number; at: number; now: number; ahead?: true | 'newest'; floor?: number; until?: number }): void {
    if (!this.worker) {
      const w = (this.worker = this.make());
      w.onmessage = (e: MessageEvent<HistoryMsg>) => {
        const m = e.data, seq = m.t === 'seeked' ? m.s.seq : m.seq, done = this.waiting.get(seq);
        this.waiting.delete(seq);
        if (m.t === 'seeked') { const span = this.ground?.told(m.s.ground); if (span) this.grounds.set(m.s, span); } // each one, also of a seek given up: they build on each other
        done?.(m.t === 'seeked' ? m.s : new Error(m.message));
      };
      // #6357: a worker whose script failed to load, or that threw while starting, answers nothing: every waiting seek
      // is rejected (the page says the moment could not be loaded) and the next one starts a fresh worker
      const failed = (e: Event) => {
        e.preventDefault?.();
        if (this.worker !== w) return;
        this.worker = null;
        w.terminate();
        const waiting = [...this.waiting.values()];
        this.waiting.clear();
        for (const done of waiting) done(new Error('history: the reader stopped'));
      };
      w.onerror = failed;
      w.onmessageerror = failed;
    }
    this.worker.postMessage({ base: new URL(this.base, location.href).href, ...m, floor: m.floor ?? this.floor });
  }
  /** The moment `at` (µs), with the world's time `now` (µs): no seek asks for a day after now's. `until`: the window's end.
   *  Given up by `signal`, it fails at once and the worker stops reading what nobody else waits for. */
  private seek(at: number, now: number, until: number, signal?: AbortSignal): Promise<Seeked> {
    const seq = ++this.seq;
    return new Promise<Seeked>((ok, no) => {
      if (signal?.aborted) return no(new Error('aborted'));
      const drop = () => { if (this.waiting.delete(seq)) { this.worker?.postMessage({ drop: seq }); no(new Error('aborted')); } };
      this.waiting.set(seq, (r) => { signal?.removeEventListener('abort', drop); if (r instanceof Error) no(r); else ok(r); });
      this.post({ seq, at, now, until });
      signal?.addEventListener('abort', drop, { once: true });
    });
  }
  /** K3: where a window from `at` (µs) starts, and the floor of its seeks' walks: a window before the world's first
   *  moment starts there, and no seek walks back through the empty days before it (a young world: each would be a
   *  404). Not known (no public events yet): no day before the asked one's. */
  private async start(at: number, endUs: number): Promise<number> {
    const known = await this.first(endUs).catch(() => null);
    if (known !== null && at < known) at = known;
    this.floor = known ?? Math.min(at, this.floor ?? Infinity);
    return at;
  }

  /** #3358: read ahead what a seek to take tick `tick` will read first (the world's first moment, the day's index and
   *  the bundle's bytes, which the worker keeps), so a seek the page can foresee waits only for that bundle to be
   *  applied: a moment link's while the page catches up to now, Back 1 min's and From the start's once the time panel
   *  is open. On soul.game a bundle is Eden whole, about 1.8 MB, and reading it was the slowest step of a cold seek
   *  (0.9 to 1.7 s of about 2.1). Nothing is applied or drawn, and nothing is said back.
   *  The world's header is asked for here too, once: the worker reads it at its first seek (0.25 to 0.5 s on soul.game),
   *  and it is immutable, so that read is then answered from the browser's cache.
   *  `atOnce` (a link's moment, asked for as the page starts): the worker is asked before the world's first moment is
   *  known (two requests one after the other, 0.5 to 0.7 s on soul.game), for the moment's own day only, so it never
   *  walks back over days a young world does not have; asked again only when the first moment moves the window. */
  async prepare(tick: number, nowTick?: number | null, atOnce = false): Promise<void> {
    void this.code().catch(() => {});
    if (!this.headerAsked) { this.headerAsked = true; void fetch(new URL(headerKey(), new URL(this.base, location.href))).then((r) => r.arrayBuffer()).catch(() => {}); }
    const now = Math.max(tick, nowTick ?? tick) * TICK_US, wanted = tick * TICK_US - LEAD_US;
    if (atOnce && wanted >= 0) this.post({ seq: 0, at: wanted, now, ahead: true, floor: wanted - (wanted % DAY_US) });
    const at = await this.start(wanted, now);
    if (atOnce ? at !== wanted || wanted < 0 : !savesData()) this.post({ seq: 0, at, now, ahead: true });
  }

  /** The moment a viewer who is choosing one points at now (the timeline's handle, steps being added up), µs: what a seek to it
   *  reads first is read ahead before any other wish, and the reads for the moments pointed at before it stop. */
  async foresee(at: number, now: number): Promise<void> {
    if (!savesData()) this.post({ seq: 0, at: await this.start(at - LEAD_US, now), now, ahead: 'newest' });
  }
  /** The code only the past needs, loaded together: with the time panel (`prepare`), else at the first past window. */
  private readonly code = once(() => Promise.all([loadAlone(() => import('./history-feed.ts')), loadAlone(() => import('./past-activities.ts')), loadAlone(() => import('./ground-versions.ts')), loadAlone(() => import('./things-then.ts')), loadAlone(() => import('./struck-then.ts'))]));

  /** The recorded chunks from take tick `from` to `to`, at most `limit`, as the old server's `/v1/takes` gives them.
   *  `nowTick` is the world's tick now, as the page has it (its live head); unknown, the window's end, which is then
   *  taken to be no later than now. It is the world's own clock, which for a world made through New world began at 0.
   *  `holds`: the moment the window is asked for; one that ends before it, as the time from there on is not there yet, is `notYet` (#12168). */
  async chunks(from: number, to: number, limit: number, signal?: AbortSignal, nowTick?: number | null, holds = from): Promise<RecordedChunk[]> {
    // one-second chunks, as the old /v1/takes gives a past window (B3-4: the live page plays half-second ones)
    // the bundle feed (native carry playback, history-feed.ts) is loaded on the first past window, not with the page
    const [{ feedBundle, pastCarries, thingsHeld, underWay, weatherIn }, { activitiesOf }, { GroundPast }, { ThingsPast, changesIn, fieldsSet, slowestKind }, { strucksIn }] = await this.code(), changes: number[] = [], sets: FieldSet[] = [], known: Parameters<typeof fieldsSet>[1] = new Map(), places = new Map<string, number[]>();
    groundTime.past = this.ground ??= new GroundPast();
    // #4932: where a thing on a course was, for one the takes have no picture of today to move
    const way: PastWindow['way'] = (node, us) => { const p = placeAt(places.get(node), us); return p && { p, yaw: facingAt(places.get(facingKey(node)), us) }; };
    this.things ??= new ThingsPast();
    const parts=this.parts?.fork(),bodies=new Map<string,string>();
    // its carriers are turned as its own record of the holds says, which is ahead of the bridge (`feedBundle`)
    const bridge: V2Bridge = new V2Bridge(parts ? { ...this.frame, carries: pastCarries(parts, () => bridge.nativeBodies) } : this.frame, this.hour, TICKS), got = new Map<number, RecordedChunk>(), endUs = to * TICK_US;
    await this.coming;
    if (this.catalogue) bridge.looks(this.catalogue);
    bridge.listsSouls = false;
    bridge.movers = new MovedBodies(Infinity); // #10179
    await seededLooksReady().catch(() => {}); // the looks of Souls with none of their own: a past chunk is made once and kept
    await Promise.all([ralliesReady(), waysReady()]); // and the turns of its rallies, the ways onto its seats, for the same reason
    const weather:ReturnType<typeof weatherIn>=[],spans:{at:number;span:GroundSpan}[]=[],played:Seeked[]=[];
    const now = (nowTick ?? to) * TICK_US;
    let at = await this.start(from * TICK_US, endUs), first = true, next: number | null = null, read: Seeked | null = null, before: Seeked | null = null;
    const last = Math.min(endUs + STEP_US, at + limit * TICKS * TICK_US + BEHIND_US); // no bundle from here on is needed
    const take = () => { for(const [node,entity]of bridge.nativeBodies)bodies.set(node,entity);for (const c of bridge.view.takes.chunks) if (c.fromTick >= from && c.toTick <= to) got.set(c.fromTick, c); };
    // a chunk is made once the world is the bridge's lag past it, so the bundle after the window is read too
    while (at < endUs + STEP_US && got.size < limit) {
      if (signal?.aborted) throw new Error('aborted');
      // K3: a window that begins before the world's first moment (a link to its first minute) is read from that moment
      const s: Seeked = read ?? await this.seek(at, now, last, signal).catch(async (e) => { const f = first && !notYet(e) ? await this.first(endUs).catch(() => null) : null; if (f === null || f <= at) throw e; at = f; return this.seek(f, now, last, signal); });
      // #10161: a bundle the window goes on into is read before this one is played: who walks at this one's end takes the next step in it
      // #12168: what comes next may not be there yet: the window ends before it
      const goesOn = s.next !== null && s.next > at && s.next < last && !signal?.aborted;
      read = goesOn ? await this.seek(s.next!, now, last, signal).catch((e) => { if (notYet(e)) return null; throw e; }) : null;
      // the bundle's time, and the quiet after it until the next bundle: a world with no records writes no bundle, so
      // past the newest one (no next yet) the world is as that bundle left it, and a minute ago is played from there
      const until = Math.min(s.next ?? Infinity, endUs + 2 * STEP_US);
      this.met(s); weather.push(...weatherIn(s)); changes.push(...changesIn(s));
      // #11563: a slow move that began in the bundle before this window's first is still on its way in it: that one is read for it, not played
      const lead = first && s.start > 0 && from * TICK_US - s.start < 60e6 ? slowestKind(s.nodes as never) : 0;
      if (lead && from * TICK_US - lead < s.start) { const b = await this.seek(s.start - 1, now, s.start, signal).catch(() => null); if (b && b.start < s.start) { sets.push(...fieldsSet(b, known, false)); before = b; } }
      sets.push(...fieldsSet(s, known, !!before && !before.thinned)); if (first) before = null;
      keepPlaces(places, s.courses);
      // #10286: a window that begins in this bundle has the gestures that began before it, if the one before was played
      const begun = this.begun.get(s.start); if (s.next !== null) { this.begun.set(s.next, underWay(s, begun)); if (this.begun.size > 12) this.begun.delete(this.begun.keys().next().value!); }
      feedBundle(first && begun?.length ? { ...s, gestures: [...begun, ...(s.gestures ?? [])] } : s, bridge, parts, take, first, STEP_US, read, before);
      before = s; played.push(s);
      const span = this.grounds.get(s); if (span) spans.push({ at: s.timeline?.from ?? s.start, span });
      first = false;
      // The quiet is played from the last of these steps before the window: the bridge makes every second it is moved on over, and
      // the bundle that holds the moment may be long over (a still stretch, or an hour kept as its first minute, #10378)
      const quiet = Math.max(s.timeline?.transitions.at(-1)?.at ?? s.start, s.gestures?.at(-1)?.at ?? 0), over = Math.max(1, Math.floor((from * TICK_US - quiet) / STEP_US));
      for (let t = quiet + over * STEP_US; t < until + STEP_US && got.size < limit; t += STEP_US) {
        bridge.receive({ t: 'pointer', p: { newest: null, newestTo: null, period: 0, anchorWorld: 0, anchorWallMs: 0, quietUntil: Math.min(t, until) } });
        take();
      }
      next = s.next;
      if (goesOn && !read) { if (![...got.values()].some((c) => c.toTick > holds)) throw notYetError(); break; }
      if (s.next === null || s.next <= at) break;
      at = s.next;
    }
    // K3: a window in a gap (the world was stopped, or before its first served moment) has no chunks: the window as
    // long from the next bundle is played instead, so a replay goes on across the gap
    if (!got.size && next !== null && next > endUs && !signal?.aborted) {
      const from2 = Math.floor(next / TICK_US);
      return this.chunks(from2, from2 + (to - from), limit, signal, nowTick ?? to);
    }
    const rings = got.size ? bridge.ringsHeld() : [];
    if (rings.length) this.ringWindows = [...this.ringWindows, { from: Math.min(...got.keys()) * TICK_US, to: Math.max(...[...got.values()].map((c) => c.toTick)) * TICK_US, rings, places }].slice(-12);
    if (got.size && bridge.movers.size) {
      this.movedWindows.push({ from: Math.min(...got.keys()) * TICK_US / 1000, to: Math.max(...[...got.values()].map((c) => c.toTick)) * TICK_US / 1000, bodies: bridge.movers });
      if (this.movedWindows.length > 12) this.movedWindows.shift();
    }
    if(got.size)this.ground.window(Math.min(...got.keys())*TICK_US,Math.max(...[...got.values()].map(c=>c.toTick))*TICK_US,spans);
    if(parts&&got.size){const values=[...got.values()];this.carryWindows.push({from:Math.min(...values.map(c=>c.fromTick))*TICK_US,to:Math.max(...values.map(c=>c.toTick))*TICK_US,activity:activitiesOf(values),parts,bodies,things:thingsHeld(values,parts,bodies),weather,changes,sets,way,struck:strucksIn(played,parts.recorded)});if(this.carryWindows.length>12)this.carryWindows.shift();}
    return [...got.values()].sort((a, b) => a.fromTick - b.fromTick).slice(0, limit);
  }

  /** K3: the world time (µs) of the history's first moment the world ran: the first bundle of the first day with
   *  public events (V4's year counts, a slot a day, read back from the year of `nowUs`), or null when there are none.
   *  A seeded world's record at time 0 (its state before it first ran) is not a moment of play. The years are read
   *  back only while they might hold more: a year whose first day with events is not its day 0 began the world's
   *  record, so the year before it is not asked for (the origin would answer 404); a world stopped across a new year
   *  therefore plays from the later year. */
  first(nowUs: number): Promise<number | null> { return this.firstAt(nowUs); }
  /** #6357: kept, but not once it failed: the next ask reads it again. */
  private readonly firstAt = once((nowUs: number) => this.findFirst(nowUs));
  private async findFirst(nowUs: number): Promise<number | null> {
    const base = new URL(this.base, location.href);
    // #6357: only a 404 is "none"; any other answer that is not ok, a network error or a read over 30 s fails
    const read = async (path: string) => {
      const r = await fetch(new URL(path, base), { signal: AbortSignal.timeout(30_000) });
      if (r.status === 404) return null;
      if (!r.ok) throw new Error(`history: ${r.status} reading ${path}`);
      return decode(new Uint8Array(await r.arrayBuffer()), { useMaps: true }) as Map<number, unknown>;
    };
    const top = Math.floor(Math.floor(nowUs / DAY_US) / 365);
    const daysOf = (c: Map<number, unknown>) => ((c.get(5) ?? []) as number[][]).filter((r) => r[2] > 0).map((r) => r[0]);
    let year = top, slots: number[] = [];
    // this year's counts, else last year's (a world that has had no events yet this year); then back while each year
    // read has events on its day 0
    for (let y = top; y >= 0 && y > top - 50; y--) {
      const c = await read(yearCountsKey(y)), d = c ? daysOf(c) : [];
      if (!d.length) { if (slots.length || y < top) break; continue; }
      slots = d; year = y;
      if (Math.min(...d) > 0) break;
    }
    if (!slots.length) return null;
    const day = year * 365 + Math.min(...slots);
    const index = await read(dayIndexKey(day));
    const starts = ((index?.get(3) ?? []) as unknown[][]).map((r) => Number(r[0])).filter((x) => x > 0);
    return starts.length ? Math.min(...starts) : null;
  }

  stop(): void { this.worker?.terminate(); this.worker = null; }
}

export { playSpeed, setPlaySpeed, v2History } from './history-now.ts';

/** The page's past-time source while it shows a moved world (LiveWorld's rewind asks it first), else null. */
export const setV2History = (h: V2History | null) => { v2History()?.stop(); keepHistory(h); setPastTurns(h && ((entity, t) => h.turn(entity, t))); };
/** #5006 row 14: the world's history export, absolute (God Mode's edit log reads its event index), or null. */
export const v2HistoryBase = () => { const h = v2History(); return h ? new URL(h.base, location.href).href : null; };
