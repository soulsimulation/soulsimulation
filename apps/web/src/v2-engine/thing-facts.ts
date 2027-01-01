// What a visitor's card says of a thing they clicked (ThingCard.tsx): its name, the one line its kind has of what it is and
// what one can do with it, what its creator wrote about it, and the words on it. Read from what the page already holds: the
// stream's nodes (creator-build.ts `buildNodes`), the world's drawn copy of the thing, and the build's one line for each
// content kind. Nothing is asked of the world. Who placed a thing is not said: the stream does not say it. A name, a
// description and words are people's own: plain text, never markup, a link or an address to load.
import { buildNodes, isThing, shortKind, type BuildNode } from './creator-build.ts';
import { liveKinds } from './creator-kinds.ts';
import { isSign, kindCard, type KindCard } from './kind-card.ts';
import { entityId } from './entity-id.ts';
import { KIND_CARDS_URL, KIND_SLOTS } from './source/kind-bounds.ts';
import { placedOf } from './world-state.ts';
import { internalWhat } from '../places/named-locations.ts';
import { hasTextFaces, type SignDef } from './sign-words.ts';
import { DECK, wordsHanded } from '../gen-mesh/kits/slide.ts';
import { marksOf, workRows } from '../gen-mesh/kits/work.ts';

type Json = Record<string, unknown>;
/** A node as the reader keeps it (source/source.ts NodeRec), the fields read here. */
export type ThingNode = BuildNode & { creatorNamed?: true; what?: string | null; aliases?: string | null; gone?: true };
type Nodes = ReadonlyMap<string, ThingNode>;
/** The thing as the entity layer draws it: its state and its def. */
export type DrawnThing = { state?: Json; def?: { form?: string; make?: unknown; components?: Json; tags?: readonly string[] } };
export type ThingFacts = { id: string; name: string; card?: string; what?: string; words?: string };

const obj = (v: unknown): Json | null => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Json) : null);
const plain = (k: string) => k.split('@')[0]!;
const F_ENTRY = 27; // import-eden's field: the entry an imported thing borrows (a Mars chair is an `eden:chair`)
/** An address, not words: a picture frame's `picture`. */
const ADDRESS = /^(?:[a-z][a-z0-9+.-]*:)?\/\S*$|^data:\S*$/i;
/** Models that are the land itself or the view beyond it. */
const LAND = /^(landform|far-land|panorama)\//;

/** The same of a kind the world itself defines (a creator's), from its definition in the stream; null when it has none. */
const defined = (kind: string): KindCard | null => {
  const bytes = liveKinds()?.entryOf(kind);
  try { return bytes ? kindCard(JSON.parse(new TextDecoder().decode(bytes))) : null; } catch { return null; }
};

let cards: Promise<Record<string, KindCard>> | null = null;
/** The build's cards, fetched the first time a card opens; empty outside the build, and asked for again after a failure. */
export const kindCards = (): Promise<Record<string, KindCard>> => (cards ??= !KIND_CARDS_URL ? Promise.resolve({})
  : fetch(KIND_CARDS_URL).then((r) => (r.ok ? r.json() : Promise.reject(new Error(`kind cards ${r.status}`)))).catch(() => { cards = null; return {}; }));

/** Which node each entity id of the page's layer is, made again at most once a second when an id is not found (the mouse asks
 *  at every place it rests). `made`: the id made from each node's, kept from one to the next. */
type Index = { at: number; size: number; ids: Map<string, string>; made: Map<string, string> };
const indexes = new WeakMap<Nodes, Index>();
const ENTITY = /^[eh]_[a-z0-9]{4,12}$/;
/** The thing an entity of the layer draws, or null: a body, a frame, an area, or nothing the stream holds. */
export function thingNode(entity: string, nodes: Nodes | null = buildNodes() as Nodes | null, now = performance.now()): ThingNode | null {
  if (!nodes || !ENTITY.test(entity)) return null;
  const is = (n: ThingNode | undefined) => (n && !n.gone && (n.origin === entity || entityId(n.id) === entity) ? n : null);
  const index = indexes.get(nodes);
  let n = is(nodes.get(index?.ids.get(entity) ?? ''));
  if (!n && (!index || index.size !== nodes.size || now - index.at > 1000)) {
    const ids = new Map<string, string>(), made = new Map<string, string>();
    for (const x of nodes.values()) { const e = index?.made.get(x.id) ?? entityId(x.id); made.set(x.id, e); ids.set(e, x.id); if (x.origin) ids.set(x.origin, x.id); }
    indexes.set(nodes, { at: now, size: nodes.size, ids, made });
    n = is(nodes.get(ids.get(entity) ?? ''));
  }
  return n && isThing(n) ? n : null;
}

/** The thing as the page draws it now, or null. */
export function drawnThing(entity: string): DrawnThing | null {
  const m = typeof window === 'undefined' ? undefined
    : (window as unknown as { __soulsEntity?: { layer?: { model?: { entities: Map<string, { def: string; state?: Json }>; resolvedDef?(ref: string): unknown } } } }).__soulsEntity?.layer?.model;
  const e = m?.entities.get(entity);
  return e ? { state: e.state, def: (m!.resolvedDef?.(e.def) ?? undefined) as DrawnThing['def'] } : null;
}
/** Land, water, a road, a lawn: ground a visitor clicks to look from, never a thing to ask about. */
const isGround = (d: DrawnThing | null) => !!d?.def && ((d.def.form !== undefined && d.def.form !== 'point') || LAND.test(String(obj(d.def.make)?.gen ?? '')));

/** What is in a text and not seen: control and format characters (bidi marks, zero-width, tag characters) and the rest that
 *  draw nothing; but the two that say whether a sign is a picture or a letter stay. */
const UNSEEN = /(?![\ufe0e\ufe0f])[\p{Cc}\p{Cf}\p{Default_Ignorable_Code_Point}]/gu;
/** People's words as plain lines: what is not seen (`UNSEEN`) dropped, spaces run together,
 *  the empty lines at either end and all but one between two others left out. */
export function plainLines(text: string): string {
  const lines = text.split(/\r\n?|\n/).map((l) => l.replace(/\t/g, ' ').replace(UNSEEN, '').replace(/\s+/g, ' ').trim());
  return lines.join('\n').replace(/\n{3,}/g, '\n\n').trim();
}
/** `text` cut at a word to at most `chars` characters and `rows` lines, or null when it is no longer than that. */
export function cutWords(text: string, chars = 280, rows = 7): string | null {
  const lines = text.split('\n'), few = lines.slice(0, rows).join('\n'), all = [...few];
  if (lines.length <= rows && all.length <= chars) return null;
  const head = all.length > chars ? all.slice(0, chars).join('').replace(/\s+\S*$/, '') : few;
  return `${head.trimEnd()}…`;
}

const inName = (s: string) => { const w = s.replace(/^(core|lm|mars|eden) /, '').replace(/( \d+)+$/, '').trim() || s; return w.charAt(0).toUpperCase() + w.slice(1); };
/** What a thing is called: the name its creator gave it, else its kind in plain words. An import's own name for it is not
 *  a name anyone gave ("noticeboard-1"), so it is never shown. */
export function thingName(n: ThingNode): string {
  const given = n.creatorNamed ? plainLines(n.placeName ?? '').replace(/\n+/g, ' ') : '';
  return (cutWords(given, 120, 1) ?? given) || inName(shortKind(typeof n.fields?.[F_ENTRY] === 'string' ? (n.fields[F_ENTRY] as string) : n.kind));
}

/** A deck's rule between two slides is an empty line on a card, `|` ends a line as it does on a face, and a line that names a
 *  library picture is no words. A drawing set in rows keeps the spaces that make it one (work.ts). */
const written = (w: string) => marksOf(w) ? workRows(w).join('\n') : plainLines(w.split(/\r\n?|\n|\|/).map((l) => (l.trim() === DECK.rule || /^\s*picture:/i.test(l) ? '' : l)).join('\n'));

/** The words on a thing, in full: what its face shows now (nothing, while it is dark), else its open words fields as the
 *  stream has them, else those its sign is drawn with (words that came with the world; none once it is wiped). */
function wordsOn(entity: string, n: ThingNode, fields: readonly (readonly [string, number])[], drawn: DrawnThing | null): string {
  let dark = false;
  const said = fields.map(([name, k]) => {
    const face = wordsHanded(entity, name), w = face === undefined && k ? n.texts?.[k] : face;
    if (face === null) dark = true;
    return typeof w === 'string' && !(name === 'picture' && ADDRESS.test(w.trim())) ? written(w) : '';
  }).filter(Boolean);
  if (said.length || (dark && hasTextFaces(drawn?.def as SignDef | undefined))) return said.join('\n');
  const text = drawn?.state?.text, lines = obj(drawn?.def?.components?.sign)?.lines;
  if (typeof text === 'string' && text.trim()) return written(text);
  return drawn?.state?.blank !== true && Array.isArray(lines) ? written(lines.filter((l) => typeof l === 'string').join('\n')) : '';
}

/** What the card says of an entity of the page's layer; null when it is no thing the stream holds. `cards`: the build's. */
export function thingFacts(entity: string, cards: Readonly<Record<string, KindCard>> = {}, nodes: Nodes | null = buildNodes() as Nodes | null, drawn: DrawnThing | null = drawnThing(entity),
  own: (kind: string) => KindCard | null = defined): ThingFacts | null {
  const n = thingNode(entity, nodes); if (!n) return null;
  const borrowed = typeof n.fields?.[F_ENTRY] === 'string' ? (n.fields[F_ENTRY] as string) : null;
  // the world's own definition of the kind first (a creator's kind has no other), then the build's
  const kind = own(n.kind) ?? (borrowed ? own(borrowed) : null) ?? cards[plain(n.kind)] ?? (borrowed ? cards[plain(borrowed)] : undefined);
  const what = plainLines(n.what ?? ''), names = [...(n.aliases ?? '').split('\n').filter((a) => /[-_]/.test(a)), ...(n.origin ? [n.origin] : [])];
  const card = kind ? plainLines(kind[0]) : '', words = wordsOn(entity, n, kind ? (kind.slice(1) as [string, number][]) : [], drawn);
  return { id: entity, name: thingName(n), ...(card ? { card } : {}), ...(what && what !== card && !internalWhat(what, names) ? { what } : {}), ...(words ? { words } : {}) };
}

/** The thing under the mouse for WorldHover (its name and where it stands), or null. `marked`: a sign as it is drawn, or a
 *  thing whose kind has places for a body to use. */
export function thingTarget(entity: string, nodes: Nodes | null = buildNodes() as Nodes | null, drawn: DrawnThing | null = drawnThing(entity),
  places: Readonly<Record<string, readonly unknown[]>> = KIND_SLOTS): { id: string; name: string; at: [number, number, number]; marked: boolean } | null {
  const n = thingNode(entity, nodes);
  if (!n || isGround(drawn)) return null;
  const kinds = [n.kind, n.fields?.[F_ENTRY]].filter((k) => typeof k === 'string'), marked = isSign(drawn?.def?.tags) || kinds.some((k) => !!places[plain(k)]?.length);
  return { id: entity, name: thingName(n), marked, at: (placedOf(nodes!, n.id)?.p as [number, number, number] | undefined) ?? [0, 0, 0] };
}
