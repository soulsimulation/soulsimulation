// W2 (0.135): the old page's first picture of a world from the new engine's stream alone, for a world with no old twin
// (one made on the new engine, W1), or any v2 world opened with `?scene=stream`. The entity layer (WorldEntityLayer)
// draws a world from a snapshot: its ground recipe, its defs and its entities. This builds that snapshot from the
// stream's nodes, as import-eden wrote them:
//
// - the ground: the open ground's terrain tiles (fields 24, 25: heights in mm), drawn as the stream has them; the
//   terrain keeps them instead of baking its recipe (`fixTerrain`); a large world's from its sheets and the squares near
//   the camera (sheet-ground.ts); and its palette (field 103: a Mars camp's desert);
// - water: each thing with a water level (field 18) and an outline (11) or a line (16, 17) is one of the recipe's waters;
// - things, buildings, paths and areas: every node that is an imported thing (its `origin`, today's id, with no `/` or
//   `.`: a building's floors, rooms and windows and a place derived from a thing are drawn by the thing), at its world
//   pose, with its shape (an area's outline, a path's line and width) and the def it was imported from (field 2) out of
//   the core library the page already carries (`coreLibrary`), or, for a def the world defines itself, the def the open
//   ground keeps (field 102), with its def's params (field 19, W3); from a world imported before W3, a building's size
//   and storeys from its floors' surfaces. A thing on a course no def draws (a punt) is the takes' (takes.ts).
//
// What the stream does not carry is drawn plain and named in `plain` (the hatch): a def the library does not have is
// drawn from the thing's own solids (field 12) as boxes; from a world imported before W3, a def's other params (colours,
// roof, a door's size) are the def's defaults. Things a creator places later are not here: creator-kinds.ts sends them as the stream shows them.
// The snapshot reaches the layer through scene-offer.ts.
import { coreLibrary, defSchema, hashOf, type Entity, type StoredDef } from '@souls/world-compiler';
import { GROUND_PALETTES as PALETTES, type Ground } from '@souls/ground';
import { landIn, landOfTiles } from '../../ground-size.ts';
import { inHand, placedOf, type WorldState } from '../world-state.ts';
import { kindDef } from '../creator-kinds.ts';
import type { PlanPlaces } from '../plan-entry.ts';
import type { NodeRec } from './source.ts';
import { offerScene } from './scene-offer.ts';
import { groundTime, tileHeights } from '../ground-time.ts';
import { KIND_COVER, KIND_PARTS } from './kind-bounds.ts';
import { shownBy, type ShownParts } from './shown-parts.ts';
import type { GroundMsg } from './far-ground.ts';
import { SheetGround } from './sheet-ground.ts';
import { Waters } from '../waters.ts';
import type { CoverFact, CoverThing } from '../../gen-mesh/ground-cover-recipe.ts';

type Lib = { get(key: string): StoredDef | undefined; all(): readonly StoredDef[] };
/** The snapshot the entity layer draws (WorldEntityLayer's EntitySnapshot), and the terrain's heights by tile. */
export type StreamSnapshot = { contract: 'world/1'; worldId: string; seq: number; counter: number; seed: string; constants: { extent: number; ground: 'land'; base: number };
  state: Record<string, unknown>; ground: Ground; defs: StoredDef[]; entities: Entity[]; tiles: Record<string, string>; heights: Map<string, Float32Array> | SheetGround; plain: string[];
  /** #10185: the things in a hand, with no place of their own: the page knows them (world-state.ts), and draws none here. */ held: Entity[] };

const plainKind = (k: string) => k.split('@')[0];
/** Nodes the page draws as part of a thing, or as no thing at all: the world, the ground, a building's parts, places. */
const NOT_THINGS = new Set(['world', 'ground', 'floor', 'room', 'window', 'place']);
const isBody = (n: NodeRec) => !!n.soul || /:(humanoid|body)$/.test(plainKind(n.kind));
const m = (v: number) => Math.round(v) / 1000;

/** #11679: the page's library: the core one, each definition of a thing whose state shows with its kind's parts laid on it
 *  (shown-parts.ts). The same refs and names; what a world stores itself is not touched. */
export function shownLibrary(core: Lib, parts: Record<string, ShownParts>): Lib {
  const made = new Map<StoredDef, StoredDef>();
  const shown = (d: StoredDef | undefined): StoredDef | undefined => {
    const p = d && Object.hasOwn(parts, d.ref) ? parts[d.ref] : undefined; if (!d || !p) return d;
    let its = made.get(d);
    if (!its) { its = shownBy(d, p); its.hash = hashOf([d.hash, p]); made.set(d, its); }
    return its;
  };
  let all: readonly StoredDef[] | null = null;
  return { get: (key) => shown(core.get(key)), all: () => (all ??= core.all().map((d) => shown(d)!)) };
}
/** The library's own definitions of a kind, each version it has: a thing imported long ago is drawn by the one it came with. */
export function libraryDefs(kind: string, lib: Lib = coreLibrary()): StoredDef[] {
  const name = libraryDef(kind, undefined, lib)?.name;
  return name ? lib.all().filter((d) => d.name === name) : [];
}
let ours: Lib | null = null;
export const pageLibrary = (): Lib => (ours ??= shownLibrary(coreLibrary(), KIND_PARTS));

/** Each library's newest def by name. */
const newest = new WeakMap<Lib, Map<string, StoredDef>>();
/** The library def a kind draws by: its imported def ref when the library has it, else the newest def named like the
 *  kind (import-eden's `core-x` is `eden:x`: `eden:rowing_punt` -> `core-rowing-punt`), else undefined. */
export function libraryDef(kind: string, ref?: string, lib: Lib = pageLibrary()): StoredDef | undefined {
  const byRef = ref ? lib.get(ref) : undefined;
  if (byRef) return byRef;
  let ix = newest.get(lib);
  if (!ix) {
    ix = new Map();
    for (const d of lib.all()) { const was = ix.get(d.name); if (!was || d.version > was.version) ix.set(d.name, d); }
    newest.set(lib, ix);
  }
  const name = (plainKind(kind).split(':').pop() ?? '').replace(/_/g, '-');
  return ix.get(`core-${name}`) ?? ix.get(name);
}

/** The defs the world defines itself (a template's `define`, which no page's library has), as the stream carries them:
 *  once each, on the open ground (import-eden's field 102, `NodeRec.defBodies`), so removing a thing of one never loses
 *  it; by the ref it is kept under and by its own `name@version` (a thing may name it either way). A body that is not a
 *  def is left out. */
export function worldDefs(nodes: readonly NodeRec[]): Map<string, StoredDef> {
  const out = new Map<string, StoredDef>();
  for (const n of nodes) {
    for (const [ref, body] of n.defBodies ?? []) {
      try {
        const d = JSON.parse(body) as Partial<StoredDef>, def = defSchema.parse(d);
        if (typeof d.hash !== 'string') continue;
        const stored: StoredDef = { ...def, ref: typeof d.ref === 'string' ? d.ref : ref, hash: d.hash, by: typeof d.by === 'string' ? d.by : 'v2', born: 0 };
        out.set(ref, stored);
        out.set(`${def.name}@${def.version}`, stored);
      } catch { /* drawn from its solids */ }
    }
  }
  return out;
}

/** The kinds this world's own creator defined, by their full names, as the stream carries them (`souls:kind`): what a thing
 *  of one looks like is in its definition alone, whatever thing of the library has the same short name. */
export function ownKinds(nodes: Iterable<NodeRec>): Map<string, Uint8Array> {
  const out = new Map<string, Uint8Array>();
  for (const n of nodes) if (n.defines && n.entry && plainKind(n.kind) === 'souls:kind') out.set(n.defines, n.entry);
  return out;
}

/** #11612: a def by which the layer draws nothing: one made of other things (`parts`: a set of tables and chairs) or of none.
 *  A thing of such a kind that a creator puts at a point is drawn by its entry's shape. */
const NO_DRAWING: ReadonlySet<string> = new Set(['parts', 'none']);

/** The library def a thing placed while the world runs draws by (creator-kinds.ts): a point thing's, or, given the
 *  node's shape (a creator's `place --path | --area`: its line, field 16, or its outline, field 11), a path's or an
 *  area's; none for a building's parts, places or the engine's own kinds. */
export function placedDef(kind: string, shape?: { line?: number[][]; outline?: number[][] }): StoredDef | undefined {
  if (kind.startsWith('souls:') || NOT_THINGS.has(plainKind(kind).split(':').pop() ?? '')) return undefined;
  const d = libraryDef(kind);
  if (d?.form === 'point') return NO_DRAWING.has(d.make.kind) ? undefined : d;
  if (d?.form === 'path' && (shape?.line?.length ?? 0) >= 2) return d;
  if (d?.form === 'area' && (shape?.outline?.length ?? 0) >= 3) return d;
  return undefined;
}

/** A thing's outline (field 11, mm) as its entity's `outline` param, `[x, z]` metres in its own frame (#6895). */
export function outlineParam(n: { outline?: number[][] }): [number, number][] | undefined {
  return n.outline && n.outline.length >= 3 ? n.outline.map(([x, z]) => [m(x), m(z)] as [number, number]) : undefined;
}
/** A shaped thing's shape as the layer's entity holds it (metres, world: a path's line and width, an area's outline),
 *  or null for a point def or a node without its shape. */
export function shapeOf(def: StoredDef, n: { line?: number[][]; lineWidth?: number; outline?: number[][] }): Entity['shape'] | null {
  if (def.form === 'area' && n.outline && n.outline.length >= 3) return { area: n.outline.map(([x, z]) => [m(x), m(z)] as [number, number]) };
  if (def.form === 'path' && n.line && n.line.length >= 2) return { path: n.line.map(([x, z]) => [m(x), m(z)] as [number, number]), ...(n.lineWidth ? { width: m(n.lineWidth) } : {}) };
  return null;
}

/** The content kinds' entries as CarriedParts draws a part from its own shape (take-parts.ts): `souls-entry/1` with the
 *  kind's bounds (drawn as one box: the hatch), by plain kind name, for each kind no library def draws. `bounds`: each
 *  thing kind's `geometry.bounds_mm` (kind-bounds.ts, which the build fills); `plans`: the places that say a kind is a
 *  building plan (its KIND_PLANS). */
export function entryLooks(bounds: Record<string, number[]>, plans: Record<string, PlanPlaces> = {}): Map<string, Uint8Array> {
  const out = new UnlessLibrary(), enc = new TextEncoder();
  for (const [kind, b] of Object.entries(bounds)) out.set(kind, enc.encode(JSON.stringify({ format: 'souls-entry/1', kind, geometry: { bounds_mm: b }, ...(plans[kind] ? { slots: plans[kind] } : {}) })));
  return out;
}
/** A map of entries that answers only for kinds the library does not draw (a library def looks like the thing). */
export class UnlessLibrary extends Map<string, Uint8Array> {
  get(kind: string): Uint8Array | undefined { return placedDef(kind) ? undefined : super.get(kind); }
}

/** A thing's own solids (`[cx, cz, hx, hz, yaw mdeg, y0, y1, …]` mm in its frame) as a plain def of boxes, or null. */
export function solidsDef(kind: string, solids: number[][] | undefined): StoredDef | null {
  if (!solids?.length || !/@[0-9a-f]+$/.test(kind)) return null;
  const parts = solids.map(([cx, cz, hx, hz, yaw, y0, y1]) => ({ kind: 'box', at: [cx, (y0 + y1) / 2, cz], size: [2 * hx, Math.max(10, y1 - y0), 2 * hz], yaw, color: '#b8a58a' }));
  const lo = solids.reduce((a, s) => [Math.min(a[0], s[0] - s[2]), Math.min(a[1], s[5]), Math.min(a[2], s[1] - s[3])], [Infinity, Infinity, Infinity]);
  const hi = solids.reduce((a, s) => [Math.max(a[0], s[0] + s[2]), Math.max(a[1], s[6]), Math.max(a[2], s[1] + s[3])], [-Infinity, -Infinity, -Infinity]);
  const entry = { format: 'souls-entry/1', geometry: { bounds_mm: [0, 1, 2].map((k) => Math.max(10, hi[k] - lo[k])), parts } };
  const def = kindDef(kind, new TextEncoder().encode(JSON.stringify(entry)))?.def;
  // under a name of its own: the layer keeps one def a name, and the kind's definition may still come
  return def ? { ...def, name: `${def.name}-solids`, ref: `${def.name}-solids@1` } : null;
}

/** A building's size and storeys from its floors' surfaces (the walls stand around the floor: today's building/1 puts the
 *  floor inside walls 0.22 m thick). */
function buildingParams(origin: string, nodes: readonly NodeRec[]): Record<string, number> | null {
  const floors = nodes.filter((n) => n.origin?.startsWith(`${origin}/floor-`) && n.surfaces?.length);
  if (!floors.length) return null;
  const pts = floors[0].surfaces!.flatMap(([, ring]) => ring);
  const xs = pts.map((p) => p[0]), zs = pts.map((p) => p[1]);
  return { w: m(Math.max(...xs) - Math.min(...xs) + 440), d: m(Math.max(...zs) - Math.min(...zs) + 440), floors: floors.length };
}

/** The defs a thing's params name as a scatter's species (scatter/2's `palette: [{def: ref, …}]`). */
export function speciesDefs(params: unknown): string[] {
  const p = (params as { palette?: unknown } | undefined)?.palette;
  return Array.isArray(p) ? p.flatMap((x) => (typeof (x as { def?: unknown } | null)?.def === 'string' ? [(x as { def: string }).def] : [])) : [];
}

/** The bounds the world says it has, m: the outline of the place that is them (land a creator added); null: it says none. */
function boundsOf(nodes: Iterable<NodeRec>): { id: string; box: [number, number, number, number] } | null {
  for (const n of nodes) if (n.bounds && (n.outline?.length ?? 0) >= 3) {
    const xs = n.outline!.map((p) => p[0]), zs = n.outline!.map((p) => p[1]);
    return { id: n.id, box: [m(Math.min(...xs)), m(Math.min(...zs)), m(Math.max(...xs)), m(Math.max(...zs))] };
  }
  return null;
}

const watersOf = (nodes: readonly NodeRec[]) => { const w = new Waters(); w.take(nodes); return w.list; };
/** The snapshot of the world the stream's nodes hold. */
export function streamSnapshot(nodes: readonly NodeRec[], worldId: string, lib: Lib = pageLibrary(), covers: Readonly<Record<string, CoverFact>> = KIND_COVER, land: SheetGround | null = null): StreamSnapshot {
  const byId = new Map(nodes.map((n) => [n.id, n]));
  const ground = nodes.find((n) => plainKind(n.kind).endsWith(':ground') && (n.tiles || n.far));
  const heights = land ?? tileHeights(ground);
  const said = boundsOf(nodes)?.box, ext = ('keys' in heights ? landOfTiles(heights.keys(), said) : null) ?? landIn(ground?.farBox ?? land?.covered() ?? [-500, -500, 500, 500], said);
  const defs = new Map<string, StoredDef>(), entities: Entity[] = [], held: Entity[] = [], plain = new Set<string>();
  const own = worldDefs(nodes), defined = ownKinds(nodes), drawnAs = new Map<string, ReturnType<typeof kindDef>>();
  for (const n of nodes) {
    if (n.roam) continue; // #10179: the world itself moves it, and the page draws it where it goes (WorldMovedBodies.ts)
    const o = n.origin;
    if (!o || o.includes('/') || o.includes('.') || isBody(n) || NOT_THINGS.has(plainKind(n.kind).split(':').pop() ?? '')) continue;
    if (!/^[eh]_[a-z0-9]{4,12}$/.test(o)) continue;
    let def = (n.def ? own.get(n.def) ?? lib.get(n.def) : undefined) ?? null;
    const entry = def ? undefined : defined.get(n.kind);
    if (entry && !drawnAs.has(n.kind)) drawnAs.set(n.kind, kindDef(n.kind, entry));
    const made = entry && drawnAs.get(n.kind);
    if (made?.plan) continue; // where a building will stand: no viewer sees one (creator-kinds.ts `showPlans`)
    def ??= made?.def ?? libraryDef(n.kind, undefined, lib) ?? null;
    // a thing on a course no library def draws (a punt) is drawn by the takes, where its course has it (takes.ts)
    if (!def && n.course) continue;
    if (!def) { def = solidsDef(n.kind, n.solids); plain.add(`${plainKind(n.kind)}: ${def ? 'its solids as boxes' : 'not drawn (no def, no solids)'}`); }
    if (!def) continue;
    defs.set(def.ref, def);
    // a world's own def is kept as stored (import-eden's ground.defs): the defs it extends come with it, for resolvedDef
    for (let d: StoredDef | undefined = def, i = 0; d?.extends && i < 9; i++) { d = own.get(d.extends) ?? lib.get(d.extends); if (d) defs.set(d.ref, d); }
    const e: Entity = { id: o, def: def.ref, in: { parent: 'world' }, by: 'v2', born: 0, v: 1 };
    // #8371: what its kind says it is as ground cover, as the world publishes it with the kind (ground-cover-recipe.ts)
    const fact = made ? made.cover : covers[plainKind(n.kind)];
    if (fact) (e as CoverThing).cover = fact;
    const shape = shapeOf(def, n), at = shape ? null : placedOf(byId, n.id);
    if (shape) e.shape = shape;
    else {
      if (at) { e.p = at.p; e.r = at.yaw; }
      else if (!inHand(byId, n.id)) continue;
      if (n.scale && n.scale !== 1_000_000) e.s = n.scale / 1e6;
    }
    // its recorded params (W3) by the def it was imported from; else, from an older import, a building's size from its floors
    if (n.params && !def.name.startsWith('v2-')) e.params = n.params as Entity['params'];
    else if (def.make.kind === 'gen' && def.make.gen === 'building/1') { const bp = buildingParams(o, nodes); if (bp) e.params = bp; }
    // #6895: a point thing placed on an outline is drawn on it, as the world lays its places (vocab-look.ts `onOutlineOf`)
    const outline = shape ? undefined : outlineParam(n);
    if (outline) e.params = { ...e.params, outline };
    // a scatter's species named by def (a Mars camp's rock-fields: grass tufts, rocks, cacti) are drawn by those defs,
    // which the layer has only when the snapshot carries them: without, it draws each as an oak
    for (const ref of speciesDefs(e.params)) { const d = own.get(ref) ?? lib.get(ref); if (d) defs.set(d.ref, d); }
    (shape || at ? entities : held).push(e); // in a hand: the bodies' adapter draws it until it is set down
  }
  if (entities.length && !nodes.some((n) => n.params)) plain.add("params this world's import does not carry (before W3: colours, roofs, a door's size): the def's defaults");
  return {
    contract: 'world/1', worldId, seq: 0, counter: 0, seed: `v2:${worldId}`, constants: { extent: Math.max(ext[2] - ext[0], ext[3] - ext[1]), ground: 'land', base: 0 },
    state: stateOf(nodes.find((n) => n.parent === null), ground), ground: { schema: 'ground/1', base: 0, extent: ext, landforms: [], waters: watersOf(nodes) } as Ground,
    defs: [...defs.values()], entities, tiles: {}, heights, plain: [...plain], held,
  };
}

/** These of the world's own things as the first scene has them, made from the nodes of now: what came after that scene
 *  (world-state.ts `makes`). With them go the frames they stand in, their own parts, and the world's own defs and kinds. */
export function laterScene(ids: ReadonlySet<string>, nodes: ReadonlyMap<string, NodeRec>): { entities: Entity[]; defs: StoredDef[] } {
  const frames = new Set<string>(), of: NodeRec[] = [];
  for (const id of ids) for (let up = nodes.get(id)?.parent ?? null, depth = 0; up !== null && depth < 32 && !frames.has(up); up = nodes.get(up)?.parent ?? null, depth++) frames.add(up);
  for (const n of nodes.values()) {
    if (ids.has(n.id) || (n.parent !== null && ids.has(n.parent))) of.push(n);
    // a frame gives its place, the ground its defs and a kind its definition: neither is a thing to make again, nor its land
    else if (frames.has(n.id) || n.defBodies || n.defines) of.push({ ...n, origin: undefined, tiles: undefined, far: undefined });
  }
  const s = streamSnapshot(of, 'later'), own = new Set([...ids].map((id) => nodes.get(id)?.origin)), entities = s.entities.filter((e) => own.has(e.id));
  return { entities, defs: entities.length ? s.defs : [] };
}

/** The ground palettes the old page colours terrain by (world-compiler's `state.ground.palette`; the one list, #8148). */
const GROUND_PALETTES = new Set(PALETTES);

/** The world's state as the old page reads it, from the world node's sky fields (`sky-record.ts` F): how its sky is
 *  drawn (89, the palette) and whether its clock keeps the real day's pace (60, a day of 86,400 world seconds); and from
 *  the open ground, what its ground is made of (import-eden's field 103: a Mars camp's desert, not the default grass). */
export function stateOf(world: NodeRec | undefined, ground?: NodeRec): Record<string, unknown> {
  const f = { ...world?.fields, ...world?.sky } as Record<number, unknown>;
  const palette = typeof f[89] === 'string' ? (f[89] as string).split(':').pop()! : 'clear-day';
  const floor = ground?.groundPalette?.split(':').pop();
  return { sky: { palette }, ...(floor && GROUND_PALETTES.has(floor) ? { ground: { palette: floor } } : {}),
    ...(f[60] === undefined || Number(f[60]) === 86_400 ? { time: { clock: 'real' } } : {}) };
}

/** How long the first picture waits for a sheet of a large ground that is late. */
const SHEETS_MS = 3000;
/** Keeps the stream's nodes as the reader shows them, and offers the snapshot once the open ground is there. */
export class SceneFromStream {
  private readonly nodes = new Map<string, NodeRec>();
  private done = false;
  private land: SheetGround | null = null;
  /** Asks the reader for squares of a large world's ground (V2Bridge.wantGround). */
  ask: (squares: [number, number][]) => void = () => {};
  private readonly worldId: string;
  private readonly onHeld: (held: readonly Entity[]) => void;
  /** `onHeld`: hears of the things in a hand in that snapshot (WorldState.knows). */
  constructor(worldId: string, onHeld: (held: readonly Entity[]) => void = () => {}) { this.worldId = worldId; this.onHeld = onHeld; }
  /** The first scene of a world, which knows what is in a hand in it and has what comes after it made the same way. */
  static of(worldId: string, world: Pick<WorldState, 'knows' | 'makes'>): SceneFromStream {
    world.makes = (ids, nodes) => laterScene(ids, nodes as ReadonlyMap<string, NodeRec>);
    return new SceneFromStream(worldId, (held) => world.knows(held));
  }
  /** A large world's ground as it comes (V2Bridge.ground): before the first picture, and with each change after it. */
  ground(m: GroundMsg): void { this.sheets().receive(m); this.offer(); if (this.done) this.turn(); }
  /** The names of the sheets its ground has, once it is large. */
  private names: NodeRec['far'] | null = null;
  /** The open ground as a later message has it: the layer takes it over (ground-maker.ts; WorldEntityLayer `followForm`). */
  private again(n: NodeRec): void {
    if (n.far) { this.names = n.far; if (n.farBox) groundTime.box = n.farBox; this.turn(); return; }
    if (!this.names) { groundTime.named = groundTime.named ? { ...n, tilesChanged: undefined } : n; return; }
    this.names = null; groundTime.named = null; groundTime.now = tileHeights(n); groundTime.sheets = null; // small again
  }
  /** The place that says the world's bounds, as it is now. */
  private saidBy: string | null = null;
  private says(nodes: readonly NodeRec[], removed: readonly string[], whole: boolean): void {
    if (this.saidBy && (whole || removed.includes(this.saidBy))) { this.saidBy = null; groundTime.bounds = null; }
    const b = boundsOf(nodes); if (b) { this.saidBy = b.id; groundTime.bounds = b.box; }
  }
  /** A world that has grown large while the page is open: by its sheets, once all are here. */
  private turn(): void { if (this.names && this.sheets().has(this.names)) groundTime.sheets = this.sheets(); }
  private sheets(): SheetGround { if (!this.land) { this.land = new SheetGround(); this.land.ask = (squares) => this.ask(squares); } return this.land; }
  private readonly waters = new Waters();
  private waits = false; private waited = false;
  receive(msg: { t: string; s?: { nodes: NodeRec[]; removed: string[] }; p?: { nodes: NodeRec[]; removed: string[] } }): void {
    const c = msg.t === 'snapshot' ? msg.s : msg.t === 'part' ? msg.p : undefined;
    if (!c) return;
    if (this.waters.take(c.nodes, c.removed, msg.t === 'snapshot') && this.done) groundTime.waters = this.waters.list; // dug, filled, raised or taken away: the layer draws it so
    this.says(c.nodes, c.removed, msg.t === 'snapshot'); // before the ground: both change in one message
    if (this.done) { for (const n of c.nodes) if ((n.tiles || n.far) && plainKind(n.kind).endsWith(':ground')) this.again(n); return; } // a creator shapes the ground: the layer takes it (ground-maker.ts)
    for (const id of c.removed) this.nodes.delete(id);
    for (const n of c.nodes) this.nodes.set(n.id, n);
    // the open ground, with its terrain tiles or none (flat ground: N2's test world)
    this.offer();
  }
  private offer(): void {
    const ground = [...this.nodes.values()].find((n) => plainKind(n.kind).endsWith(':ground')); if (this.done || !ground) return;
    // its sheets come with the first nodes, or right after them; where the ground says how large it is, a late one is not
    // waited for long: its land is level until it comes
    if (ground.far && !this.land?.has(ground.far) && !(ground.farBox && this.waited)) {
      if (ground.farBox && !this.waits) { this.waits = true; setTimeout(() => { this.waited = true; this.offer(); }, SHEETS_MS); }
      return;
    }
    this.done = true; this.names = ground.far ?? null;
    const s = streamSnapshot([...this.nodes.values()], this.worldId, undefined, undefined, ground.far ? this.sheets() : null);
    (globalThis as { __soulsStreamScene?: unknown }).__soulsStreamScene = { entities: s.entities.length, defs: s.defs.length, tiles: s.heights.size, waters: s.ground.waters.length, plain: s.plain };
    // a renewed connection names its ground as an edit does: only the tiles that differ are taken, and one that waits is older
    // (a large world's says itself what changed: sheet-ground.ts)
    if ('want' in s.heights) groundTime.sheets = s.heights; else if (groundTime.sheets) { groundTime.sheets = null; groundTime.now = s.heights; } else if (!groundTime.now) groundTime.now = s.heights; else groundTime.named = [...this.nodes.values()].find((n) => n.tiles && plainKind(n.kind).endsWith(':ground')) ?? null;
    groundTime.waters = s.ground.waters;
    this.onHeld(s.held);
    offerScene(s);
  }
  watch<W extends { addEventListener(type: 'message', fn: (e: MessageEvent) => void): void }>(w: W): W {
    w.addEventListener('message', (e: MessageEvent) => this.receive(e.data));
    return w;
  }
}
