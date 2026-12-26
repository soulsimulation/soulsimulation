// #10941: what the world tells everyone about when things start and end, read from its named events: one row an event, in the
// order they were written. The live stream's parts and a recording's bundles hold the same events and are read by the same
// function. Only events the page already receives are read (the public stream's, `PublicPlayer::events`), and of each only what
// is named here: a line's words are not, nor a move's words on what was in its way. A private turn says who and when, nothing else.
import { nativeId } from './carry-fields.ts';
import { moveRec } from './move-record.ts';
import type { MoveRec } from './source.ts';

/** World times are µs; a body, thing, activity or offer is its node id as the page keys it. */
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
  /** `souls:form-move`: one move with its phase ends (move-record.ts); again, with `move.ended`, when it is let go or cut. */
  | { t: 'move'; at: number; move: MoveRec }
  /** `souls:said` (replica speech.rs): `length` µs, `reach` mm, whom it was said to, and the hearers where the world names them. */
  | { t: 'said'; at: number; body: string; length: number; reach: number; to: string | null; heard: string[] }
  /** `souls:said-privately` (sim speech/mod.rs `private_record`): it has no length, on purpose. */
  | { t: 'private'; at: number; body: string; talk: string; members: string[] }
  /** `souls:offer` (sim activity/offer.rs `offer`): `offer` is also the id of the activity it is for; `thing`: what a give hands over;
   *  `group`: all who accept come into that one activity (else each makes a pair of its own). */
  | { t: 'offer'; at: number; offer: string; kind: string; by: string; asked: string[]; until: number; thing: string | null; group: boolean }
  /** `souls:offer-declined`, `souls:offer-lapsed`: the bodies that said no, or that never answered; `pair`: an accepted pair that never started. */
  | { t: 'declined' | 'lapsed'; at: number; offer: string; bodies: string[]; pair: string | null }
  /** `souls:activity-joined` (offer.rs `accept`, mod.rs `join`): `activity` null when an accept made a pair of its own; `until`: how
   *  long the offer stays open now. */
  | { t: 'joined'; at: number; activity: string | null; offer: string | null; until: number | null }
  /** `souls:activity-proposed` (mod.rs `propose`): written at its place; the activity is the node that came with it. */
  | { t: 'proposed'; at: number; place: string }
  /** `souls:activity-started`, `-left`: who left is not said (the members' list says it). */
  | { t: 'started' | 'left'; at: number; activity: string }
  /** `souls:activity-ended`, `-expired`: ended with nobody's leave; `why`. */
  | { t: 'closed'; at: number; activity: string; why: string }
  /** `souls:given` (offer.rs `GIVEN`). */
  | { t: 'given'; at: number; offer: string; thing: string; from: string; to: string };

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
const READ: Record<string, (f: Fields, node: unknown, at: number) => Told> = {
  'move-started': (f, _, at) => ({ t: 'walk', at, body: id(f.get(1)), to: maybe(f, 6, id) }),
  'move-ended': (f, _, at) => ({ t: 'walked', at, body: id(f.get(1)), how: maybe(f, 2, text) ?? 'done', ...(f.has(7) ? { short: num(f.get(7)) } : {}) }),
  'act-deadline': (f, _, at) => ({ t: 'due', at, body: id(f.get(1)), by: num(f.get(5)) }),
  'form-started': (f, node, at) => { const body = id(f.get(2)), n = id(node); return { t: 'act', at, body, run: run(f.get(1)), thing: n === body ? null : n }; },
  'form-ended': (f, _, at) => ({ t: 'acted', at, body: id(f.get(2)), run: run(f.get(1)), how: text(f.get(3)) }),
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
export function toldOf(name: unknown, fields: unknown, node: unknown, at: number): Told | null {
  const read = typeof name === 'string' && name.startsWith('souls:') && Object.hasOwn(READ, name.slice(6)) ? READ[name.slice(6)] : null;
  if (!read) return null;
  try { return read(fields instanceof Map ? fields : new Map(), node, at); } catch { return null; }
}

/** The rows of a list of log entries (`{2: at, 6: node, 8: events}`), as a history bundle's view holds them (`6: {8}`). */
export function toldIn(entries: unknown): Told[] {
  const out: Told[] = [];
  for (const e of Array.isArray(entries) ? entries : []) if (e instanceof Map) for (const v of (e.get(8) as unknown[] | undefined) ?? []) {
    const row = v instanceof Map ? toldOf(v.get(1), v.get(2), e.get(6), Number(e.get(2))) : null;
    if (row) out.push(row);
  }
  return out;
}
