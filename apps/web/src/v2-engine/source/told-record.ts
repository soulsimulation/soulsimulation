// #10941: what the world tells everyone about when things start and end, read from its named events: one row an event, in the
// order they were written. The live stream's parts and a recording's bundles hold the same events and are read by the same
// function. Only events the page already receives are read (the public stream's, `PublicPlayer::events`), and of each only what
// is named here: a line's words are not, nor a move's words on what was in its way.
//
// Two things about people are left out here, in the page's worker (`ToldRows`), as the camera does not need them:
// - how long a private talk lasted. These rows add nothing on it: only its single turns are among them. The page has its activity's
//   node, with its members and the times that node carries, from the stream's state, with these rows or without them.
// - why an offer is over. The rows say that it is open and that it is over: not till when it could be answered, nor who said no or
//   never answered.
import { nativeId } from './carry-fields.ts';
import { moveRec } from './move-record.ts';
import type { MoveRec } from './source.ts';

/** What the page is told. World times are µs; a body, thing, activity or offer is its node id as the page keys it. */
export type Told =
  /** `souls:move-started` (worldd answers.rs `note_with`): a body walks (or sits, lies, rises); `to`: the body or thing it goes to. */
  | { t: 'walk'; at: number; body: string; to: string | null }
  /** `souls:move-ended`: `how`: `done`, or why not; `short`: how far from its goal it stood, mm. */
  | { t: 'walked'; at: number; body: string; how: string; short?: number }
  /** `souls:act-deadline` (`run_started`): the latest the body's walk or act goes on. A walk's follows its start; an act's is
   *  written just before the start of its run, at the same time. */
  | { t: 'due'; at: number; body: string; by: number }
  /** `souls:form-started` (sim forms/mod.rs `write_start`): a body's act begins, its walk there included; `thing`: what it is done at. */
  | { t: 'act'; at: number; body: string; run: string; thing: string | null }
  /** `souls:form-ended` (`write_end`). */
  | { t: 'acted'; at: number; body: string; run: string; how: string }
  /** `souls:act-ended`, for everyone: an act was done to its end. `act`: its name ("add_fuel"); `to`: the thing or body it was done to. */
  | { t: 'done'; at: number; body: string; act: string; to: string | null }
  /** `souls:form-move`: one move with its phase ends (move-record.ts); again, with `move.ended`, when it is let go or cut. */
  | { t: 'move'; at: number; move: MoveRec }
  /** `souls:said` (replica speech.rs): `length` µs, `reach` mm, whom it was said to, and the hearers where the world names them. */
  | { t: 'said'; at: number; body: string; length: number; reach: number; to: string | null; heard: string[] }
  /** `souls:said-privately` (sim speech/mod.rs `private_record`): it has no length, on purpose. */
  | { t: 'private'; at: number; body: string; talk: string; members: string[] }
  /** `souls:offer` (sim activity/offer.rs `offer`): `offer` is also the id of the activity it is for; `thing`: what a give hands over. */
  | { t: 'offer'; at: number; offer: string; kind: string; by: string; asked: string[]; thing: string | null }
  /** Nobody can take the offer any more (`ToldRows`): all have answered, or its time is up. Not which. */
  | { t: 'over'; at: number; offer: string }
  /** `souls:activity-joined` (offer.rs `accept`, mod.rs `join`): `activity` null when an accept made a pair of its own. */
  | { t: 'joined'; at: number; activity: string | null; offer: string | null }
  /** `souls:activity-proposed` (mod.rs `propose`): written at its place; the activity is the node that came with it. */
  | { t: 'proposed'; at: number; place: string }
  /** `souls:activity-started`, `-left`: who left is not said (the members' list says it). */
  | { t: 'started' | 'left'; at: number; activity: string }
  /** `souls:activity-ended`, `-expired`: ended with nobody's leave; `why`. */
  | { t: 'closed'; at: number; activity: string; why: string }
  /** `souls:given` (offer.rs `GIVEN`). */
  | { t: 'given'; at: number; offer: string; thing: string; from: string; to: string };

/** What the world wrote, before `ToldRows`. `until`: how long the offer stays open, now that it is made or one has joined (null: no longer).
 *  `group`: all who accept come into that one activity (else each makes a pair of its own).
 *  `souls:offer-declined`, `souls:offer-lapsed`: the bodies that said no, or that never answered; `pair`: an accepted pair that never started. */
export type Wrote = Exclude<Told, { t: 'offer' | 'joined' | 'over' }> | (Extract<Told, { t: 'offer' }> & { until: number; group: boolean }) | (Extract<Told, { t: 'joined' }> & { until: number | null })
  | { t: 'declined' | 'lapsed'; at: number; offer: string; bodies: string[]; pair: string | null };

type Fields = Map<number, unknown>;
const num = (v: unknown): number => {
  const n = typeof v === 'bigint' ? Number(v) : v;
  if (typeof n !== 'number' || !Number.isFinite(n)) throw new Error('not a number');
  return n;
};
const text = (v: unknown): string => {
  const s = v instanceof Uint8Array ? new TextDecoder().decode(v) : v;
  if (typeof s !== 'string') throw new Error('not a text');
  return s;
};
const id = (v: unknown) => nativeId(v);
const maybe = <T>(f: Fields, n: number, read: (v: unknown) => T): T | null => (f.has(n) ? read(f.get(n)) : null);
const ids = (v: unknown): string[] => (Array.isArray(v) ? v.map(id) : []);
/** A run is a number (a form's) or an id (an activity's). */
const run = (v: unknown): string => (typeof v === 'number' || typeof v === 'bigint' ? String(v) : id(v));

/** Each event's row, from its fields, the node it was written at, and its time. */
const READ: Record<string, (f: Fields, node: unknown, at: number) => Wrote | null> = {
  'move-started': (f, _, at) => ({ t: 'walk', at, body: id(f.get(1)), to: maybe(f, 6, id) }),
  'move-ended': (f, _, at) => ({ t: 'walked', at, body: id(f.get(1)), how: maybe(f, 2, text) ?? 'done', ...(f.has(7) ? { short: num(f.get(7)) } : {}) }),
  'act-deadline': (f, _, at) => ({ t: 'due', at, body: id(f.get(1)), by: num(f.get(5)) }),
  'form-started': (f, node, at) => { const body = id(f.get(2)), n = id(node); return { t: 'act', at, body, run: run(f.get(1)), thing: n === body ? null : n }; },
  'form-ended': (f, _, at) => ({ t: 'acted', at, body: id(f.get(2)), run: run(f.get(1)), how: text(f.get(3)) }),
  'act-ended': (f, _, at) => { const act = maybe(f, 12, text)?.replace(/^.*:/, ''), body = id(f.get(1)), to = maybe(f, 13, id); return maybe(f, 2, text) === 'done' && act ? { t: 'done', at, body, act, to: to === body ? null : to } : null; },
  'form-move': (f, _, at) => ({ t: 'move', at, move: moveRec(f.get(3) as Fields, f.get(1)) }),
  said: (f, node, at) => ({ t: 'said', at, body: id(node), length: num(f.get(4)), reach: num(f.get(2)), to: maybe(f, 5, id), heard: ids(f.get(3)) }),
  'said-privately': (f, node, at) => ({ t: 'private', at, body: id(node), talk: id(f.get(1)), members: ids(f.get(3)) }),
  offer: (f, _, at) => ({ t: 'offer', at, offer: id(f.get(1)), kind: text(f.get(2)), by: id(f.get(5)), asked: ids(f.get(3)), until: num(f.get(4)), thing: maybe(f, 6, id), group: f.has(7) }),
  'offer-declined': (f, _, at) => ({ t: 'declined', at, offer: id(f.get(1)), bodies: ids(f.get(3)), pair: null }),
  'offer-lapsed': (f, _, at) => ({ t: 'lapsed', at, offer: id(f.get(1)), bodies: ids(f.get(3)), pair: maybe(f, 4, id) }),
  'activity-proposed': (_, node, at) => ({ t: 'proposed', at, place: id(node) }),
  'activity-joined': (f, node, at) => { const offer = maybe(f, 1, id), n = id(node); return { t: 'joined', at, activity: offer === null || offer === n ? n : null, offer, until: maybe(f, 2, num) }; },
  'activity-started': (_, node, at) => ({ t: 'started', at, activity: id(node) }),
  'activity-left': (_, node, at) => ({ t: 'left', at, activity: id(node) }),
  'activity-ended': (f, _, at) => ({ t: 'closed', at, activity: id(f.get(1)), why: maybe(f, 2, text) ?? 'souls:activity-ended' }),
  'activity-expired': (f, node, at) => ({ t: 'closed', at, activity: maybe(f, 1, id) ?? id(node), why: 'souls:activity-expired' }),
  given: (f, _, at) => ({ t: 'given', at, offer: id(f.get(1)), thing: id(f.get(2)), from: id(f.get(3)), to: id(f.get(4)) }),
};

/** One named event as a row: its name, its fields, the node it was written at and its time. Null for an event of another name,
 *  and for one that cannot be read (as gestures are: it says nothing). */
export function toldOf(name: unknown, fields: unknown, node: unknown, at: number): Wrote | null {
  const read = typeof name === 'string' && name.startsWith('souls:') && Object.hasOwn(READ, name.slice(6)) ? READ[name.slice(6)] : null;
  if (!read) return null;
  try { return read(fields instanceof Map ? fields : new Map(), node, at); } catch { return null; }
}

/** Whether an activity of this kind is a private talk itself (replica/fixtures/activities/conversation.diag): its members' words are
 *  for them alone, and its start and end say how long they talked. */
export const isTalk = (kind: string): boolean => kind.split('@')[0] === 'souls:conversation';

/** An offer whose end was in a part this page passed over is over so long after its time (µs). */
const LATE_US = 1_000_000;

type Seen = { id: string; kind: string; crewMembers?: readonly unknown[] };

/** Leaves out what the page's main thread is not to hold (see the top). One for a stream, fed in order: an offer's rows tell of it by
 *  its id alone. What cannot be told to be no private talk's is left out too. */
export class ToldRows {
  /** The offers still open: how many may still answer. */
  private readonly offers = new Map<string, { talk: boolean; group: boolean; left: number; until: number }>();

  /** `nodes`: those the same part brings; `known`: the kind of one the page had before; `to`: the part's end. */
  rows(wrote: readonly Wrote[], nodes: readonly Seen[], known: (id: string) => string | undefined, to: number): Told[] {
    const out: Told[] = [], here = new Map(nodes.map((n) => [n.id, n.kind]));
    const plain = (id: string | null) => { if (id === null) return false; const o = this.offers.get(id), kind = here.get(id) ?? known(id); return o ? !o.talk : kind !== undefined && !isTalk(kind); };
    const over = (offer: string, at: number) => { const o = this.offers.get(offer); if (this.offers.delete(offer) && !o!.talk) out.push({ t: 'over', at, offer }); };
    for (const e of wrote) switch (e.t) {
      case 'offer': {
        const { group, until, ...row } = e, talk = isTalk(e.kind);
        this.offers.set(e.offer, { talk, group, left: e.asked.length, until });
        if (!talk) out.push(row);
        break;
      }
      case 'declined': case 'lapsed': {
        const o = this.offers.get(e.offer);
        if (e.pair) { if (plain(e.pair)) out.push({ t: 'closed', at: e.at, activity: e.pair, why: 'over' }); break; }
        if (o && !o.talk && ((o.left -= e.bodies.length) <= 0 || e.t === 'lapsed')) over(e.offer, e.at);
        break;
      }
      case 'joined': {
        const { until, ...row } = e, o = e.offer === null ? undefined : this.offers.get(e.offer);
        if (o ? o.talk : !plain(e.activity)) break;
        out.push(row);
        if (!o) break;
        if (until !== null) o.until = until;
        if (--o.left <= 0 || (o.group && until === null)) over(e.offer!, e.at);
        break;
      }
      case 'given': out.push(e); over(e.offer, e.at); break;
      case 'started': case 'left': case 'closed': if (plain(e.activity)) out.push(e); break;
      // it does not name its activity: only the part's new ones can say that it is no talk
      case 'proposed': { const made = nodes.filter((n) => n.crewMembers && known(n.id) === undefined); if (made.length && !made.some((n) => isTalk(n.kind))) out.push(e); break; }
      default: out.push(e);
    }
    for (const [id, o] of [...this.offers]) if (o.until + LATE_US < to) over(id, to);
    return out;
  }
}

/** Rows kept for the next picture, the newest: about half a minute of a busy world. */
const KEPT = 2000;

/** The rows of a stream's parts on their way to the page. A page may play a part without showing it, and may take its copy of the world
 *  anew and play parts a second time: each part's rows are read once, in order, and told once, with the first picture that holds the part.
 *  Of an activity whose node came in a part that was not shown, only its offer is told: its kind is not known then. */
export class ToldParts {
  private readonly rows = new ToldRows();
  private kept: { n: number; to: number; rows: Told[] }[] = [];
  private count = 0;
  private last = -1;
  private to: number | null = null;
  private all = false;

  /** What part `n` of this generation wrote; nothing if it was read before. The rest as `ToldRows.rows` has it. */
  add(n: number, wrote: readonly Wrote[], nodes: readonly Seen[], known: (id: string) => string | undefined, to: number): void {
    if (n <= this.last) return;
    this.last = n;
    const rows = this.rows.rows(wrote, nodes, known, to);
    this.kept.push({ n, to, rows });
    for (this.count += rows.length; this.count > KEPT && this.kept.length > 1; this.all = false) this.count -= this.kept.shift()!.rows.length;
  }

  /** The stream's next generation, whose parts are counted from 0 again. `missed`: the last one was not played to its end. */
  next(missed: boolean): void {
    this.last = -1;
    if (missed) { this.kept = []; this.count = 0; this.all = false; } else for (const k of this.kept) k.n = -1;
  }

  /** The rows of the parts up to `n` that were not taken yet. `to`: up to when the world is told with them; `all`: nothing was left out
   *  between these and those taken before. Null before any part. */
  take(n: number): { rows: Told[]; to: number; all: boolean } | null {
    const out = this.kept.filter((k) => k.n <= n), all = this.all;
    this.kept = this.kept.slice(out.length);
    const rows = out.flatMap((k) => k.rows);
    this.count -= rows.length;
    this.to = out.at(-1)?.to ?? this.to;
    this.all = true;
    return this.to === null ? null : { rows, to: this.to, all };
  }
}

/** The rows of a list of log entries (`{2: at, 6: node, 8: events}`), as a history bundle's view holds them (`6: {8}`), as the page's
 *  worker would pass them on: `keep` the same from one list to the next, `nodes` and `known` as `ToldRows.rows` has them, `to` the end of the
 *  time the list covers (left out: its last row's). */
export function toldIn(entries: unknown, keep = new ToldRows(), nodes: readonly Seen[] = [], known: (id: string) => string | undefined = () => undefined, to?: number): Told[] {
  const out: Wrote[] = [];
  for (const e of Array.isArray(entries) ? entries : []) if (e instanceof Map) for (const v of (e.get(8) as unknown[] | undefined) ?? []) {
    const row = v instanceof Map ? toldOf(v.get(1), v.get(2), e.get(6), Number(e.get(2))) : null;
    if (row) out.push(row);
  }
  return keep.rows(out, nodes, known, to ?? out.at(-1)?.at ?? -Infinity);
}
