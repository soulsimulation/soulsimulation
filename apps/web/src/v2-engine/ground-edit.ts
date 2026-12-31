// #11471: a creator shapes the open ground with the mouse (god-ui/ground-tool.ts). It is the edit that the creator's client
// sends for `land raise|lower|flatten` and for a pond with even banks (soul's src/creator/terrain): the landform's place,
// the ground's changed cells, and a move for each thing resting where the ground rises or falls, by just that much. The world
// checks it whole and refuses it under a Soul or a building (`sim::edit::terrain`).
// The heights are the tiles' own whole millimetres and the landform is folded on as `v2/tools/terrain/patch.ts` does it (a
// test holds the two to the same ground). A tile goes as the cells that changed (`replica::edit::cells`): the page of a
// large world has a tile's heights without its classes, and a hill 24 m across is about 1 KB so, not 21 KB a tile.
import { GROUND_SCHEMA, TILE_M, TILE_N, heightAt, influenceBounds, type Ground, type Landform } from '@souls/ground';
import { groundOf, isThing, shortKind, type BuildNode } from './creator-build.ts';
import type { Op, Turn } from './creator-socket.ts';

export type Shape = 'raise' | 'lower' | 'flat' | 'water';
type Nodes = ReadonlyMap<string, BuildNode>;
type Point = [number, number];
/** A tile's heights, whole millimetres, a row of x for each z; null where the world has no ground, undefined where the page does
 *  not have it (a large world, far from the camera). */
export type TileOf = (tx: number, tz: number) => Int32Array | null | undefined;

/** N1's field numbers (`v2/crates/import-eden/src/lib.rs`) and the landform's parameters (G5). */
const F = { OUTLINE: 11, WATER_LEVEL: 18, PLACE_OF: 20, TILES: 25, LANDFORM: 28 };
/** The most operations one edit carries (`replica::edit::OPS_MOST`). */
const OPS_MOST = 256;
/** A landform's radius, m: `land` takes 1 to 400; a circle by hand is not smaller than a person can walk on. */
export const RADIUS = [2, 400] as const;
/** How far a pond's banks may differ in height, how far its water lies under the lowest, and how deep it is, m (`land pond`). */
const BANKS_RISE_M = 1.5, UNDER_BANK_M = 0.2, POND_DEEP_M = 1.2, POND_EDGE_M = 2;
const r2 = (v: number) => Math.round(v * 100) / 100;

/** How much a circle of radius `r` rises or sinks: a quarter of it, so that one can walk up; 12 m gives the 3 m of `land raise`. */
export const amountOf = (r: number): number => Math.max(0.3, Math.round(r * 2.5) / 10);
/** What the page says of a shape before it is made. */
export function shapeSaid(shape: Shape, r: number): string {
  const across = `${Math.round(r * 2)} m across`;
  return shape === 'raise' ? `${across}, ${amountOf(r)} m up` : shape === 'lower' ? `${across}, ${amountOf(r)} m down` : shape === 'flat' ? `${across}, as high as its middle` : `${across}, ${POND_DEEP_M} m deep`;
}
export const circle = ([cx, cz]: Point, r: number, k = 24): Point[] => Array.from({ length: k }, (_, i) => [r2(cx + r * Math.cos((2 * Math.PI * i) / k)), r2(cz + r * Math.sin((2 * Math.PI * i) / k))]);

/** The landform of a shape, its outline and its water, or why there is none; `height`: the ground's, m. */
export function landformOf(shape: Shape, c: Point, r: number, height: (x: number, z: number) => number, id: string): { landform: Landform; outline: Point[]; level?: number } | { why: string } {
  const outline = circle(c, r);
  if (shape !== 'water') {
    const op = shape === 'flat' ? 'flatten' : shape;
    return { landform: { id, kind: 'brush', op, c, r, ...(op === 'flatten' ? { amount: 1, level: r2(height(c[0], c[1])) } : { amount: amountOf(r) }) } as Landform, outline };
  }
  const banks: number[] = []; // every 3 m along them
  for (const [i, a] of outline.entries()) { const b = outline[(i + 1) % outline.length]!, n = Math.max(1, Math.round(Math.hypot(b[0] - a[0], b[1] - a[1]) / 3)); for (let k = 0; k < n; k++) banks.push(height(r2(a[0] + ((b[0] - a[0]) * k) / n), r2(a[1] + ((b[1] - a[1]) * k) / n))); }
  const low = Math.min(...banks), high = Math.max(...banks);
  if (high - low > BANKS_RISE_M) return { why: `The ground is too steep for a pond here: its banks would be ${(high - low).toFixed(1)} m apart in height. Make the ground flat first, or choose a level place.` };
  const level = r2(r2(low) - UNDER_BANK_M);
  return { landform: { id, kind: 'carve', area: outline, bed: r2(level - POND_DEEP_M), edge: POND_EDGE_M }, outline, level };
}

/** The ground's height as `shape` round `c` would leave it, m, from its height now: what is shown before anything is asked, by
 *  the arithmetic that makes it. Null: it can't be made there. */
export function toBe(shape: Shape, c: Point, r: number, height: (x: number, z: number) => number): ((x: number, z: number) => number) | null {
  const made = landformOf(shape, [r2(c[0]), r2(c[1])], r, height, 'shown'); if ('why' in made) return null;
  const g: Ground = { schema: GROUND_SCHEMA, base: 0, extent: [-1e9, -1e9, 1e9, 1e9], landforms: [made.landform], waters: [] };
  return (x, z) => { g.base = height(x, z); return heightAt(g, x, z); };
}

/** The landform folded onto one tile: its new heights, or null when it changes none (`v2/tools/terrain/patch.ts`). */
export function shaped(was: Int32Array, tx: number, tz: number, l: Landform): Int32Array | null {
  const [x0, z0, x1, z1] = influenceBounds(l), ox = tx * TILE_M, oz = tz * TILE_M, out = new Int32Array(was), g: Ground = { schema: GROUND_SCHEMA, base: 0, extent: [-1e9, -1e9, 1e9, 1e9], landforms: [l], waters: [] };
  let changed = false;
  for (let j = Math.max(0, Math.floor(z0 - oz)); j <= Math.min(TILE_M, Math.ceil(z1 - oz)); j++) for (let i = Math.max(0, Math.floor(x0 - ox)); i <= Math.min(TILE_M, Math.ceil(x1 - ox)); i++) {
    const k = j * TILE_N + i; g.base = was[k]! / 1000;
    const h = Math.round(heightAt(g, ox + i, oz + j) * 1000);
    if (h !== was[k]) { out[k] = h; changed = true; }
  }
  return changed ? out : null;
}

/** The ground's height at (x, z) µm on a tile, µm, as the engine reads it (`ground::scene::Terrain::height_at`): bilinear in
 *  whole micrometres, rounded half up, so that a thing is lifted by exactly what the world expects. */
function heightOn(h: Int32Array, tx: number, tz: number, x: number, z: number): number {
  const s = 1_000_000n, side = BigInt(TILE_M) * s, last = BigInt(TILE_M - 1), fx = BigInt(x) - BigInt(tx) * side, fz = BigInt(z) - BigInt(tz) * side;
  const i = fx / s < last ? fx / s : last, j = fz / s < last ? fz / s : last, u = fx - i * s, v = fz - j * s;
  const at = (a: bigint, b: bigint) => BigInt(h[Number(b) * TILE_N + Number(a)]!) * 1000n;
  const sum = at(i, j) * (s - u) * (s - v) + at(i + 1n, j) * u * (s - v) + at(i, j + 1n) * (s - u) * v + at(i + 1n, j + 1n) * u * v, d = s * s, n = sum + d / 2n;
  return Number(n >= 0n ? n / d : -((-n + d - 1n) / d));
}

/** A tile's heights as its record has them: little-endian, whatever the machine. */
export function bytesOf(h: Int32Array): Uint8Array { const out = new Uint8Array(h.length * 4), v = new DataView(out.buffer); for (let i = 0; i < h.length; i++) v.setInt32(i * 4, h[i]!, true); return out; }
function mmOf(b: Uint8Array): Int32Array { const v = new DataView(b.buffer, b.byteOffset, b.byteLength), out = new Int32Array(b.byteLength / 4); for (let i = 0; i < out.length; i++) out[i] = v.getInt32(i * 4, true); return out; }

/** The row of the tile `(tx, tz)` with only the cells that changed (`replica::edit::cells`): the amount added to each, as
 *  differences of differences in zigzag varints; made on `was`, by its hash, so it is refused on any other ground. */
export async function cellsRow(tx: number, tz: number, was: Int32Array, now: Int32Array): Promise<Map<number, unknown>> {
  let x0 = TILE_N, x1 = 0, y0 = TILE_N, y1 = 0;
  for (let k = 0; k < was.length; k++) if (was[k] !== now[k]) { const i = k % TILE_N, j = (k - i) / TILE_N; x0 = Math.min(x0, i); x1 = Math.max(x1, i); y0 = Math.min(y0, j); y1 = Math.max(y1, j); }
  const d = (i: number, j: number) => (i < x0 || j < y0 ? 0 : now[j * TILE_N + i]! - was[j * TILE_N + i]!), bytes: number[] = [];
  for (let j = y0; j <= y1; j++) for (let i = x0; i <= x1; i++) {
    const n = d(i, j) - d(i - 1, j) - d(i, j - 1) + d(i - 1, j - 1);
    let z = ((n << 1) ^ (n >> 31)) >>> 0;
    while (z >= 0x80) { bytes.push((z & 0x7f) | 0x80); z >>>= 7; }
    bytes.push(z);
  }
  const hash = new Uint8Array(await crypto.subtle.digest('SHA-256', bytesOf(was) as Uint8Array<ArrayBuffer>));
  return new Map<number, unknown>([[0, 'souls:cells'], [1, tx], [2, tz], [3, 2], [4, TILE_N], [5, x0], [6, y0], [7, x1 - x0 + 1], [8, y1 - y0 + 1], [9, Uint8Array.from(bytes)], [10, hash.slice(0, 8)]]);
}

/** The open ground's tiles as the page has them: from its record (a smaller world), else from what is held of a large one near
 *  the camera (`land`: the entity layer's SheetGround, in metres). Null: no ground that this page can shape. */
export function tilesOf(nodes: Nodes, land: { tileAt(tx: number, tz: number): Float32Array | undefined } | null | undefined): { id: string; tile: TileOf } | null {
  const id = groundOf(nodes), n = id ? nodes.get(id) as (BuildNode & { tileSize?: number; far?: unknown; farBox?: number[] }) | undefined : undefined;
  if (!id || !n || n.tileSize !== TILE_M * 1000) return null;
  if (n.tiles) {
    const by = new Map((n.tiles as [number, number, Uint8Array][]).map((t) => [`${t[0]},${t[1]}`, t[2]]));
    return { id, tile: (tx, tz) => { const b = by.get(`${tx},${tz}`); return b?.byteLength === TILE_N * TILE_N * 4 ? mmOf(b) : null; } };
  }
  const box = n.farBox;
  return n.far && box && land ? { id, tile: (tx, tz) => {
    const h = land.tileAt(tx, tz); if (h) return Int32Array.from(h, (v) => Math.round(v * 1000));
    return (tx + 1) * TILE_M <= box[0]! || tz * TILE_M >= box[3]! || tx * TILE_M >= box[2]! || (tz + 1) * TILE_M <= box[1]! ? null : undefined;
  } } : null;
}

const plain = (k: string) => k.split('@')[0]!;
const isBody = (n: BuildNode) => !!n.soul || /:(humanoid|body)$/.test(plain(n.kind));
/** Whether `n` holds a floor: a building, under which the world changes no ground. */
const buildings = (nodes: Nodes): Set<string> => { const out = new Set<string>(); for (const n of nodes.values()) if (n.parent && /:floor$/.test(plain(n.kind))) out.add(n.parent); return out; };
/** How far round the middle of its feet a Soul stands on the ground, m (the client's `BODY_REACH_UM`). */
const STANDS_M = 0.35;
const soulThere = (far: number) => `Not now: a Soul stands on that ground, ${far.toFixed(1)} m from the middle. Try again when it has moved.`;
/** What the world refused a shape round `c` for, to be named and shown: the building or the Soul nearest to its middle. */
export function inTheWay(nodes: Nodes, refusal: string | undefined, c: Point, r = 0): { id: string; says: string } | null {
  // (the world tries an edit out before it asks who stands there: a Soul's own body is then a thing that was left behind)
  const soul = refusal === 'edit.terrain-under-soul' || refusal === 'edit.terrain-unsettled', held = soul ? null : refusal === 'edit.terrain-under-building' ? buildings(nodes) : new Set<string>(), ground = groundOf(nodes);
  let best: BuildNode | null = null, near = Infinity;
  for (const n of nodes.values()) {
    if (!n.pos || n.parent !== ground || (held ? !held.has(n.id) : !isBody(n))) continue;
    const d = Math.hypot(n.pos[0] / 1e6 - c[0], n.pos[2] / 1e6 - c[1]); if (d < near) { near = d; best = n; }
  }
  if (!best || refusal === 'edit.terrain-unsettled' && near > r + 1) return null;
  return { id: best.id, says: soul ? soulThere(near) : `The ground can't change there: the ${shortKind(best.kind)} stands on it, its middle ${near.toFixed(1)} m away.` };
}

const NOT_HERE = 'Part of that ground lies outside this world, or too far from the camera to be shaped. Go nearer, or make it smaller.';
/** What a shape asks of the world, and how many things go along with the ground; or why not, and the thing in the way (`at`). */
export type Asking = { ops: Op[]; moved: number } | { why: string; at?: string };
/** The edit that makes `shape` round `c` (m, the world's frame) with radius `r`. `kind`: the world's kind of a place; `size`: how
 *  large a thing is ([x, y, z] m), where the page can say. */
export async function groundOps(nodes: Nodes, ground: { id: string; tile: TileOf }, shape: Shape, c: Point, r: number, kind: string, size: (n: BuildNode) => readonly number[] | null = () => null, id = `l_${Date.now().toString(36)}`): Promise<Asking> {
  const tiles = new Map<string, Int32Array | null | undefined>(), tile = (tx: number, tz: number) => { const k = `${tx},${tz}`; if (!tiles.has(k)) tiles.set(k, ground.tile(tx, tz)); return tiles.get(k); };
  let missing = false;
  const height = (x: number, z: number) => { const tx = Math.floor(x / TILE_M), tz = Math.floor(z / TILE_M), t = tile(tx, tz); if (!t) { missing = true; return 0; } return heightOn(t, tx, tz, Math.round(x * 1e6), Math.round(z * 1e6)) / 1e6; };
  const made = landformOf(shape, [r2(c[0]), r2(c[1])], r, height, id), middle = height(c[0], c[1]);
  if (missing || !Number.isFinite(middle)) return { why: NOT_HERE };
  if ('why' in made) return made;
  const { landform: l, outline, level } = made, [x0, z0, x1, z1] = influenceBounds(l), now = new Map<string, Int32Array>(), rows: Map<number, unknown>[] = [];
  for (let tz = Math.floor(z0 / TILE_M); tz <= Math.floor(z1 / TILE_M); tz++) for (let tx = Math.floor(x0 / TILE_M); tx <= Math.floor(x1 / TILE_M); tx++) {
    const was = tile(tx, tz); if (was === undefined) return { why: NOT_HERE }; if (!was) continue; // past the world's edge there is no ground to change
    const to = shaped(was, tx, tz, l); if (to) { now.set(`${tx},${tz}`, to); rows.push(await cellsRow(tx, tz, was, to)); }
  }
  if (!rows.length) return { why: 'The ground is so already: nothing would change.' };
  // whoever stands there is looked for first, as `land` does it
  const differs = (i: number, j: number) => { const tx = Math.floor(i / TILE_M), tz = Math.floor(j / TILE_M), to = now.get(`${tx},${tz}`), was = tile(tx, tz), k = (j - tz * TILE_M) * TILE_N + i - tx * TILE_M; return !!to && !!was && [k, k + 1, k + TILE_N, k + TILE_N + 1].some((q) => to[q] !== was[q]); };
  let soul: { id: string; far: number } | null = null;
  for (const n of nodes.values()) {
    if (n.parent !== ground.id || !n.pos || n.slot != null || !isBody(n)) continue;
    const x = n.pos[0] / 1e6, z = n.pos[2] / 1e6, far = Math.hypot(x - c[0], z - c[1]); if (soul && far >= soul.far) continue;
    for (let i = Math.floor(x - STANDS_M); i <= Math.floor(x + STANDS_M); i++) for (let j = Math.floor(z - STANDS_M); j <= Math.floor(z + STANDS_M); j++) if (differs(i, j)) soul = { id: n.id, far };
  }
  if (soul) return { why: soulThere(soul.far), at: soul.id };
  const moves: Op[] = [], held = buildings(nodes); let way: { id: string; far: number } | null = null, moved = 0;
  for (const n of nodes.values()) {
    if (n.parent !== ground.id || !n.pos || n.slot != null || plain(n.kind) === 'eden:place' || isBody(n)) continue;
    const [x, y, z] = n.pos, far = Math.hypot(x / 1e6 - c[0], z / 1e6 - c[1]);
    if (level !== undefined && isThing(n)) { const s = size(n), half = s ? Math.min(s[0]!, s[2]!) / 2 : 0.25; if (far < r + half && (!way || far < way.far)) way = { id: n.id, far }; }
    let tx = Math.floor(x / 1e6 / TILE_M), tz = Math.floor(z / 1e6 / TILE_M);
    if (!tile(tx, tz) && x === tx * TILE_M * 1e6) tx--; if (!tile(tx, tz) && z === tz * TILE_M * 1e6) tz--; // on the world's last edge, as the engine reads it
    const to = now.get(`${tx},${tz}`); if (!to) continue;
    const rise = heightOn(to, tx, tz, x, z) - heightOn(tile(tx, tz)!, tx, tz, x, z); if (!rise) continue;
    moves.push({ op: 'move', node: n.id, at: { x, y: y + rise, z }, ...(n.rot ? { rot: [...n.rot] as Turn } : {}), ...(n.support ? { support: n.support } : {}) });
    if (isThing(n) && !held.has(n.id)) moved++;
  }
  if (way) return { why: `The ${shortKind(nodes.get(way.id)!.kind)} stands where the water would be, ${way.far.toFixed(1)} m from its middle. Move it first, or choose another place.`, at: way.id };
  if (moves.length + 2 > OPS_MOST) return { why: `${moves.length} things stand on that ground, and one edit can take ${OPS_MOST - 2} along. Make it smaller.` };
  const fields = new Map<number, unknown>([[F.OUTLINE, outline.map(([x, z]) => [Math.round(x * 1000) || 0, Math.round(z * 1000) || 0])], ...(level === undefined ? [] : [[F.WATER_LEVEL, Math.round(level * 1000) || 0] as [number, unknown]]),
    [F.PLACE_OF, level === undefined ? 'eden:landform' : 'eden:water'], [F.LANDFORM, new TextEncoder().encode(JSON.stringify(l))]]);
  return { moved, ops: [{ op: 'place', name: 1, kind, parent: ground.id, at: { x: 0, y: 0, z: 0 }, fields }, { op: 'rows', node: ground.id, field: F.TILES, rows }, ...moves] };
}
