import {entityId,layerId} from './entity-id.ts';
// 0.133 V1: kinds that exist only in the new format, drawn on the old page by its own kind layer. A creator's kind is a
// `souls:kind` node of the v2 world (replica::kinds::defined): its full name `ns:name@<hash>` (field 1) and its
// canonical `souls-entry/1` record (field 2), which the stream reader hands on as `defines` and `entry`. This module
// reads that record into the old page's own def (def/1: today's kit/2 shapes, or a mesh by its model's hash), and each
// thing of such a kind into an old entity at its world pose, and sends both to the entity layer as one `world-diff`, as
// world-state.ts sends doors and lamps. Nothing here draws: the layer draws the def as it draws any other.
//
// 0.133 V2: what a creator adds and removes. A thing of a kind the world already has (a bench beside the world's own
// benches) is drawn with the old def the world's own things of that kind have (learned from them: a node's `origin` is
// its old entity), and a thing of the world's own scene a creator removes leaves the layer. A thing moved (the world's
// own, B2-2's path in world-state.ts, or a creator's, here) moves as the layer eases any moved thing.
//
// The record's look, read as #3945 read it for the v2 page (`recordEntry`, copied, not
// imported): `geometry.parts` (kit shapes in mm, millidegrees and permille, as `souls-god define-kit` writes them) and
// `geometry.palette`. A model (K3, #3725's design: an allowed upload named by its hash, `1220` and the SHA-256 in hex)
// is `looks.model: "upload:<hash>"`; the old page fetches it from where the world serves uploads (`/v2/uploads/<hash>`,
// gatewayd #3930). A record with neither draws its bounds as one box, so the thing is never invisible; so does a thing
// of a kind the page has no entry for at all (#7242: a content kind newer than the page's build), from its solids.
import { defSchema, hashOf, coreLibrary, type StoredDef } from '@souls/world-compiler';
import { KIT_PART_NAME, KIT_ROLES } from '@souls/generators';
import { same as sameRecord } from './source/same-record.ts';
import { earlyIn } from './source/early-rows.ts';
import { alike, drawnState, inHand, kindFieldsNow, paintState, placedOf, thingState, turnOf, within, type LayerLike, type WorldDiff } from './world-state.ts';
import { isFrame, layerDraws } from './layer-draws.ts';
import { turningParts } from './seat-turns.ts';
import { planPlaces } from './plan-entry.ts';
import { libraryDef, outlineParam, placedDef, shapeOf } from './source/stream-scene.ts';
import { KIND_COVER } from './source/kind-bounds.ts';
import type { CoverFact } from '../gen-mesh/ground-cover-recipe.ts';
import { kindState, listOf, type Fields, type StateDef } from './source/kinds-state.ts';
import { isBox, setHeldKindResolver, type HeldKind } from './held-kind.ts';
import { kindEntriesGeneration, kindEntry } from './kind-entries.ts';
import type { HeldEntry } from '../people/held-entry.ts';
import { lentGrips } from '../people/held-hold.ts';
import { deckSlide, forgetText, showText } from '../gen-mesh/kits/slide.ts';
import { forgetLaid, showLaid, type Laid, type LaidRow } from '../gen-mesh/kits/laid.ts';
import { boardOf, boardWords } from './board-words.ts';
import { nameOf } from './doing.ts';
import { isLaid, planksOf } from './laid-planks.ts';
import { borderOf, borderParams, type Border } from './laid-borders.ts';
import { previewedAt } from './previewed.ts';
/** A link's Soul end as the stream writes it (`<scope>.<n>`), as a body names its Soul (`soul-<scope>-<n>`). */
/** #9293: the records a thing's laid list holds, each its cell and its look. */
const laidRows = (n: NodeLike, { field, cell, look }: NonNullable<FollowKind['laid']>): LaidRow[] => listOf(n.fields as Fields | undefined, field).map((r) => ({ cell: Number(r[cell]), value: Number(r[look]) }));
const soulKey = (end: string) => `soul-${end.replace('.', '-')}`;
import { followedText, type Follow, type FollowKind } from './followed-text.ts';
import { borrowedSign, hasPrintedWords, hasTextFaces, otherLook, panelFaces, saysAlready, signState, type SignDef } from './sign-words.ts';
import { writtenFields } from './written-fields.ts';
import { boxOnly, built, recordRead, tellBox, tellNothing } from './bad-shape.ts';
import { drawnFull, fullKit } from './full-kit.ts';
import { ownLights, saidLights, shines } from './own-lights.ts';
import { drawable } from '../../../../packages/form-rules/src/gives-off.ts';
import { doesAs } from './does-as.ts';
import { LIGHT } from '../gen-mesh/light-on.ts';
export { heldKindOf } from './held-kind.ts';

/** The reader's node record, the fields read here (source/source.ts NodeRec). */
type NodeLike = { id: string; kind: string; parent: string | null; scale?: number; pos?: [number, number, number]; rot?: [number, number, number, number];
  def?: string; defBodies?: [string,string][]; slot?: number | null; slots?: number[][]; soul?: string | null; origin?: string; defines?: string; entry?: Uint8Array; tint?: [string, number][]; weathered?: number[];
  line?: number[][]; lineWidth?: number; /** #11801: the numbers a library thing is drawn by (field 19). */ params?: unknown; openings?: number[][]; outline?: number[][]; fields?: Record<number, unknown>; texts?: Record<number, string | null>; links?: [string, string][]; solids?: number[][]; surfaces?: [number, number[][]][]; gone?: true; name?: string | null; roam?: object };
type Msg = { t: 'part'; p: { nodes: NodeLike[]; removed: string[] } } | { t: 'snapshot'; s: { nodes: NodeLike[]; removed: string[] } } | { t: string };
type Json = Record<string, unknown>;

/** The definition id of a kind the world's canonical appearance binds (`appearances`). */
const APPEARANCE = 'entry:appearance:';
/** The engine's generic kind a creator's definition is a node of. */
export const DEFINITION = 'souls:kind';
const obj = (v: unknown): Json | null => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Json) : null);
const point = (v: unknown): v is [number, number, number] => Array.isArray(v) && v.length === 3 && v.every((x) => typeof x === 'number' && Number.isFinite(x));
const UPLOAD = /^upload:(1220([0-9a-f]{64}))$/;
/** A body (bridge.ts isBody): the bodies' adapter draws it. */
const isBody = (n: NodeLike) => !!n.soul || /:(humanoid|body)$/.test(plain(n.kind));
/** A kind's plain name: `ns:name`, without its revision. */
const plain = (k: string) => k.split('@')[0];
/** Whether a def's picture has a part that hangs and goes to and fro with whoever is in it (gen-mesh/hanging.ts). */
const hangs = (def: unknown): boolean => { const shapes = obj(obj(obj(def)?.make)?.args)?.shapes; return Array.isArray(shapes) && shapes.some((s) => obj(s)?.role === 'hang'); };
/** #11801: the kind of this world a thing is shown as (`replica::kinds::defined::F_SHOWN_AS`). */
const F_SHOWN_AS = 179;
/** #11801: how high the sill of an opening is (import-eden's `F_SILL`): what states it is an opening in the wall of the
 *  thing it is in, whose own picture shows it, and no thing to draw. */
const F_SILL = 10;
/** The namespaces of the library's own kinds (content/kinds): they keep the look they were made with. */
const LIBRARY: ReadonlySet<string> = new Set(['eden', 'mars']);

/** Entry shape lengths in mm (kit/2: metres); angles in millidegrees (kit/2: radians); `scale` and `glow` in permille. */
const LENGTH = new Set(['r', 'r2', 'h', 'round', 'width', 'depth', 'thickness', 'tube']);
const POINTS = new Set(['path', 'profile', 'polygon', 'top']);
const ANGLE = new Set(['pitch', 'yaw', 'roll', 'arc']);
const mm = (v: number) => v / 1000;

/** One record part as a kit/2 shape: a part written `from`/`to` stands at their middle, turned along them (#3945). */
export function kitShape(p: Json): Json | null {
  if (typeof p.kind !== 'string') return null;
  let s: Json = p;
  if (!point(p.at)) {
    if (!point(p.from) || !point(p.to)) return null;
    const a = p.from, b = p.to, d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]], len = Math.hypot(d[0], d[1], d[2]);
    const { from: _f, to: _t, ...rest } = p;
    s = { ...rest, at: a.map((x, i) => x + d[i] / 2) };
    // YXZ: the pitch tips +y towards +z, then the yaw turns it about +y, so +y runs from `from` to `to`
    if (len > 0) s = { ...s, pitch: (Math.acos(d[1] / len) * 180_000) / Math.PI, yaw: (Math.atan2(d[0], d[2]) * 180_000) / Math.PI, h: typeof p.h === 'number' ? p.h : len };
  }
  const out: Json = {};
  for (const [k, v] of Object.entries(s)) {
    if (k === 'at' || k === 'size' || k === 'pivot') out[k] = Array.isArray(v) ? v.map((x) => mm(Number(x))) : v;
    else if (POINTS.has(k) && Array.isArray(v)) out[k] = v.map((q) => (Array.isArray(q) ? q.map((x) => mm(Number(x))) : q));
    else if (k === 'holes' || k === 'faces') out[k] = Array.isArray(v) ? v.flatMap((x) => { try { return [inMetres(x, k)]; } catch { return []; } }) : v; // one with a number of no known unit is left out
    else if (LENGTH.has(k) && typeof v === 'number') out[k] = mm(v);
    else if (ANGLE.has(k) && typeof v === 'number') out[k] = (v / 1000) * (Math.PI / 180);
    else if ((k === 'scale' || k === 'glow') && (typeof v === 'number' || Array.isArray(v))) out[k] = Array.isArray(v) ? v.map((x) => Number(x) / 1000) : v / 1000;
    else if (k !== 'role') out[k] = v;
  }
  return out;
}

// A kind's own look (`looks.shape`, the content kinds' and a whole entry's): kit shapes in whole mm, millidegrees and
// permille, made metres, radians and fractions as the look gate makes them (tools/entry/look.mjs `shapeInMetres`, copied:
// the page imports nothing from tools/). A number under a key whose unit is not known here makes no look (the bounds box).
const SHAPE_LENGTH = new Set(['at', 'size', 'r', 'r2', 'h', 'round', 'profile', 'path', 'polygon', 'p', 'pivot', 'width', 'height', 'depth', 'holes', 'top', 'w']);
const SHAPE_ANGLE = new Set(['roll', 'arc', 'yaw', 'pitch']);
const ROLES: ReadonlySet<string> = new Set(KIT_ROLES);
function inMetres(v: unknown, key = ''): unknown {
  if (Array.isArray(v)) return v.map((x) => inMetres(x, key));
  if (v && typeof v === 'object') return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, inMetres(x, k)]));
  if (typeof v !== 'number') return v;
  if (SHAPE_LENGTH.has(key)) return v / 1000;
  if (SHAPE_ANGLE.has(key)) return (v * Math.PI) / 180_000;
  if (key === 'segments' || key === 'seed' || key === 'cells') return v;
  if (key === 'scale' || key === 'glow') return v / 1000;
  throw new Error(`looks.shape: no unit for ${key}`);
}
/** An entry's state field as the def declares it (look.mjs `defOf`): what a shape's `when` and the looks table read. */
export type EntryField = { n: number; type: string; unit?: string; values?: string[]; default?: unknown };
const pictured = (state: unknown) => Object.entries(obj(state) ?? {}).filter((e): e is [string, EntryField] => !!obj(e[1]) && typeof (e[1] as Json).n === 'number' && !['text', 'list', 'schedule'].includes(String((e[1] as Json).type)));
const defaultOf = (f: EntryField) => (f.type === 'timed' ? obj(f.default)?.value : f.default);
/** A whole-number state value as the picture draws it (permille is a fraction). */
export const drawnValue = (f: EntryField, v: unknown) => (f.type === 'int' && f.unit === 'permille' && typeof v === 'number' ? v / 1000 : v);
/** #5766: a face of `looks.shape.faces` that shows one of the entry's text fields (a board's `page`), drawn by the sign
 *  mesh as a slide: `at` (its centre), `width`, `height` in mm, `pitch`/`yaw` in millidegrees, `lit` (it glows while it
 *  shows words), `bg`/`ink` while it does, `off` while the field is empty. Metres and radians here. */
export type TextFace = { shows: string; at: [number, number, number]; w: number; h: number; pitch?: number; yaw?: number; lit: boolean; bg?: string; ink?: string; off?: string; slide: true };
const HEX = /^#[0-9a-fA-F]{6}$/;
const IDENT = /^[a-z][a-z0-9_]*$/;
/** #9130: a face's `shows` as the key its words are kept under: its own text field's name, or, for a face that follows
 *  (`{"link", "field", "else"}`: field `field` of the thing its own thing's link names), `<link>.<field>` with what it
 *  follows; null when it names neither. */
function shown(shows: unknown, state: Json): { key: string; follow?: Follow; slide?: number } | null {
  if (typeof shows === 'string') return obj(state[shows])?.type === 'text' ? { key: shows } : null;
  const s = obj(shows);
  // #8654: a live board: its words are kept under `board` (board-words.ts makes them)
  if (s && obj(s.board)) return { key: 'board' };
  // #9129: one slide of a deck this thing holds: its words are kept under the deck's field; `slide` is the number of the
  // int field that says which
  if (s && !('link' in s) && typeof s.field === 'string' && obj(state[s.field])?.type === 'text') {
    const n = typeof s.slide === 'string' ? obj(state[s.slide]) : null;
    return { key: s.field, ...(n?.type === 'int' && typeof n.n === 'number' ? { slide: n.n } : {}) };
  }
  if (!s || typeof s.link !== 'string' || typeof s.field !== 'string' || !IDENT.test(s.link) || !IDENT.test(s.field)) return null;
  const own = typeof s.else === 'string' ? obj(state[s.else]) : null, key = `${s.link}.${s.field}`;
  return { key, follow: { key, link: s.link, field: s.field, ...(own?.type === 'text' && typeof own.n === 'number' ? { else: own.n } : {}) } };
}
/** The entry's text faces, each naming a text field of its state, or (#9130) one of a thing it follows; a face that
 *  names none, or is malformed, is left out. */
export function textFaces(entry: Json): TextFace[] {
  const faces = obj(obj(entry.looks)?.shape)?.faces, state = obj(entry.state) ?? {};
  if (!Array.isArray(faces)) return [];
  return faces.flatMap((v) => {
    const f = obj(v), named = f ? shown(f.shows, state) : null;
    if (!f || !named || !point(f.at) || typeof f.width !== 'number' || typeof f.height !== 'number' || f.width <= 0 || f.height <= 0) return [];
    const angle = (x: unknown) => (typeof x === 'number' ? (x * Math.PI) / 180_000 : undefined), colour = (x: unknown) => (typeof x === 'string' && HEX.test(x) ? x : undefined);
    const out: TextFace = { shows: named.key, at: f.at.map(mm) as [number, number, number], w: mm(f.width), h: mm(f.height), lit: f.lit === true, slide: true };
    for (const [k, x] of [['pitch', angle(f.pitch)], ['yaw', angle(f.yaw)], ['bg', colour(f.bg)], ['ink', colour(f.ink)], ['off', colour(f.off)]] as const) if (x !== undefined) (out as Record<string, unknown>)[k] = x;
    return [out];
  });
}
/** #9293: the entry's `looks.shape.laid` in metres, and the list field it reads, or null: none, or one the entry check would
 *  refuse (a list that is not for everyone is never drawn). */
export function laidOf(entry: Json): { laid: Laid; field: StateDef; cell: string; look: string } | null {
  const shape = obj(obj(entry.looks)?.shape), l = obj(shape?.laid), f = l && typeof l.field === 'string' ? obj(obj(entry.state)?.[l.field]) : null, of = obj(f?.of);
  if (!l || !f || !of || f.type !== 'list' || typeof f.n !== 'number' || obj(f.audience)?.rule !== 'everyone') return null;
  if (typeof l.cell !== 'string' || typeof l.look !== 'string' || obj(of[l.cell])?.type !== 'int' || obj(of[l.look])?.type !== 'int') return null;
  if (typeof l.columns !== 'number' || l.columns < 1 || !point(l.first) || !point(l.column) || !point(l.row)) return null;
  const looks = obj(l.looks) ?? {}, values: Laid['values'] = {}, m = (p: number[]) => p.map(mm) as [number, number, number];
  try {
    for (const [k, v] of Object.entries(obj(l.values) ?? {})) { const o = obj(v), shapes = o && looks[String(o.look)]; if (Array.isArray(shapes) && typeof o!.tint === 'string') values[k] = { shapes: inMetres(shapes) as unknown[], tint: o!.tint, ...(typeof o!.yaw === 'number' ? { yaw: inMetres(o!.yaw, 'yaw') as number } : {}) }; }
  } catch { return null; }
  return { laid: { columns: l.columns, first: m(l.first), column: m(l.column), row: m(l.row), values }, field: { n: f.n, type: 'list', of }, cell: l.cell, look: l.look };
}
/** #9130: what the page knows of an entry for faces that follow: its text fields for everyone, by name, and its own
 *  following faces (followed-text.ts). */
export function followKind(entry: Json): FollowKind {
  const state = obj(entry.state) ?? {}, faces = obj(obj(entry.looks)?.shape)?.faces;
  const textFields = Object.fromEntries(Object.entries(state).flatMap(([k, v]) => { const f = obj(v); return f?.type === 'text' && typeof f.n === 'number' && obj(f.audience)?.rule === 'everyone' ? [[k, f.n]] : []; }));
  const follows = (Array.isArray(faces) ? faces : []).flatMap((v) => { const s = shown(obj(v)?.shows, state); return s?.follow ? [s.follow] : []; })
    .filter((f, i, all) => all.findIndex((g) => g.key === f.key) === i);
  const decks = Object.fromEntries((Array.isArray(faces) ? faces : []).flatMap((v) => { const s = shown(obj(v)?.shows, state), n = s && !s.follow ? obj(state[s.key])?.n : undefined; return s?.slide !== undefined && typeof n === 'number' ? [[n, s.slide]] : []; }));
  const written = writtenFields(entry).filter((k) => k in textFields); // #9330
  const board = boardOf(entry), l = laidOf(entry), laid = l && { field: l.field, cell: l.cell, look: l.look };
  return { ...(laid ? { laid } : {}), ...(Object.keys(textFields).length ? { textFields } : {}), ...(written.length ? { written } : {}), ...(follows.length ? { follows } : {}), ...(Object.keys(decks).length ? { decks } : {}), ...(board ? { board } : {}) };
}
/** What a look's tags (`looks.shape.tags`) say the thing is; an entry drawn by an uploaded model or by parts may have them too. */
const tagsOf = (entry: Json): string[] => { const tags = obj(obj(entry.looks)?.shape)?.tags; return Array.isArray(tags) ? tags.filter((t): t is string => typeof t === 'string') : []; };
/** The def's make, palette and state from the entry's `looks.shape`, with its looks table; null when it has none.
 *  `goes`: its picture follows the values that change with time (`KindDef.goes`). */
function shapeLook(entry: Json, goes: boolean): { make: Json; palette: Record<string, string>; state: Json; tags: string[]; components?: Json } | null {
  const looks = obj(entry.looks), shape = obj(looks?.shape);
  if (!shape || !Array.isArray(shape.shapes) || !shape.shapes.length) return null;
  let args: Json;
  // a part a row of the table names moves, whatever its name; one that no row names and the kit does not know is fixed,
  // and so is one whose name is none
  const named = new Set(Array.isArray(looks!.table) ? looks!.table.flatMap((r) => { const row = obj(r); return [row?.part, ...Object.values(row?.do === 'pick' ? obj(row.at) ?? {} : {})]; }) : []);
  const parts = shape.shapes.map((p) => { const q = obj(p); if (!q || typeof q.role !== 'string' || ROLES.has(q.role) || (named.has(q.role) && KIT_PART_NAME.test(q.role))) return p; const { role: _r, pivot: _p, ...rest } = q; return rest; });
  try { args = inMetres({ ...(typeof shape.round === 'number' ? { round: shape.round } : {}), shapes: parts }) as Json; } catch (e) { tellBox(String(entry.kind), e); return null; }
  const fields = pictured(entry.state);
  // A row of a field the kind keeps to some is left out: the page is told no such field, so its part is drawn as built,
  // always the same (a hand of cards is a fan of a few, however many its player holds).
  const kept = (row: unknown) => { const a = obj(obj(obj(entry.state)?.[String(obj(row as Json)?.field)])?.audience); return !!a && a.rule !== 'everyone'; };
  // #11025: a ride's parts that go round with its seats are drawn where those are, not turned once by the table
  const ring = turningParts(entry as Parameters<typeof turningParts>[0]), rides = (r: unknown) => { const a = obj(r as Json); return a?.do === 'rotate' && !!ring?.parts.has(String(a.part)); };
  if (Array.isArray(looks!.table)) args = { ...args, looks_table: looks!.table.filter((r) => !kept(r) && !rides(r)), looks_units: Object.fromEntries(fields.filter(([, f]) => f.unit).map(([k, f]) => [k, f.unit])) };
  const state = Object.fromEntries(fields.map(([k, f]) => [k, f.type === 'bool' ? { type: 'bool', default: f.default }
    : f.type === 'enum' ? { type: 'enum', values: f.values, default: f.default } : { type: 'number', default: drawnValue(f, defaultOf(f)), ...(goes && f.type === 'timed' ? Object.fromEntries((['min', 'max'] as const).flatMap((k) => (typeof (f as Json)[k] === 'number' ? [[k, (f as Json)[k]]] : []))) : {}) }]));
  const palette = Object.fromEntries(Object.entries(obj(shape.palette) ?? {}).filter(([, v]) => typeof v === 'string' && /^#[0-9a-fA-F]{6}$/.test(v))) as Record<string, string>;
  const tags = tagsOf(entry);
  // #5766: text faces draw through the sign mesh (`tag:sign-text`), which reads them from the args' `faces`
  const faces = textFaces(entry);
  const laid = laidOf(entry);
  if (faces.length) args = { ...args, faces };
  if (laid) args = { ...args, laid: laid.laid };
  if ((faces.length || laid) && !tags.includes('sign-text')) tags.push('sign-text');
  return { make: { kind: 'gen', gen: 'kit/2', args }, palette, state, tags, ...(ring ? { components: { spin: { axis: ring.axis, role: ring.role, rpm: 0 } } } : {}) };
}

/** A creator's kind's record (its bytes) as the old page's def, with the model's hash when it names one; null when it is
 *  not a `souls-entry/1` record. The def's name is the kind's, with its revision's hash, so a changed definition is a
 *  new def and the things placed from the old one keep theirs. Its look, in order: an uploaded model, its kit parts
 *  (`geometry.parts`), its own shape (`looks.shape`, with the state its `when`s and looks table read: `fields`), else its
 *  bounds as one box, named `…-box`, so a look that arrives later for the same kind is a new def. `plan`: the record is
 *  a building plan's (plan-entry.ts) and it draws only what stands for the plan: its marks, its frame (take-parts.ts
 *  `holderFrame`) or its bounds, never a model or kit parts of its own. */
/** #10091: a record whose shape cannot be built, or read, is the box of its size, and nothing else of the world waits for
 *  it (bad-shape.ts). `ours`: an entry of the page's own build, whose shapes its checks have built: not built here again. */
export function kindDef(full: string, bytes: Uint8Array, ours = false): KindDef | null {
  try { const d = readKind(full, bytes, ours); recordRead(full, bytes); return d; }
  catch (e) { let d = null; try { d = readKind(full, boxOnly(bytes)); } catch { /* neither */ } if (d) tellBox(full, e); else recordRead(full, bytes, e); return d; }
}
type KindDef = { def: StoredDef; model: string | null; plan?: true; fields?: Record<string, EntryField>; texts?: Record<string, number>; follow?: FollowKind; border?: Border; points?: Record<string, { role: string; at: [number, number, number] }> ; cover?: CoverFact; /** The parts whose glow is the kind's own light (own-lights.ts). */ shine?: (string | null)[];
  /** #11731: the library thing its record says it was made like, whose doings it has (does-as.ts). */ like?: StoredDef;
  /** Its picture follows its values that change with time: a creator's kind does, and one with a part that is thrown (#12206); the library's others are drawn by the default. */ goes?: true };
const throws = (entry: Json) => { const t = obj(entry.looks)?.table; return Array.isArray(t) && t.some((r) => obj(r)?.do === 'throw'); };
/** The library's definition of the kind a record names, if it is one. */
const likeOf = (kind: unknown): StoredDef | undefined => (typeof kind === 'string' && LIBRARY.has(kind.split(':')[0]) ? libraryDef(kind) : undefined);
function readKind(full: string, bytes: Uint8Array, ours = false): KindDef | null {
  const entry = obj(JSON.parse(new TextDecoder().decode(bytes)));
  if (!entry || entry.format !== 'souls-entry/1') return null;
  const m = /^([^:@]+):([^@]+)@([0-9a-f]+)/i.exec(full);
  if (!m) return null;
  // a def's name has 48 characters at most, `-box` among them; a kind's may be longer: its beginning, then a hash of all of it
  const long = `v2-${m[1]}-${m[2]}-${m[3].slice(-12)}`.toLowerCase().replace(/[^a-z0-9-]/g, '-'), name = long.length <= 44 ? long : `${long.slice(0, 27)}-${hashOf(full).slice(0, 16)}`;
  const g = obj(entry.geometry) ?? {}, b = Array.isArray(g.bounds_mm) && point(g.bounds_mm) ? g.bounds_mm : [1000, 1000, 1000];
  const box = b.map((x) => Math.max(0.01, mm(x))) as [number, number, number];
  const palette = Object.fromEntries(Object.entries(obj(g.palette) ?? {}).filter(([, v]) => typeof v === 'string' && /^#[0-9a-fA-F]{6}$/.test(v)));
  const shapes = (Array.isArray(g.parts) ? g.parts : []).map((p) => (obj(p) ? kitShape(p as Json) : null)).filter((s): s is Json => !!s);
  const upload = UPLOAD.exec(String(obj(entry.looks)?.model ?? ''));
  const goes = (!ours && !LIBRARY.has(m[1])) || throws(entry);
  const own = upload || shapes.length ? null : shapeLook(entry, goes), boxed = !upload && !shapes.length && !own;
  const make = upload ? { kind: 'mesh' as const, asset: upload[2] } : own ? own.make
    : { kind: 'gen' as const, gen: 'kit/2', args: { shapes: shapes.length ? shapes : [{ kind: 'box', at: [0, box[1] / 2, 0], size: box, color: '#b8a58a' }] } };
  const colours = own ? { ...palette, ...own.palette } : palette;
  // a creator's own shapes with all the kit can do, and the light their glow throws (full-kit.ts says for which)
  const whole = make.kind === 'gen' && !boxed && goes && drawnFull(own ? obj(obj(entry.looks)?.shape)?.v : g.v);
  if (whole) make.args = fullKit(make.args as Parameters<typeof fullKit>[0]);
  const shine = whole ? ownLights((make.args as { shapes: unknown[] }).shapes, colours as Record<string, string>, (make.args as Json).looks_table) : null;
  if (shine && shine.gain > 1) make.args = { ...(make.args as Json), glow_gain: shine.gain };
  const lights = shine?.lights ?? (upload ? saidLights(obj(entry.looks)!.lights) : []);
  if (make.kind === 'gen' && !boxed && !ours) built(make.args);
  // The layer caches definitions by ref. A late world appearance can replace a build's board
  // for the same kind and revision, so both the kind and the actual entry identify the mesh.
  const card = obj(entry.text)?.card;
  const named = boxed ? `${name}-box` : obj(own?.make.args)?.laid ? `v2-laid-${hashOf([full, entry]).slice(0, 32)}` : name;
  // #11074: a kind whose look's tags say `boat` lies in the water and moves with it as the library's boats do
  // (gen-mesh/motion.ts isBoat), whatever draws it: its shape, its parts or an uploaded model; its box alone does not
  const boat = !boxed && tagsOf(entry).includes('boat'), tags = own?.tags ?? (boat ? ['boat'] : []);
  const def = defSchema.parse({ schema: 'def/1', name: named, version: 1, description: typeof card === 'string' ? card.slice(0, 4000) : '', form: 'point', make,
    size: { box }, ...(Object.keys(colours).length ? { palette: colours } : {}), ...(own && Object.keys(own.state).length ? { state: own.state } : {}),
    ...(tags.length ? { tags } : {}), ...(boat ? { anchor: 'float' } : {}), ...(own?.components || lights.length ? { components: { ...own?.components, ...(lights.length ? { lights } : {}) } } : {}) });
  // what it gives off (steam, smoke, sparks, drops: fx/given-off.ts), with the state its rows read, for a model of its own too
  const gives = boxed ? [] : drawable(obj(entry.looks)?.gives_off, obj(entry.geometry)?.bounds_mm), told = pictured(entry.state), asked = new Set(gives.map((r) => r.field));
  if (gives.length) Object.assign(def, { gives_off: { rows: gives, units: Object.fromEntries(told.filter(([, f]) => f.unit).map(([k, f]) => [k, f.unit])) } }, own ? {} : { state: Object.fromEntries(told.filter(([k]) => asked.has(k)).map(([k, f]) => [k, { default: drawnValue(f, defaultOf(f)), ...(f.type === 'timed' ? { min: (f as Json).min, max: (f as Json).max } : {}) }])) });
  // #11731: made like a library thing, it does by itself what that does, in the state that thing would be in
  const like = own && goes ? likeOf(obj(entry.looks)!.like) : undefined;
  if (like) Object.assign(def, { like: like.name, components: doesAs(def, own!.make.args as Json, like), state: { ...like.state, ...def.state } });
  const { budget: _b, ...hashable } = def;
  const fields = own ? Object.fromEntries(told) : asked.size ? Object.fromEntries(told.filter(([k]) => asked.has(k))) : undefined;
  // #5766: the text fields its faces show, by name, with their numbers (a node's `texts` are by number)
  const followed = followKind(entry), following = new Set((followed.follows ?? []).map((f) => f.key));
  const texts = own ? Object.fromEntries(textFaces(entry).filter((f) => !following.has(f.shows) && f.shows !== 'board').map((f) => [f.shows, Number((obj(entry.state)![f.shows] as Json).n)])) : {};
  const plan = !upload && (!shapes.length || g.frame === true) && planPlaces(entry) !== null;
  const cover = coverFact(entry.ground), border = borderOf(g); // #11141: how a thing of it stands along its line
  return { def: { ...def, budget: { tris: 0, bytes: 0, textures: 0 }, hash: hashOf(hashable), ref: `${named}@1`, by: 'v2', born: 0 }, model: upload ? upload[1] : null, ...(plan ? { plan: true as const } : {}), ...(goes ? { goes: true as const } : {}), ...(like ? { like } : {}),
    ...(shine?.lights.length ? { shine: shine.parts } : {}), ...(cover ? { cover } : {}), ...(border ? { border } : {}),
    ...(fields && Object.keys(fields).length ? { fields } : {}), ...(Object.keys(texts).length ? { texts } : {}), ...(followed.textFields || followed.follows || followed.decks || followed.board || followed.laid ? { follow: followed } : {}),
    points: Object.fromEntries(Object.entries(obj(entry.points) ?? {}).flatMap(([name, value]) => { const p = obj(value); return p && typeof p.role === 'string' && point(p.at_mm) ? [[name, { role: p.role, at: p.at_mm.map(mm) as [number, number, number] }]] : []; })) };
}

export {entityId} from './entity-id.ts';

/** #8371: what a kind's entry says it is as ground cover (its `ground`: plants or ground, and the palettes it lays), as
 *  the world checks it (replica `cover_of`); anything else says nothing. */
export function coverFact(v: unknown): CoverFact | undefined {
  const g = obj(v);
  if (!g || (g.cover !== 'plants' && g.cover !== 'ground') || Object.keys(g).some((k) => k !== 'cover' && k !== 'palettes')) return undefined;
  if (g.palettes === undefined) return { cover: g.cover };
  const p = g.palettes;
  if (!Array.isArray(p) || !p.length || p.length > 8 || new Set(p).size !== p.length || !p.every((x) => typeof x === 'string' && /^[a-z][a-z0-9_-]{0,31}$/.test(x))) return undefined;
  return { cover: g.cover, palettes: p as string[] };
}

type Drawn = NonNullable<ReturnType<typeof kindDef>> & { appearance?: {ref:string;hash:string;origins:readonly string[]} };
/** Whether the layer has a value as it was sent (it keeps the record of the diff it applied). */
/** #11029: a surface the library draws along a line (a bridge, a pier, a path), laid over an area instead: along the area's
 *  middle from one short end to the other, as wide as it. Four corners as they lie, else the area's box. So it is one
 *  bridge of that length; its entry's shape, laid there, has gaps, as its parts keep their size. */
export function wayOver<N extends { kind: string; line?: number[][]; lineWidth?: number; outline?: number[][] }>(n: N): N {
  if ((n.line?.length ?? 0) >= 2 || !n.outline || n.outline.length < 3) return n;
  const def = libraryDef(n.kind); if (def?.form !== 'path' || def.layer !== 'surface') return n;
  const xs = n.outline.map((p) => p[0]), zs = n.outline.map((p) => p[1]), [x0, x1, z0, z1] = [Math.min(...xs), Math.max(...xs), Math.min(...zs), Math.max(...zs)];
  const c = n.outline.length === 4 ? n.outline : [[x0, z0], [x1, z0], [x1, z1], [x0, z1]], side = (i: number) => Math.hypot(c[(i + 1) % 4][0] - c[i][0], c[(i + 1) % 4][1] - c[i][1]);
  const k = side(0) + side(2) >= side(1) + side(3) ? 1 : 0, middle = (i: number) => [0, 1].map((d) => Math.round((c[i][d] + c[(i + 1) % 4][d]) / 2));
  return { ...n, line: [middle(k + 2 & 3), middle(k)], lineWidth: Math.round((side(k) + side(k + 2 & 3)) / 2) };
}
/** The width of a way laid over an area (`wayOver`) as its picture reads it: its def's `width`, between that field's least and
 *  most. Not of one laid along a line: the client sends 2 m for each that names none, which would make every road narrow. */
function wayWidth(def: StoredDef, w = 0): { width: number } {
  const p = (def.params.width ?? {}) as { min?: number; max?: number };
  return { width: Math.min(p.max ?? Infinity, Math.max(p.min ?? 0, mm(w))) };
}
const holds = (has: unknown, sent: unknown): boolean => has === sent || JSON.stringify(has ?? null) === JSON.stringify(sent ?? null);
const same = (a: Uint8Array | undefined, b: Uint8Array) => a === b || (!!a && a.length === b.length && a.every((x, i) => x === b[i]));
/** A value of a thing's state as its picture reads it. A timed one goes as its three stored numbers: what it is at the
 *  moment shown is worked out where it is drawn (gen-mesh/vocab-look.ts), with nothing sent. */
type Shown = boolean | number | string | { value: number; per_s: number; set_us: number };
/** A thing's state as its def's picture reads it, from its node's fields: a permille as a fraction. A timed value goes
 *  only where the kind's picture follows it (`KindDef.goes`). */
export function lookState(fields: Fields | undefined, defs: Record<string, EntryField>, goes = false): Record<string, Shown> {
  const out: Record<string, Shown> = {};
  for (const [k, v] of Object.entries(kindState(fields, defs))) {
    if (typeof v === 'boolean' || typeof v === 'string') out[k] = v;
    else if (typeof v === 'number' || typeof v === 'bigint') out[k] = drawnValue(defs[k], Number(v)) as number;
    else if (goes) out[k] = { value: Number(v.value), per_s: Number(v.per_s), set_us: Number(v.set_us) };
  }
  return out;
}

/** #9330: a kind drawn by its own shape in a library model's place lights the room as that model does (a television's
 *  screen), while it runs (`shownState`). */
function lit(d: Drawn | null, was: { light?: unknown; lights?: unknown } | undefined): Drawn | null {
  if (!d || (!was?.light && !was?.lights)) return d;
  const components = { ...d.def.components, ...(was.light ? { light: was.light } : {}), ...(was.lights ? { lights: was.lights } : {}) } as StoredDef['components'];
  return { ...d, def: { ...d.def, components, ref: d.def.ref.replace(/@1$/, '-lit@1'), name: `${d.def.name}-lit`, hash: hashOf([d.def.hash, components]) } };
}
/** `lookState`, and for a kind that lights the room, whether it runs: `on`, from its field that can be `off`. */
export function shownState(fields: Fields | undefined, d: Drawn): Record<string, Shown> {
  const has = lookState(fields, d.fields!, d.goes), out = d.like ? { ...drawnState(has as Parameters<typeof drawnState>[0], d.like), ...has } : has, c = d.def.components as { light?: unknown; lights?: unknown } | undefined;
  if (d.shine) {
    const args = (d.def.make as { args?: Json }).args ?? {}, held = { ...Object.fromEntries(Object.entries(d.def.state ?? {}).map(([k, f]) => [k, (f as { default?: unknown }).default])), ...out };
    const lit = shines(d.shine, args.looks_table, held, args.looks_units as Record<string, string>);
    return d.like ? { ...out, [LIGHT]: lit } : lit ? out : { ...out, on: false }; // light-on.ts
  }
  const power = c?.light || c?.lights ? Object.keys(d.fields!).find((k) => d.fields![k].values?.includes('off')) : undefined;
  return power && !('on' in out) ? { ...out, on: out[power] !== 'off' } : out;
}

/** A thing in a hand, its paint and its state as its kind's own shape shows them. A large whole number is kept there as `{big}`
 *  (held-entry.ts). */
const heldPaint = (entry: HeldEntry) => ({ ...paintState({ tint: entry.tint?.map(([name, colour]) => [name, colour]) }), ...(entry.state?.weathered !== undefined ? { weathered: entry.state.weathered } : {}) });
function heldState(entry: HeldEntry, d: Drawn): Record<string, Shown> {
  const fields = Object.fromEntries(Object.entries(entry.fields ?? {}).map(([n, v]) => { const big = obj(v)?.big; return [n, typeof big === 'string' && /^-?\d+$/.test(big) ? BigInt(big) : v]; }));
  return { ...(d.fields ? shownState(fields as Fields, d) : entry.state ?? {}), ...heldPaint(entry) };
}
/** Whether a picture by a kind's own shape can show this field: its shapes or its table name it, or it says whether the thing
 *  runs; a kind with tags is drawn by code that may read any of them. */
const looksText = new WeakMap<object, string>();
const reads = (d: Drawn, k: string): boolean => {
  const make = d.def.make as unknown as { args?: Record<string, unknown> };
  let text = looksText.get(make);
  if (text === undefined) { const { looks_units: _u, ...args } = make.args ?? {}; looksText.set(make, text = JSON.stringify([args, (d.def as { gives_off?: unknown }).gives_off])); }
  return !!d.def.tags?.length || k === 'on' || k === 'lit' || k === LIGHT || new RegExp(`(?<![\\w-])${k}(?![\\w-])`).test(text); // `"field":"full"` in a table, `@full&!open` in a `when`
};

/** What the look of a thing reads of a frame it is in or on, at any depth: where that stands (`placedOf`), whether it is a
 *  body (`inHand`), and the layer's thing it is (`entityOf`). */
const UNDER = ['parent', 'slot', 'slots', 'pos', 'rot', 'kind', 'soul', 'origin'] as const satisfies readonly (keyof NodeLike)[];

/** Older kits can picture a holder and its contents together. Only split a literal copy:
 *  every shape of the frame, then every shape of the item at one common vertical offset. */
function picturesBoth(whole: StoredDef | undefined, frame: StoredDef, item: StoredDef): boolean {
  const kit = (d?: StoredDef): unknown[] => {
    const m = d?.make;
    const shapes = m?.kind === 'gen' && m.gen === 'kit/2' ? obj(m.args)?.shapes : null;
    return Array.isArray(shapes) ? shapes : [];
  };
  const a = kit(whole), b = kit(frame), c = kit(item);
  if (!b.length || !c.length || a.length !== b.length + c.length || !sameRecord(a.slice(0, b.length), b)) return false;
  let offset: number | undefined;
  return c.every((part, i) => {
    const p = obj(part), q = obj(a[b.length + i]);
    if (!p || !q || !point(p.at) || !point(q.at)) return false;
    const dy = q.at[1] - p.at[1];
    offset ??= dy;
    const { role: _role, ...shape } = p;
    // An imported radian angle and one converted from millidegrees can differ in the last bit.
    if (typeof shape.pitch === 'number' && typeof q.pitch === 'number' && Math.abs(shape.pitch - q.pitch) < 1e-12) shape.pitch = q.pitch;
    return Math.abs(dy - offset) < 1e-6 && sameRecord({ ...shape, at: [p.at[0], q.at[1], p.at[2]] }, q);
  });
}

/** What the stream says of the creator's kinds and the things of them, kept as parts arrive; `next` makes the diff. */
export class CreatorKinds {
  private nodes = new Map<string, NodeLike>();
  /** import-eden's first companion keeps this origin in a hand and after being put down. */
  private readonly companions = new Map<string, string>();
  private companion(was?: NodeLike, now?: NodeLike): void {
    if (was?.origin === now?.origin && was?.gone === now?.gone && was?.kind === now?.kind && was?.def === now?.def) return;
    if (was?.origin?.endsWith('-with-1')) { this.companions.delete(was.origin); this.due = null; }
    if (now?.origin?.endsWith('-with-1') && !now.gone) { this.companions.set(now.origin, now.id); this.due = null; }
  }
  private frameOnly(n: NodeLike, original: string, model: NonNullable<LayerLike['model']>): Drawn | undefined {
    if (!n.origin || n.def !== original || n.slots?.length !== 1 || n.slots[0][0] !== 1 || this.defs.has(n.kind)) return;
    const id = this.companions.get(n.origin + '-with-1'), child = id && this.nodes.get(id);
    if (!child || child.def !== plain(child.kind) || this.defs.has(child.kind)) return;
    const item = this.shapes.get(child.kind), bytes = kindEntry(plain(n.kind));
    if (!item || !bytes || isBox(item.def)) return;
    const frame = this.shapes.get(n.kind) ?? kindDef(n.kind, bytes, true);
    if (frame && picturesBoth(model.resolvedDef?.(original) as StoredDef | undefined, frame.def, item.def)) return frame;
  }
  /** Defs by the full kind name they draw, and each definition node's full name. */
  private defs = new Map<string, Drawn>();
  private definers = new Map<string, string>();
  /** What the layer was last sent: each thing's def and place. */
  private sent = new Map<string, string>();
  /** #8874: the sequence of the newest diff from the log that puts each thing: until the layer is past it, it may still
   *  apply it, so one not drawn now is still to be taken out once it is. */
  private readonly puts = new Map<string, number>();
  /** #8364: the things taken out of the layer because they are in a hand: each set down is drawn where it rests at once. */
  private inHands = new Set<string>();
  /** K5: the things last sent tilted. */
  private readonly tilted = new Set<string>();
  /** V2: the old def each kind's own things have in the layer (its plain name → the def's ref), and the old entities
   *  whose nodes a creator removed. */
  private oldDefs = new Map<string, string>();
  private gone = new Set<string>();
  /** W2: content kinds' own shapes (take-parts.ts), by full and plain name: after the old and library defs. */
  private shapes = new Map<string, Drawn>();
  /** #7242: the box each kind the page has no entry for is drawn as (`solidsBox`), by full name. */
  private boxes = new Map<string, Drawn | null>();
  /** Parsed public source authority, rebuilt only when source declarations change, never on a draw lookup. */
  private sourceHashes = new Map<string, string | null>();
  /** Each definition node's entry bytes as last read (a later look for the same kind is read again). */
  private readonly read = new Map<string, Uint8Array>();
  /** Where a model's bytes are, by its upload hash (gatewayd's `/v2/uploads/<hash>`, same origin). */
  private readonly uploadUrl: (hash: string) => string;
  private readonly onModel: (sha: string, url: string) => void;
  /** #5766: where a thing's text field goes (its faces: slide.ts `showText`), as its node holds it. */
  private readonly onWords: (entity: string, field: string, held: string | null | undefined) => void;
  /** #9293: where a thing's laid list goes (laid.ts `showLaid`). */
  private readonly onLaid: (entity: string, rows: readonly LaidRow[]) => void;
  /** #5508: whether plans are drawn (`kindDef`'s `plan`). No viewer sees one (Gene, 29 Nov); its creator does while God
   *  Mode's Build is open (use-v2-souls.ts), where a thing is picked by what is drawn (god-ui/BuildBar.tsx). */
  showPlans = false;
  constructor(uploadUrl: (hash: string) => string = (h) => `/v2/uploads/${h}`, onModel: (sha: string, url: string) => void = () => {}, onWords: (entity: string, field: string, held: string | null | undefined) => void = showText, onLaid: (entity: string, rows: readonly LaidRow[]) => void = showLaid) {
    this.uploadUrl = uploadUrl;
    this.onModel = onModel;
    this.onWords = onWords;
    this.onLaid = onLaid;
  }

  /** The frames the world itself has moved since the look before (WorldState.frames): what is on them glides. */
  borne: ReadonlySet<string> = new Set();
  /** What was drawn before its part and is the parts' again (source/early-rows.ts), until the next look: elsewhere, it glides. */
  private readonly confirmed = new Set<string>();

  /** Every node the stream has shown, by id (read only: the panel's Build picks and places from it). */
  get seen(): ReadonlyMap<string, NodeLike> { return this.nodes; }

  apply(nodes: NodeLike[], removed: string[]): void {
    let sourcesChanged = false;
    for (const id of removed) {
      sourcesChanged ||= this.nodes.get(id)?.defBodies !== undefined;
      const o = this.nodes.get(id)?.origin;
      if (o && !o.includes('/')) this.gone.add(o);
      if (this.nodes.has(id)) { const eid = this.entityOf(id); forgetLaid(eid); forgetText(eid); this.replaced.delete(eid); this.onBoard.delete(eid); } // #5766: its slide's words and faces go with it
      this.drop(id); this.followers?.delete(id);
      const full = this.definers.get(id);
      if (full === undefined) continue;
      this.followers = this.due = null;
      this.definers.delete(id);
      this.read.delete(id);
      const shape = id.startsWith('entry:'), into = shape ? this.shapes : this.defs;
      const remaining = [...this.definers].filter(([other]) => other.startsWith('entry:') === shape).map(([, name]) => name);
      if (!remaining.includes(full)) into.delete(full);
      if (!remaining.some(f => f.split('@')[0] === full.split('@')[0])) into.delete(full.split('@')[0]);
    }
    for (const n of nodes) {
      sourcesChanged ||= this.nodes.get(n.id)?.defBodies !== n.defBodies;
      this.keep(n);
      if (this.followers) { const k = this.followOf(n.kind); if (k?.follows || k?.board || k?.laid) this.followers.add(n.id); else this.followers.delete(n.id); }
      if (n.kind.split('@')[0] !== DEFINITION || !n.defines || !n.entry || (this.definers.get(n.id) === n.defines && same(this.read.get(n.id), n.entry))) continue;
      // #7092: a revision the world's appearance binds keeps the world's own entry; the page's build look of that name
      // (take-parts.ts: its bounds, or its looks file without points) never replaces it
      if (n.id.startsWith('entry:') && !n.id.startsWith(APPEARANCE) && this.definers.get(APPEARANCE + n.defines) === n.defines) { this.definers.set(n.id, n.defines); this.read.set(n.id, n.entry); continue; }
      const d = kindDef(n.defines, n.entry, n.id.startsWith('entry:'));
      if (!d) continue;
      this.definers.set(n.id, n.defines);
      this.read.set(n.id, n.entry);
      this.followers = this.due = null;
      // a thing names its kind by the full name, or (as the creator places it) by the plain one: the newest definition.
      // W2: a content kind's own shape (take-parts.ts, `entry:` definers) is kept apart: it draws only what nothing else does
      const into = n.id.startsWith('entry:') ? this.shapes : this.defs;
      into.set(n.defines, d);
      into.set(n.defines.split('@')[0], d);
      if (d.model && d.def.make.kind === 'mesh') this.onModel(d.def.make.asset, this.uploadUrl(d.model));
    }
    if (sourcesChanged) {
      this.sourceHashes.clear();
      for (const n of this.nodes.values()) for (const [ref, body] of n.defBodies ?? []) {
        let hash: string | null = null;
        try { const d = JSON.parse(body); if (d?.ref === ref && /^[a-f0-9]{64}$/.test(d?.hash)) hash = d.hash; } catch { /* Malformed declarations remain unknown. */ }
        if (this.sourceHashes.has(ref) && this.sourceHashes.get(ref) !== hash) hash = null;
        this.sourceHashes.set(ref, hash);
      }
    }
  }

  /** Definition-only registration from the verified active world's appearance asset; scenery ownership is unchanged. */
  appearances(rows: import('./canonical-appearance.ts').AppearanceRow[]): void {
    for (const row of rows) {
      const id = APPEARANCE + row.kind, bytes = new TextEncoder().encode(JSON.stringify(row.entry));
      this.apply([{id,kind:'souls:kind',parent:null,defines:row.kind,entry:bytes}], []);
      const drawn = this.shapes.get(row.kind);
      // a row without a def is a kind the world pins for its entry alone (#7092): a held thing of it needs only its revision
      if (drawn && row.sourceDef && row.origins) drawn.appearance = {ref:row.sourceDef.ref,hash:row.sourceDef.sha256,origins:row.origins};
    }
  }

  /** An exact recorded revision, using the same loaded definition and state conversion as scenery. */
  held(entry: HeldEntry): HeldKind | null {
    if (!entry.kind.includes('@') || ![...this.definers.values()].includes(entry.kind)) return null;
    const d = this.defs.get(entry.kind) ?? this.shapes.get(entry.kind);
    if (!d || isBox(d.def)) return null;
    // A thing the world's template placed says its definition and origin: only those the appearance lists are bound to it
    // (#5236). #10416: one made or placed since (a book off a shelf) says neither: it is of this very revision, so it is
    // drawn from that revision's own entry, as a kind no template uses is (#7092).
    if (d.appearance && (entry.def !== undefined || entry.origin !== undefined)) {
      if (entry.def !== d.appearance.ref || !entry.origin || !d.appearance.origins.includes(entry.origin)) return null;
      const hash = this.sourceHashes.has(d.appearance.ref) ? this.sourceHashes.get(d.appearance.ref) : coreLibrary().get(d.appearance.ref)?.hash;
      if (hash !== d.appearance.hash) return null;
    }
    return { def: d.def, points: d.points ?? {}, state: heldState(entry, d) };
  }

  /** What a thing in a hand is drawn as: always itself, never another thing. As its own revision's entry has it (`held`), or
   *  else as the page draws it where it stands (`next`, stream-scene.ts): one of the world's first scene by its def, any other
   *  by the def of the scene's things of its kind, or the library's, or its kind's own shape, or at last the box it takes up.
   *  Null only for a thing the page would not draw on the ground either. `resolvedDef`: a def the layer has, by its ref. */
  inHand(entry: HeldEntry, resolvedDef: (ref: string) => StoredDef | undefined = (ref) => coreLibrary().get(ref)): HeldKind | null {
    const own = this.held(entry);
    if (own || !entry.kind.includes('@')) return own;
    const node = this.nodes.get(entry.id), self = this.defs.get(entry.kind) ?? this.selfDrawn(entry.kind);
    const ref = self ? undefined : layerDraws(entry) ? entry.def : this.oldDefs.get(plain(entry.kind));
    const def = self ? undefined : (ref !== undefined ? resolvedDef(ref) : undefined) ?? placedDef(entry.kind);
    const d = self ?? (def ? null : this.shapes.get(entry.kind) ?? (node ? this.solidsBox(node) : null));
    if (d) return { def: d.def, points: d.points ?? {}, state: heldState(entry, d) };
    if (!def) return null;
    return { def, points: this.pointsOf(entry.kind, entry.fields?.[27] ?? node?.fields?.[27]), state: { ...(node ? this.signed(node, def, undefined) : null), ...drawnState(entry.state ?? {}, def), ...heldPaint(entry) } };
  }
  /** The points a kind's entry names, for one drawn by a def that has none of its own: where hands hold it (its grips). A kind
   *  with no entry has those of the one it borrows (field 27, world-state.ts `F_ENTRY`: a Mars cup's `eden:cup`). */
  private pointsOf(kind: string, borrows?: unknown): NonNullable<Drawn['points']> {
    const from = kindEntry(plain(kind)) || typeof borrows !== 'string' ? plain(kind) : plain(borrows), bytes = kindEntry(from);
    if (!bytes) return {}; // the build's looks file is not here yet
    let known = this.entryPoints.get(bytes);
    if (!known) {
      const own = kindDef(from + kind.slice(plain(kind).length), bytes), points = own?.points ?? {}, [w, h, d] = own?.def.size.box ?? [0, 0, 0];
      const grips = Object.values(points).filter((p) => p.role === 'grip').map((p) => p.at), kept = lentGrips(grips, { min: [-w / 2, 0, -d / 2], max: [w / 2, h, d / 2] });
      this.entryPoints.set(bytes, known = { points, lent: kept.length === grips.length ? points : {} });
    }
    return from === plain(kind) ? known.points : known.lent;
  }
  private readonly entryPoints = new WeakMap<Uint8Array, { points: NonNullable<Drawn['points']>; lent: NonNullable<Drawn['points']> }>();

  /** #7242: a thing of a kind the page holds no entry for (a content kind newer than the page's build): the box the world
   *  gives it to walk round (its solids, from its entry's `bounds_mm`), as its bounds box, so it is never invisible. Its
   *  own shape replaces it once the page has that entry (`shapes`, a new def). Null with no solids (a flat thing). */
  private solidsBox(n: NodeLike): Drawn | null {
    if (n.kind.startsWith('souls:') || isFrame(n.kind) || !n.solids?.length) return null;
    let d = this.boxes.get(n.kind);
    if (d === undefined) {
      const size = (n.scale || 1_000_000) / 1_000_000; // #11544: its solids are as large as it is, the kind's picture is drawn at its size
      const s = n.solids.filter((r) => r.length >= 7 && r.slice(0, 7).every(Number.isFinite)).map((r) => r.map((v, i) => (i < 7 && i !== 4 ? v / size : v)));
      const bounds = [Math.max(0, ...s.map((r) => 2 * (Math.abs(r[0]) + r[2]))), Math.max(0, ...s.map((r) => r[6])), Math.max(0, ...s.map((r) => 2 * (Math.abs(r[1]) + r[3])))];
      d = s.length && bounds.every((x) => x > 0) ? kindDef(n.kind, new TextEncoder().encode(JSON.stringify({ format: 'souls-entry/1', kind: plain(n.kind), geometry: { bounds_mm: bounds } }))) : null;
      this.boxes.set(n.kind, d);
    }
    return d;
  }

  /** Use the same revision for the shape and the public fields it reads. An older revision can
   * lack the list, or keep it private, even if the page build has a public one. */
  private defined(kind: string): Drawn | undefined {
    return this.defs.get(kind) ?? this.shapes.get(kind) ?? this.defs.get(plain(kind)) ?? this.shapes.get(plain(kind));
  }
  /** #11801: the kind a thing is drawn as: the one defined in this world that it is shown as (field 179, by its plain
   *  name: an edit's value has no room for the full one), else its own. So a house whose walls were opened keeps its
   *  node and all that is in it, and shows the walls it has now. What the thing is and does stays its own kind's. */
  private drawnAs(n: Pick<NodeLike, 'kind' | 'fields'>): string {
    const by = n.fields?.[F_SHOWN_AS];
    return typeof by === 'string' && this.defs.has(by) ? by : n.kind;
  }
  /** #9130: what a kind's entry says of faces that follow (its text fields, its following faces), by the kind a node names. */
  /** Who a link's other end is, by the name its body has on the page (null: this stream holds no body of it). */
  private holders(): (end: string) => string | null {
    let names: Map<string, string> | null = null;
    return (end) => { if (!names) { names = new Map(); for (const b of this.nodes.values()) if (b.soul && !b.gone) names.set(b.soul, nameOf(b.id, b)); } return names.get(soulKey(end)) ?? names.get(this.nodes.get(end)?.soul ?? '') ?? null; };
  }
  /** #12209: what the boards showed (and the displays that follow one) and what lay on the things at another moment, by that
   *  moment's nodes. Names are today's page's. The words of a text field are not told: the past has only what names them. */
  saidThen(then: ReadonlyMap<string, NodeLike>): { words: [string, string, string | null][]; laid: Map<string, LaidRow[]> } {
    const words: [string, string, string | null][] = [], laid = new Map<string, LaidRow[]>(), holder = this.holders(), kinds = new Map<string, FollowKind | undefined>();
    const kindOf = (k: string) => { if (!kinds.has(k)) kinds.set(k, this.followOf(k)); return kinds.get(k); };
    for (const n of then.values()) {
      const kind = n.gone ? undefined : kindOf(n.kind);
      if (!kind) continue;
      const eid = layerId(n);
      for (const f of kind.follows ?? []) if (f.field === 'board') {
        const w = followedText(n, f, (o) => then.get(o), kindOf, holder), source = w.source && then.get(w.source);
        if (w.why !== 'shown' && (f.else !== undefined || (source && kindOf(source.kind)?.textFields?.board))) continue; // words of a text field
        words.push([eid, f.key, w.words ?? null]);
      }
      if (kind.board) words.push([eid, 'board', boardWords(n, kind.board, holder) ?? null]);
      if (kind.laid) laid.set(eid, laidRows(n, kind.laid));
    }
    return { words, laid };
  }
  private followOf(kind: string): FollowKind | undefined {
    const d = this.defined(kind);
    return d ? d.follow : this.looked.get(plain(kind));
  }
  /** A kind's entry as a definition of the world's gave it (its bytes), by its full name; null: the world defines no such
   *  kind. A visitor's card reads its line there (thing-facts.ts). */
  entryOf(kind: string): Uint8Array | null {
    for (const [node, full] of this.definers) if (full === kind) { const bytes = this.read.get(node); if (bytes) return bytes; }
    return null;
  }
  /** #9330: what a library sign says of a thing's words, as its def reads them; null when `lib` is no sign. A thing whose
   *  own entry has no words has those of the entry it borrows (field 27, world-state.ts `F_ENTRY`). */
  private signed(n: NodeLike, lib: unknown, was: Json | undefined): Json | null {
    if (!(lib as SignDef | undefined)?.tags?.includes('sign-text')) return null;
    const own = this.followOf(n.kind), entry = own?.textFields ? undefined : n.fields?.[27];
    return signState(lib as SignDef, typeof entry === 'string' ? borrowedSign(this.followOf(entry)) : own, n.texts, was);
  }
  /** #9130: the same of the content kinds the world's own scene draws (no definition of theirs reaches `apply`), from
   *  the build's looks file: whole entries by kind name. */
  private readonly looked = new Map<string, FollowKind>();
  /** The nodes whose kind has a face that follows, so a pass reads them alone and never walks the world; null: to be
   *  found again (a kind's entry came or went). */
  private followers: Set<string> | null = null;
  addFollows(entries: Record<string, unknown>): void {
    this.followers = this.due = null;
    this.selfs.clear();
    this.showing.clear();
    this.looked.clear();
    for (const [kind, e] of Object.entries(entries)) {
      if (!obj(e)) continue;
      const f = followKind(e as Json);
      this.looked.set(kind, f);
      if (f.laid || textFaces(e as Json).some((x) => x.shows !== 'board') || hangs({ make: { args: obj(obj((e as Json).looks)?.shape) } })) this.showing.set(kind, new TextEncoder().encode(JSON.stringify(e)));
    }
  }
  /** A laid list, or (#9330) a face that shows words, needs the entry's own shape in preference to a matching library
   *  model, which has no such list or face: an act that wrote the words would change nothing a viewer sees.
   *  #11612: and so does a part that hangs, where the older model has none (a town's swing of plain boxes): whoever sits in it
   *  goes to and fro, and its ropes would stand still. */
  private readonly showing = new Map<string, Uint8Array>();
  private readonly selfs = new Map<string, Drawn | null>();
  private readonly replaced = new Map<string, { original: string; state?: Json; shown: string }>();
  private onBoard = new Set<string>();
  // #9660: the page asks for a diff five times a second, and nearly always nothing has changed: a thing is looked at again
  // only when what its last look read has. That is its record, a frame it is in or on, the entity the layer draws it by,
  // and what all share (the kinds, the layer's defs, whether plans are drawn, the layer's model: with those, every one).
  /** The things to look at in the next pass; null: every one. */
  private due: Set<string> | null = null;
  /** The things whose last look had nothing to send: the entity each was compared with. */
  private readonly settled = new Map<string, { eid: string; e: unknown }>();
  /** What was sent and is not to be drawn now, by entity: taken out of the layer until it has dropped it. */
  private readonly loose = new Map<string, string>();
  /** What the last pass over the world read that all things share. */
  private seenAt: { entities?: unknown; defs?: unknown; plans?: boolean; fields?: object } = {};
  /** Each node's children by its id, and each node's place in the order of `nodes`. */
  private readonly children = new Map<string, Set<string>>();
  private readonly order = new Map<string, number>();
  private count = 0;
  /** The world's own things of a kind whose old def is not known yet (`oldDefs`). */
  private readonly unnamed = new Set<string>();

  /** A node and all that is in or on it, at any depth. */
  private *under(id: string, depth = 0): Generator<string> {
    yield id;
    if (depth < 32) for (const c of this.children.get(id) ?? []) yield* this.under(c, depth + 1);
  }
  private leave(parent: string | null | undefined, id: string): void {
    const c = parent == null ? undefined : this.children.get(parent);
    if (c?.delete(id) && !c.size) this.children.delete(parent!);
  }
  /** A node's new record is kept. It is to be looked at unless it says what the last one did, value for value: in most
   *  parts of a busy world the stream names the world's own frame as changed, with nothing in its record other, and in Eden
   *  nearly everything stands in that frame.
   *  What is in or on it is looked at again only for what those looks read of it (`UNDER`). */
  private keep(n: NodeLike): void {
    const was = this.nodes.get(n.id);
    this.nodes.set(n.id, n);
    if (alike(was, n) || sameRecord(was, n)) return;
    this.companion(was, n);
    if (!was) this.order.set(n.id, this.count++);
    if (was?.parent !== n.parent) {
      this.leave(was?.parent, n.id);
      if (n.parent != null) { const c = this.children.get(n.parent); if (c) c.add(n.id); else this.children.set(n.parent, new Set([n.id])); }
    }
    if (n.origin && !n.origin.includes('/') && !this.oldDefs.has(plain(n.kind))) this.unnamed.add(n.id);
    if (this.due) for (const id of !was || UNDER.some((k) => !sameRecord(was[k], n[k])) ? this.under(n.id) : [n.id]) this.due.add(id);
    if (this.due && n.parent != null && (isLaid(n) || isLaid(was))) this.due.add(n.parent); // #11070: drawn as its thing's planks
  }
  private drop(id: string): void {
    const n = this.nodes.get(id);
    if (!n) return;
    if (n.origin && !n.origin.includes('/')) this.due = null; // another node may be the same thing: its words went with this one
    if (this.due) for (const c of this.under(id)) this.due.add(c);
    if (this.due && n.parent != null && isLaid(n)) this.due.add(n.parent);
    const eid = entityId(id);
    if (this.sent.has(eid)) this.loose.set(eid, id);
    this.leave(n.parent, id);
    this.companion(n);
    this.nodes.delete(id); this.order.delete(id); this.settled.delete(id); this.unnamed.delete(id); this.due?.delete(id);
  }
  /** #9330: a thing of the scene in another of its model's looks (a blackboard, not the whiteboard) is drawn by that
   *  model, and while it has words, with them on its panel; a look with no such panel is left as it is. */
  private onPanel(model: StoredDef, params: Json | undefined, self: Drawn, n: NodeLike): Drawn | undefined {
    if (!Object.values(self.texts ?? {}).some((k) => n.texts?.[k]?.trim())) return undefined;
    const key = hashOf([model.ref, params ?? {}, self.def.ref]).slice(0, 32);
    if (!this.selfs.has(key)) {
      const own = obj((self.def.make as Json).args)!, args = obj((model.make as Json).args)!, faces = panelFaces(model as SignDef, params, own.faces as Json[]);
      this.selfs.set(key, faces && { ...self, fields: undefined, def: { ...model, name: `v2-worded-${key}`, ref: `v2-worded-${key}@1`, hash: key, tags: [...(model.tags ?? []), 'sign-text'],
        make: { ...model.make, args: { ...args, faces } } as StoredDef['make'] } });
    }
    return this.selfs.get(key) ?? undefined;
  }
  /** #12009: a scene of before has its own copy of a thing's picture, which knows no change with the thing's state. Where that is the
   *  kind's picture, shape for shape, but for when each is there, the kind's is drawn. */
  private changing(kind: string, ref: string, m: NonNullable<LayerLike['model']>): Drawn | undefined {
    const key = `${kind} as ${ref}`;
    if (!this.selfs.has(key)) {
      const copy = m.resolvedDef?.(ref) as StoredDef | undefined, entry = kindEntry(plain(kind));
      if (!copy || !entry) return undefined; // (not here yet)
      const parts = (d: StoredDef) => (obj((d.make as Json | undefined)?.args)?.shapes ?? []) as Json[], comes = (d: StoredDef) => parts(d).some((x) => x.when);
      const bare = (d: StoredDef) => JSON.stringify(parts(d).map(({ when: _w, role: _r, ...x }) => Object.entries(x).sort(([a], [b]) => (a < b ? -1 : 1))), (_k, v) => (typeof v === 'number' ? +v.toFixed(9) : v));
      const own = !comes(copy) && new TextDecoder().decode(entry).includes('"when"') ? kindDef(kind, entry, true) : null;
      this.selfs.set(key, own && comes(own.def) && bare(own.def) === bare(copy) ? own : null);
    }
    return this.selfs.get(key) ?? undefined;
  }
  /** Whose copy that is: the thing's own, or for one put there since that of the scene's things of its kind. */
  private copyOf(n: NodeLike): string | undefined { return layerDraws(n) ? n.def : this.oldDefs.get(plain(n.kind)); }
  private selfDrawn(kind: string): Drawn | undefined {
    const d = this.defined(kind);
    if (d) return d.follow?.laid || hasTextFaces(d.def as SignDef) || hangs(d.def) ? d : undefined;
    const entry = this.showing.get(plain(kind));
    if (!entry) return undefined;
    if (!this.selfs.has(kind)) this.selfs.set(kind, lit(kindDef(kind, entry), placedDef(kind)?.components));
    return this.selfs.get(kind) ?? undefined;
  }

  /** #10372: the state a thing of this record, today's or another moment's, is drawn by as the layer's `e` (`look` gives a
   *  thing its state so); its words are not in it. */
  stateOf(n: NodeLike, e: { def?: string }, resolvedDef: (ref: string) => unknown): Record<string, Shown> {
    const by = this.drawnAs(n), d = [this.defs.get(by), this.selfDrawn(by), this.selfs.get(`${by} as ${this.copyOf(n)}`), this.shapes.get(by)].find((x) => x?.def.ref === e.def);
    // without its origin: `thingState` hands on the words of a thing that has one
    const state = d ? (d.fields ? Object.fromEntries(Object.entries(shownState(n.fields as Fields | undefined, d)).filter(([k]) => reads(d, k))) : {}) : drawnState(thingState({ ...n, origin: undefined }) ?? {}, (e.def ? resolvedDef(e.def) : null) as Parameters<typeof drawnState>[1]);
    return { ...state, tint: '', ...paintState(n) };
  }

  /** #11070: the planks the world laid along a thing's line, where they lie, if it did. */
  private planksOf(id: string) { for (const c of this.children.get(id) ?? []) { const f = this.nodes.get(c)!; if (isLaid(f)) return planksOf(f, placedOf(this.nodes, c)); } return undefined; }

  /** The layer's id of a node: its own origin when the world's scene draws it, else the one this class gives it. */
  private entityOf(id: string): string { const n = this.nodes.get(id); return n?.origin && layerDraws(n) ? n.origin : entityId(id); }

  /** Whether a node the stream still holds has this origin (a thing removed and placed again under it: the layer's still). */
  private holds(o: string): boolean { for (const n of this.nodes.values()) if (n.origin === o) return true; return false; }

  /** Listens to the reader's worker, as WorldState.watch does; returns it. */
  watch<W extends { addEventListener(type: 'message', fn: (e: MessageEvent) => void): void }>(w: W): W {
    w.addEventListener('message', (e: MessageEvent) => {
      const m = e.data as Msg;
      if (m.t === 'part' && 'p' in m) this.apply(m.p.nodes, m.p.removed.filter((id) => !this.keeps(id)));
      else if (m.t === 'snapshot' && 's' in m) this.apply(m.s.nodes, m.s.removed);
      const early = earlyIn(m); // drawn over what the part says, which is from before that edit (source/early-rows.ts)
      if (early) { this.apply(early.nodes, early.removed.filter((id) => !this.keeps(id))); for (const id of early.settled ?? []) this.confirmed.add(id); }
    });
    return w;
  }

  /** #8850: whether a thing that leaves the world still has changes the picture has not reached (take-parts.ts): it stays
   *  until they and its leaving are drawn (`hand`). */
  keeps: (id: string) => boolean = () => false;

  /** #8850: these things as the picture has them now, and those gone from the world by now: the diff that puts them, and what
   *  is in or on them, right in the layer; null when they are. Nothing else is in it. */
  hand(layer: LayerLike | null | undefined, nodes: NodeLike[], removed: string[]): WorldDiff | null {
    const ids = new Set([...nodes.map((n) => n.id), ...removed]), only = new Set<string>();
    for (const id of ids) for (const c of this.under(id)) if (this.nodes.has(c)) only.add(c);
    for (const n of [...nodes, ...removed.map((id) => this.nodes.get(id))]) if (n?.parent != null && isLaid(n)) only.add(n.parent);
    this.apply(nodes, removed);
    return this.next(layer, 0, undefined, only);
  }

  /** The nodes this pass looks at, in the order the stream gave them: `only` those, else what is due (see `due`). */
  private toLook(m: NonNullable<LayerLike['model']>, only?: ReadonlySet<string>): Iterable<string> {
    const inOrder = (ids: Iterable<string>) => [...ids].filter((id) => this.nodes.has(id)).sort((a, b) => this.order.get(a)! - this.order.get(b)!);
    if (only) return inOrder(only);
    // the model's maps have a new `revision` with each edit (world-compiler ModelMap); records are never changed in place
    const entities = (m.entities as { revision?: object }).revision, defs = (m as { defs?: { revision?: object } }).defs?.revision, fields = kindFieldsNow(), was = this.seenAt;
    this.seenAt = { entities, defs, plans: this.showPlans, fields };
    if (!entities || !defs || was.defs !== defs || was.plans !== this.showPlans || was.fields !== fields) this.due = null;
    if (!this.due) { this.due = new Set(); this.settled.clear(); return [...this.nodes.keys()]; }
    if (was.entities !== entities) for (const [id, s] of this.settled) if (m.entities.get(s.eid) !== s.e) this.due.add(id);
    return this.due.size || this.loose.size ? inOrder(new Set([...this.due, ...this.loose.values()])) : [];
  }

  /** The things of a creator's kind the layer does not draw as v2 has them yet, as one diff after sequence `after` (the
   *  layer's, or a diff already made this turn); null when there is nothing to send or no layer yet. `only`: of these nodes. */
  next(layer: LayerLike | null | undefined, at: number, after?: number, only?: ReadonlySet<string>): WorldDiff | null {
    const m = layer?.model, seq = layer?.seq;
    if (!m || typeof seq !== 'number') return null;
    const defs: StoredDef[] = [], upserts: unknown[] = [], removes: string[] = [], handed: string[] = [], inPlace: string[] = [], glides: string[] = [], inHandNow = new Set<string>();
    const hand = (eid: string) => { handed.push(eid); };
    // a def goes with each diff while the layer does not hold it (a resync takes the world's own defs again)
    const held = (m as { defs?: { has(k: string): boolean } }).defs, need = (d: StoredDef) => !held?.has(d.ref) && !defs.includes(d);
    // #11029: a library def with no picture of its own takes that of the def it extends (a flower garden: a garden's
    // beds): those go with it, as the first scene sends them (source/stream-scene.ts), or the layer draws nothing
    const give = (d: StoredDef) => { for (let of: StoredDef | undefined = d, i = 0; of && i < 9; of = of.extends ? coreLibrary().get(of.extends) : undefined, i++) if (need(of)) defs.push(of); };
    // V2: the old def of each kind the world's own things show (a node's origin is its entity in the layer)
    for (const id of this.unnamed) {
      const n = this.nodes.get(id)!, kind = plain(n.kind), e = n.origin && !n.origin.includes('/') ? (m.entities.get(n.origin) as { def?: string } | undefined) : undefined;
      if (e?.def && !this.oldDefs.has(kind)) { this.oldDefs.set(kind, e.def); this.due = null; }
      if (this.oldDefs.has(kind)) this.unnamed.delete(id);
    }
    // #9130: a face that follows another thing (a foyer screen, a talk) draws that thing's words as this stream holds
    // them, whichever of the two the layer draws; one lookup a thing a pass, one redraw a face whose words changed
    // #8654: and a board draws what the stream holds of its own thing: its links' holders by their bodies' names
    const holder = this.holders();
    const boards = new Set<string>();
    for (const id of this.followers ??= new Set([...this.nodes].flatMap(([i, n]) => { const k = this.followOf(n.kind); return k?.follows || k?.board || k?.laid ? [i] : []; }))) {
      const n = this.nodes.get(id), kind = !n || n.gone ? undefined : this.followOf(n.kind);
      if (!n || !kind) continue;
      const eid = this.entityOf(id);
      for (const f of kind.follows ?? []) this.onWords(eid, f.key, followedText(n, f, (o) => this.nodes.get(o), (k) => this.followOf(k), holder).words);
      if (kind.board) this.onWords(eid, 'board', boardWords(n, kind.board, holder));
      if (kind.laid) { boards.add(eid); this.onLaid(eid, laidRows(n, kind.laid)); }
    }
    // A hidden or superseded board can leave the follower set without a removal.
    for (const eid of this.onBoard) if (!boards.has(eid)) this.onLaid(eid, []);
    this.onBoard = boards;
    const faces = (eid: string, n: NodeLike, d: Drawn) => {
      for (const [name, k] of Object.entries(d.texts ?? {})) {
        const slide = d.follow?.decks?.[k];
        this.onWords(eid, name, slide === undefined ? n.texts?.[k] : deckSlide(n.texts?.[k], n.fields?.[slide]));
      }
    };
    const live = new Set<string>();
    const look = (id: string, n: NodeLike): void => {
      if (n.gone) return; // #8850: out of the world for now (take-parts.ts)
      if (n.roam) return; // #10179: the world itself moves it, and the page draws it where it goes (WorldMovedBodies.ts)
      if (n.fields?.[F_SILL] !== undefined && !layerDraws(n)) return; // #11801: a window a creator put in
      const by = this.drawnAs(n);
      const copy = this.copyOf(n);
      let self = this.selfDrawn(by) ?? (copy && !this.defs.has(by) ? this.changing(by, copy, m) : undefined);
      // #11612: a model that has a part that hangs itself is kept, unless the thing is shown as another kind
      if (self && by === n.kind && !self.follow?.laid && !hasTextFaces(self.def as SignDef)) {
        const eid = layerDraws(n) ? n.origin : undefined, ref = eid ? this.replaced.get(eid)?.original ?? m.entities.get(eid)?.def : this.oldDefs.get(plain(n.kind));
        if (hangs((ref ? m.resolvedDef?.(ref) : undefined) ?? placedDef(n.kind))) self = undefined;
      }
      if (layerDraws(n)) { // the world's own scene: the layer has it, and world-state.ts moves it
        const eid = n.origin, e = eid ? m.entities.get(eid) : undefined;
        if (!eid || !e?.def) return;
        const prior = this.replaced.get(eid);
        self ??= this.frameOnly(n, prior?.original ?? e.def, m);
        // one of the creator's own kind (it says where it came from once it has a size of its own): by its definition, in its state
        const mine = this.defs.get(by);
        if (!self && mine && !('plan' in mine) && !n.def && e.def.startsWith('v2-')) self = mine;
        // #9330: a def of the world's own that has the faces already is kept
        if (self && e.def !== self.def.ref && !self.follow?.laid && !prior && hasTextFaces(m.resolvedDef?.(e.def) as SignDef | undefined)) self = undefined;
        // #11624: and one with words printed on it, until somebody writes others on the thing
        if (self && !self.follow?.laid && hasPrintedWords(m.resolvedDef?.(prior?.original ?? e.def) as SignDef | undefined) && !Object.values(self.texts ?? {}).some((k) => n.texts?.[k]?.trim())) self = undefined;
        const model = self && !self.follow?.laid ? m.resolvedDef?.(prior?.original ?? e.def) as StoredDef | undefined : undefined;
        const params = obj((e as Json).params) ?? undefined;
        if (self && otherLook(model as SignDef, params)) self = this.onPanel(model!, params, self, n);
        if (!self) {
          if (prior && prior.shown === e.def) { upserts.push({ ...e, id: eid, def: prior.original, state: prior.state }); return; }
          this.replaced.delete(eid);
          // #9330: a library sign says what the world's copy of the thing says, as its def reads it
          const says = this.signed(n, m.resolvedDef?.(e.def), e.state);
          if (says && !saysAlready(e.state, says)) upserts.push({ ...e, id: eid, state: { ...e.state, ...says } });
          return;
        }
        if (!prior || prior.shown !== e.def) this.replaced.set(eid, { original: e.def, state: e.state, shown: self.def.ref });
        else prior.shown = self.def.ref;
        faces(eid, n, self);
        const state = self.fields ? shownState(n.fields as Fields | undefined, self) : {};
        if (e.def !== self.def.ref || need(self.def) || Object.keys(state).some(k => !holds(e.state?.[k], state[k]))) {
          if (need(self.def)) defs.push(self.def);
          upserts.push({ ...e, id: eid, def: self.def.ref, state: { ...e.state, ...state } });
        }
        return;
      }
      // W2 (0.135): a kind neither defined by a creator nor shown by the world's own things draws by its library def,
      // else by its content entry's own shape
      const own = this.defs.get(by) ?? self, scenes = own ? undefined : this.oldDefs.get(plain(n.kind));
      // #11008: the scene's def of a way or an area draws nothing without its line or outline: a bridge a creator puts at a
      // point in a world that has some is drawn by its entry's shape, as in a world that has none
      const form = scenes && ((m.resolvedDef?.(scenes) as StoredDef | undefined) ?? libraryDef(n.kind))?.form;
      // #12300: a kind with a part that is thrown is drawn by its own shape: the library's older model of it has no such part
      const flies = !own && !!this.shapes.get(n.kind)?.goes;
      const old = flies || (form === 'path' && !((n.line?.length ?? 0) >= 2)) || (form === 'area' && !((n.outline?.length ?? 0) >= 3)) ? undefined : scenes;
      const paint = paintState(n); // R4: a creator's tint, as world-state.ts gives the world's own things theirs
      const eid = entityId(id);
      // a road or an area a creator lays (`place --path | --area`): world-frame geometry along its line or outline, as an
      // imported one is (stream-scene.ts), with no pose of its own; by the world's own roads' def, else the library's
      // #11070: one that is walked along its line is drawn as the planks the world laid; a creator's own kind by the library's bridge
      // #11141: and an own kind that stands in the way along its line by the library's wall; each with its openings
      const planks = isBody(n) ? undefined : this.planksOf(id), bare = isBody(n) || (own && !planks && !own.border), way = own || bare ? n : wayOver(n);
      const shaped = bare ? undefined : placedDef(!own ? n.kind : planks ? 'way:bridge' : 'way:garden_wall', way), shape = shaped ? shapeOf(shaped, way) : null;
      if (shaped && shape) {
        const ref = old ?? shaped.ref, params = planks ? { planks } : way === n ? borderParams(n, own?.border) : wayWidth(shaped, way.lineWidth), key = JSON.stringify([ref, shape, paint, params ?? null]), send = !old && need(shaped);
        live.add(eid);
        const e = m.entities.get(eid);
        if (this.sent.get(eid) === key && e?.def === ref && holds((e as Json).shape, shape) && holds((e as Json).params, params) && holds(e.state?.tint, paint?.tint) && holds(e.state?.weathered, paint?.weathered) && !send) return;
        if (send) give(shaped);
        // #8371: what its kind says it is as ground cover (the content kind's entry), for the page's ground cover
        const fact = KIND_COVER[plain(n.kind)];
        upserts.push({ id: eid, def: ref, in: { parent: 'world' }, by: 'v2', shape, ...(params ? { params } : {}), ...(paint ? { state: { ...paint } } : {}), ...(fact ? { cover: fact } : {}) });
        this.sent.set(eid, key);
        return;
      }
      const lib = own || old || flies || isBody(n) ? undefined : placedDef(n.kind);
      const d = own ?? (lib ? { def: lib, model: null } : old ? undefined : this.shapes.get(n.kind) ?? this.solidsBox(n));
      if (!d && !old) { if (!n.kind.startsWith('souls:') && !kindEntry(plain(n.kind))) tellNothing(n.kind, kindEntriesGeneration() > 0); return; } // a kind the page knows draws nothing on purpose
      if (d && 'plan' in d && !this.showPlans) return; // never sent, or removed below; its parts are placed by its node, not its drawing
      const to = placedOf(this.nodes, id);
      if (!to) { if (inHand(this.nodes, id)) inHandNow.add(eid); return; }
      // a kind drawn from its own shape shows its state: the parts its `when`s and looks table pick; one drawn by a library
      // def or the world's own things' def, by that def's state keys (a campfire's `lit` is its def's `on`), as theirs are
      const libDef = lib ?? (!d && old ? m.resolvedDef?.(old) : undefined), kept = libDef ? thingState(n) : null, drawn = kept ? drawnState(kept, libDef) : null;
      // #5766: a thing's text fields its faces show (a slide is not its state: no def or rebuild follows it)
      if (d?.texts) faces(eid, n, d);
      const state = d?.fields ? { ...shownState(n.fields as Fields | undefined, d as Drawn), ...paint }
        : { ...this.signed(n, libDef, m.entities.get(eid)?.state), ...drawn, ...paint }; // #9330
      const shown = state && Object.keys(state).length ? state : undefined;
      // #6895: a thing placed on an outline (`place --rect`, `--size`) is drawn on it, as the world lays its places
      const outline = outlineParam(n);
      // #11801: a library thing's own numbers, as a cottage's one wider window, are its def's params
      const says = own || (d && !lib) ? null : obj(n.params), params = outline || (says && Object.keys(says).length) ? { ...says, ...(outline ? { outline } : {}) } : undefined;
      const ref = d ? d.def.ref : old!, mm = (p: readonly number[]) => p.map((v) => Math.round(v * 1000)).join();
      // #11544: its own size, of its kind's; one laid on an outline is as large as that
      const size = outline || !n.scale ? 1 : n.scale / 1_000_000;
      const key = JSON.stringify([ref, mm(to.p), [to.yaw, ...(to.tilt ?? [])].map((v) => Math.round(v * 1000)), shown ?? null, params ?? null, ...(size === 1 ? [] : [size])]), e = m.entities.get(eid);
      live.add(eid);
      // #8874: and the layer draws it so: of two diffs with one sequence it applies the first, which may be an older one (a
      // thing painted, turned or switched right after it was placed, with no picture of the page in between)
      const turn = (v?: number | number[]) => { const [y = 0, x = 0, z = 0] = [v ?? 0].flat(); return mm([y, x, z]); };
      if (this.sent.get(eid) === key && e?.def === ref && mm(e.p ?? []) === mm(to.p) && turn(e.r) === turn([to.yaw, ...(to.tilt ?? [])]) && ((e as Json).s ?? 1) === size
        && holds(e.state, shown) && holds((e as Json).params, params) && !(d && need(d.def))) return;
      if (d && need(d.def)) give(d.def);
      if (this.inHands.delete(eid) && !m.entities.has(eid)) hand(eid);
      // #8653: a thing made in a place of a thing already there (a roll laid on a table) appears in that place: the drop
      // from the sky is for what is put down on the ground
      else if (n.slot != null && n.parent && !m.entities.has(eid) && m.entities.has(this.entityOf(n.parent))) inPlace.push(eid);
      else if (!m.entities.has(eid) && previewedAt(to.p)) inPlace.push(eid); // Build showed a box there: it takes the box's place
      // K5: a part carried laid flat is drawn so (the layer's `r: [yaw, x, z]`), and stood up again once set down so
      const r = turnOf(to, this.tilted.has(eid));
      if (to.tilt) this.tilted.add(eid); else this.tilted.delete(eid);
      // #8371: a thing of a kind whose entry says it is ground cover, placed on an outline, covers it (ground-cover-recipe.ts)
      const cover = outline ? (d && 'cover' in d ? d.cover : KIND_COVER[plain(n.kind)]) : undefined;
      // (`by`: from the stream, as the first scene's own (source/stream-scene.ts): a saved scene that lacks it says nothing of it, world-state.ts `gone`)
      upserts.push({ id: eid, def: ref, in: { parent: 'world' }, by: 'v2', p: [...to.p], r, ...(size === 1 ? {} : { s: size }), ...(shown !== undefined ? { state: shown } : {}), ...(params ? { params } : {}), ...(cover ? { cover } : {}) });
      if ((this.borne.size || this.confirmed.size) && m.entities.has(eid) && (within(this.nodes, id, this.borne) || within(this.nodes, id, this.confirmed))) glides.push(eid);
      this.sent.set(eid, key);
    };
    for (const id of this.toLook(m, only)) {
      const n = this.nodes.get(id)!, sends = upserts.length, own = entityId(id);
      look(id, n);
      if (upserts.length === sends) { const eid = this.entityOf(id); this.settled.set(id, { eid, e: m.entities.get(eid) }); this.due?.delete(id); } else { this.settled.delete(id); this.due?.add(id); }
      if (live.has(own)) this.loose.delete(own); else if (this.sent.has(own)) this.loose.set(own, id);
    }
    // sent again with each diff until the layer has dropped it (a diff it did not apply loses nothing)
    if (!only) for (const o of this.gone) { if (m.entities.has(o) && !this.holds(o)) removes.push(o); else this.gone.delete(o); }
    const asked = only && new Set([...only].map(entityId));
    if (this.loose.size) for (const eid of [...this.sent.keys()]) {
      if (!this.loose.has(eid) || (asked && !asked.has(eid))) continue;
      // again with each diff until the layer has dropped it: of two removals with one sequence it applies the first
      if (m.entities.has(eid)) { removes.push(eid); if (inHandNow.has(eid)) { hand(eid); this.inHands.add(eid); } }
      else if (!((this.puts.get(eid) ?? 0) > seq)) { this.sent.delete(eid); this.puts.delete(eid); this.loose.delete(eid); }
    }
    if (!only) this.confirmed.clear();
    if (!upserts.length && !removes.length) return null;
    const next = Math.max(seq, after ?? seq) + 1;
    if (!only) for (const u of upserts) this.puts.set((u as { id: string }).id, next);
    return { type: 'edge', kind: 'world-diff', seq: next, at, by: 'engine', ...(handed.length ? { handed } : {}), ...(inPlace.length ? { inPlace } : {}), ...(glides.length ? { glides } : {}), diff: { upserts, removes, defs, tiles: [] } };
  }
}

// A callback into the live hook's existing catalogue; no duplicate registry or definition ownership.
let live: CreatorKinds | null = null;
/** The kinds the page's world draws by (for things-then.ts); null before there is one. */
export const liveKinds = () => live;
export const setHeldKinds = (kinds: CreatorKinds | null) => (live = kinds, setHeldKindResolver(kinds ? (entry, resolvedDef) => kinds.inHand(entry, resolvedDef) : null, kinds && (() => kinds.seen)));
