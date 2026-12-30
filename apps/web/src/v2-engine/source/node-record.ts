// What the page reads of a node's record, one row a field, for whoever reads one: the live stream's worker, the past's
// (history-nodes.ts) and the tools that open a recording. A field that is read in one of them is read in all; one that a reader
// leaves out is named there with its reason. No DOM, no worker globals, no replica.
import { courseOf } from '../course-samples.ts';
import { carryFields, nativeId as key } from './carry-fields.ts';
import { crewPairs } from './acts-together.ts';
import { defaultFamilyOf } from './family-record.ts';
import { fieldsOf } from './kinds-state.ts';
import { roamOf } from './moving.ts';
import { encode } from './profile.ts';
import { shapeFields } from './shape-fields.ts';
import { skyFields } from './sky-record.ts';
import { withColours } from '../../gen-mesh/own-ground.ts';
import { wayRows, type NodeRec } from './source.ts';

type Fields = Map<number, unknown>;
type IdValue = [Uint8Array, number];
const num = (v: unknown): number => (typeof v === 'bigint' ? Number(v) : (v as number));
const hex = (b: Uint8Array) => Array.from(b, (x) => x.toString(16).padStart(2, '0')).join('');
const text = new TextDecoder(), bytes = (v: unknown): v is Uint8Array => v instanceof Uint8Array;
const rows = (v: unknown) => (v as unknown[][]).map((r) => r.map(num)) as [number, number, number, number][];

/** A text reference has only its identity and optional removed/words fields (audience rules 6–8).
 * A kind's ordinary record may also have key 21, such as a plan's prerequisite slots, and it can be the only one there
 * (#9142): a list of numbers, or a bare number, is no identity. */
export const refOf = (v: unknown): string | null => {
  if (!(v instanceof Map) || !v.has(21) || [...v.keys()].some((k) => k !== 21 && k !== 22 && k !== 23)) return null;
  const id = v.get(21);
  return Array.isArray(id) && bytes(id[0]) ? key(id as IdValue) : null;
};
/** The key of a name's hash (field 4), kept apart from `{21: id}` references. */
export const nameKey = (b: Uint8Array) => `n:${hex(b)}`;
const PLACE_NAME = 4, ALIASES = 101, WHAT = 106, PLACE_IN = 107, PART_BOX = 108; // the catalog's fields (docs/design/soul-catalog.md)
const NAME = 30, DESCRIPTION = 31;
const COURSE = 80; // a moving node's course (#3603)
const SEATS = 88; // N14: the courses of a ride's seats that move with their cabins, by slot

const READ = {
  roam: (rec, f) => { Object.assign(rec, roamOf(f, encode)); }, // #10179: a thing the world itself moves
  // The importer's fields share numbers with a kind's own state fields (a fridge's `open` is field 1): each is read
  // only in the shape the importer writes it.
  made: (rec, f) => {
    const o = f.get(1), d = f.get(2), p = f.get(19);
    if (typeof o === 'string' && bytes(d)) (rec.defines = o), (rec.entry = d); // #3697: a creator's kind
    // W3: its def's params (import-eden's field 19, today's JSON text); #11801: a placed thing's too, which has no origin. An undo leaves `{}` where none were: as none
    if (bytes(p)) try { const v = JSON.parse(text.decode(p)); if (v && typeof v === 'object' && !Array.isArray(v) && Object.keys(v).length) rec.params = v; } catch { /* drawn with the def's defaults */ }
    if (!bytes(o)) return;
    rec.origin = text.decode(o);
    // W2 (0.135): the def it was imported from (import-eden's field 2), which the old page draws it by
    if (bytes(d) || typeof d === 'string') rec.def = typeof d === 'string' ? d : text.decode(d);
  },
  // the defs the world defines itself, on the open ground (import-eden's field 102: [[ref, today's JSON text] …])
  defBodies: (rec, f) => { const own = f.get(102); if (Array.isArray(own)) rec.defBodies = own.flatMap((r) => (Array.isArray(r) && bytes(r[0]) && bytes(r[1]) ? [[text.decode(r[0]), text.decode(r[1])] as [string, string]] : [])); },
  // the open ground's palette (import-eden's field 103, `souls:<palette>`), which the page colours its ground by
  // and its own colours (177, #11569) in that name
  groundPalette: (rec, f) => { const palette = f.get(103), named = withColours(typeof palette === 'string' ? palette : '', f.get(177)); if (named && f.has(25)) rec.groundPalette = named; else if (!f.has(25) && f.has(177)) rec.ownColours = f.get(177); },
  shape: (rec, f) => { shapeFields(rec, f); },
  solids: (rec, f) => { if (Array.isArray(f.get(12))) rec.solids = rows(f.get(12)); },
  ways: (rec, f) => { const ways = wayRows(f.get(21), key); if (ways) rec.ways = ways; }, // E205: a floor's stair and ladder links (`sim::links::F_STAIRS`)
  // C06: a doorway's owning end, `[link, kind, x, z, yaw mdeg, width, height]` (import-eden's field 22), for the space map
  doorways: (rec, f) => { if (Array.isArray(f.get(22))) rec.doorways = (f.get(22) as unknown[]).flatMap((r) => (Array.isArray(r) && r.length >= 7 ? [r.slice(2, 7).map(num)] : [])); },
  bounds: (rec, f) => { if (f.get(20) === 'eden:extent') rec.bounds = true; }, // a place whose outline is the world's bounds: land a creator added (field 20: what a place is made from)
  ground: (rec, f) => {
    if (f.has(24)) rec.tileSize = num(f.get(24));
    const tiles = f.get(25);
    if (Array.isArray(tiles)) rec.tiles = (tiles as unknown[][]).map((t) => [num(t[0]), num(t[1]), t[2] as Uint8Array, t[3] as Uint8Array]);
    // #10197: `{1: 1, 2: [[x, z, hash, bytes], ...], 3: [x0, z0, x1, z1]}`: a large ground's sheets by name, and the box it
    // covers in metres (replica `stream::far`)
    else if (tiles instanceof Map && tiles.get(1) === 1) {
      rec.far = (tiles.get(2) as unknown[][]).map((s) => ({ x: num(s[0]), z: num(s[1]), hash: hex(s[2] as Uint8Array), bytes: num(s[3]) }));
      if (Array.isArray(tiles.get(3))) rec.farBox = (tiles.get(3) as unknown[]).map(num);
    }
  },
  named: (rec, f) => { if (f.has(NAME)) rec.name = refOf(f.get(NAME)); if (f.has(DESCRIPTION)) rec.description = refOf(f.get(DESCRIPTION)); },
  course: (rec, f) => { if (f.has(COURSE)) Object.assign(rec, courseOf(f.get(COURSE), encode)); }, // #3603: re-encoded canonically, as the record holds it
  seats: (rec, f) => { const seats = f.get(SEATS); if (seats instanceof Map) rec.seats = Object.fromEntries([...seats].map(([k, c]) => [num(k), encode(c)])); },
  body: (rec, f) => { const worn = f.get(32) as Uint8Array | undefined; if (worn?.length) rec.body = hex(worn); }, // no bytes: the worn body was taken off (#11615)
  look: (rec, f) => { if (bytes(f.get(33))) (rec as NodeRec & { look?: string }).look = text.decode(f.get(33) as Uint8Array); }, // V3: a Soul's own look's params (G2)
  // A place's name: the import's 32-byte hash, or (K18, #6069) a creator's words by reference, as are its aliases
  // (field 101) and description (106); a named place's building (107) and a labelled part's box (108).
  place: (rec, f) => {
    const placeName = f.get(PLACE_NAME), nameRef = refOf(placeName), aliases = refOf(f.get(ALIASES)), what = refOf(f.get(WHAT));
    if (bytes(placeName) && placeName.length === 32) rec.placeName = nameKey(placeName);
    else if (nameRef) (rec.placeName = nameRef), (rec.creatorNamed = true);
    if (aliases) rec.aliases = aliases;
    if (what) rec.what = what;
    const inside = f.get(PLACE_IN), box = f.get(PART_BOX);
    if (Array.isArray(inside) && Array.isArray(inside[0])) rec.placeIn = { building: key(inside[0] as IdValue), level: inside.length > 1 ? num(inside[1]) : null };
    if (Array.isArray(box) && box.length === 6) rec.partBox = box.map(num);
  },
  carried: (rec, f) => { carryFields(rec, f); const pairs = rec.crewMembers && crewPairs(f.get(5)); if (pairs) rec.crewPairs = pairs; }, // membership, holds and (#5134) where an activity's node holds its slots' riders
  state: (rec, f) => { const fields = fieldsOf(f); if (fields) rec.fields = fields; }, // #3871: its kind's state, by field number
  // #5766: its kind's text fields (a board's page) by reference, their words put in beside them (resolveWords); the
  // name and description too (#7902: a kind's text field numbered 30, a calendar entry's words, is shown on its face)
  texts: (rec, f) => { for (const [k, v] of f) { const ref = typeof k === 'number' ? refOf(v) : null; if (ref) (rec.texts ??= {})[k] = ref; } },
  sky: (rec, f) => { const sky = skyFields(f); if (sky) rec.sky = sky; }, // V19: the world node's day, night and weather
  family: (rec, f) => { const family = defaultFamilyOf(f); if (family) rec.family = family; }, // #5068: what the world's default body is made of (the world node's field 146)
} satisfies Record<string, (rec: NodeRec, f: Fields) => void>;

/** The rows a reader may leave out, by name. */
export type Row = keyof typeof READ;
const ROWS = Object.entries(READ) as [Row, (rec: NodeRec, f: Fields) => void][];

/** A node's record, as the replica gives it, read for the page; without the rows that `without` names, each with the reason. */
export function nodeRecord(v: Map<number, unknown>, without: Partial<Record<Row, string>> = {}): NodeRec {
  const pose = v.get(7) as Fields | undefined, moved = v.get(8) as Fields | undefined, f = (v.get(6) as Fields) ?? new Map();
  const rec: NodeRec = {
    id: key(v.get(1) as IdValue),
    kind: v.get(2) as string,
    parent: v.has(3) ? key(v.get(3) as IdValue) : null,
    slot: v.has(4) ? num(v.get(4)) : null,
    pos: ((pose?.get(2) as unknown[]) ?? [0, 0, 0]).map(num) as NodeRec['pos'],
    rot: ((pose?.get(3) as unknown[]) ?? [1 << 30, 0, 0, 0]).map(num) as NodeRec['rot'],
    at: moved ? num(moved.get(1)) : null,
  };
  const on = pose?.get(4) as Fields | undefined; // #11471: what it stands on or floats in, which an edit that lifts it with the ground says again
  if (on?.has(2)) rec.support = [num(on.get(1)), key(on.get(2) as IdValue), on.has(3) ? num(on.get(3)) : null];
  for (const [name, read] of ROWS) if (!without[name]) read(rec, f);
  return rec;
}
