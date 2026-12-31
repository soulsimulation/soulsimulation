// scatter/2 and orchard/1 mesh halves: one InstancedMesh per species (≤ 16 draws for a whole
// forest), per-instance tone and size from the seed. A palette entry with `def` instances that
// def's own mesh half (any kit tree, rock or flower) instead of a built-in species. Exclusions
// come from the model: solids (footprints), roads/paths/plazas/pitches (surfaces), buildings.
// Owner: L3.
import { centreLine, expandKitProgram, kitWhen, orchardPoints, paletteOf, queryOf, scatter2Points, type KitShape, type ScatterPoint } from '@souls/generators';
import { eachCell, ownReach } from '@souls/ground/cells';
import type { Entity, WorldModel } from '@souls/world-compiler';
import * as THREE from 'three';
import { meshFor, registerMesh, type MeshCtx } from './registry.ts';
import { blockTest, shapeBox, shapeHits, throughBoard, type BlockCells, type BlockShape, type Board } from './block-test.ts';
import type { Plank } from './planks.ts';
import { speciesGeometry } from './species.ts';
import { vertexMaterial } from './soup.ts';
import { scatterSight } from './scatter-sight.ts';

const num = (v: unknown, d: number) => (typeof v === 'number' && Number.isFinite(v) ? v : d);

/** The blocked-ground index is the same for every scatter in one world state: built once per model revision (Eden 2026's
 * ~240 woodlands each rebuilt it over all ~3,800 entities, ~18 s of first frame), keyed by the model's safety cache key.
 * P7: built by region. A scatter adds only the things that can reach its own area (BLOCK_REACH metres around it, by each
 * thing's root pose or shape box: no footprint bakes for the rest), so a phone's near-first build pays for the things near
 * the arrival only (Eden 2026: 0.37 s of 4x CPU for every footprint before the card); the whole index when asked without a
 * region. Each thing is added once; shapes in a cell are tested as a set, so the order they were added in is immaterial. */
type Anchor = { e: Entity; box: [number, number, number, number]; reach: number };
type BlockState = { pad: number; cells: BlockCells; done: Set<string>; all: boolean; anchors?: Anchor[] };
const blockIndex = new WeakMap<object, BlockState>();
export const BLOCK_CELL = 16;
/** No thing's blocked ground reaches farther than this from its root's stored pose (a building's floor plan, its furniture). */
export const BLOCK_REACH = 96;
/** The blocked-ground cells of a model (solid footprints and paved / road surfaces), cached per model revision: all of
 *  them, or (`region` [x0, z0, x1, z1]) at least every shape that can cover a point in that box. */
export function blockCellsOf(model: WorldModel, pad = 0.6, region?: readonly [number, number, number, number]): BlockCells {
  const key = model.safetyCacheKey(); let st = blockIndex.get(key);
  if (!st || st.pad !== pad) { st = { pad, cells: new Map(), done: new Set(), all: false }; blockIndex.set(key, st); }
  if (st.all) return st.cells;
  const s = st;
  model.readPass(() => {
    if (!region) { for (const e of model.entities.values()) if (!s.done.has(e.id)) { s.done.add(e.id); addBlocks(model, e, pad, s.cells); } s.all = true; return; }
    s.anchors ??= blockAnchors(model);
    for (const a of s.anchors) if (a.box[0] <= region[2] + a.reach && a.box[2] >= region[0] - a.reach && a.box[1] <= region[3] + a.reach && a.box[3] >= region[1] - a.reach && !s.done.has(a.e.id)) { s.done.add(a.e.id); addBlocks(model, a.e, pad, s.cells); }
    if (s.done.size >= model.entities.size) s.all = true;
  });
  return st.cells;
}
/** All of `blockCellsOf(model, pad)`, a few things a step, for who can wait for it: each step of a town of 10,000 things takes
 *  well under a millisecond, all of them 15 to 20. When the model changes in between, the last steps see it and the first do
 *  not: who asks looks at the model's key again. */
export function* blockCellsSteps(model: WorldModel, pad = 0.6, all = [...model.entities.values()], key = model.safetyCacheKey()): Generator<void, BlockCells> {
  const had = blockIndex.get(key);
  if (had?.all && had.pad === pad) return had.cells;
  const cells: BlockCells = new Map();
  for (let i = 0; i < all.length; i += BLOCK_STEP) {
    model.readPass(() => { for (const e of all.slice(i, i + BLOCK_STEP)) addBlocks(model, e, pad, cells); });
    yield;
  }
  if (model.safetyCacheKey() === key) blockIndex.set(key, { pad, cells, done: new Set(all.map((e) => e.id)), all: true });
  return cells;
}
const BLOCK_STEP = 100;
/** Where each thing is, without a bake: its shape's box, else its root ancestor's stored pose (a point box), and how far
 *  its blocked ground can reach beyond that box. */
function blockAnchors(model: WorldModel): Anchor[] {
  const out: Anchor[] = [], reachOf = new Map<string, number>();
  for (const e of model.entities.values()) {
    let r: Entity = e; for (let depth = 0; r.in.parent !== 'world' && depth < 8; depth++) { const up = model.get(r.in.parent); if (!up) break; r = up; }
    const pts = r.shape && 'area' in r.shape ? r.shape.area as number[][] : r.shape && 'path' in r.shape ? r.shape.path as number[][] : null;
    if (pts?.length) { let x0 = Infinity, z0 = Infinity, x1 = -Infinity, z1 = -Infinity; for (const [x, z] of pts) { x0 = Math.min(x0, x); z0 = Math.min(z0, z); x1 = Math.max(x1, x); z1 = Math.max(z1, z); } out.push({ e, box: [x0, z0, x1, z1], reach: BLOCK_REACH }); continue; }
    const p = (r as { p?: number[] }).p;
    let reach = reachOf.get(r.id); if (reach === undefined) { reach = rootReach(model, r); reachOf.set(r.id, reach); }
    // no stored pose: everywhere (always added)
    out.push({ e, box: p && Number.isFinite(p[0]) && Number.isFinite(p[2]) ? [p[0], p[2], p[0], p[2]] : [-Infinity, -Infinity, Infinity, Infinity], reach });
  }
  return out;
}
/** t4-phone: a building's floor plan, porch and furniture stay within its own size of its pose (the layout is centred on
 *  it: half the diagonal, a porch or balcony a few metres more), so a building and everything in it reaches twice its
 *  diagonal plus 12 m at most; the town around a phone's first trees then bakes no far footprints (Eden 2026: ~0.4 s of
 *  4x CPU before the poster). Anything else, or one without a numeric size: BLOCK_REACH. */
function rootReach(model: WorldModel, r: Entity): number {
  const d = model.resolvedDef(r.def); if (!d || d.make.kind !== 'gen') return BLOCK_REACH;
  const pr = (r.params ?? {}) as Record<string, unknown>, scale = Math.max(1, Math.abs(num((r as { s?: unknown }).s, 1)));
  // a kit thing (a tree, a lamp, a stall) within three times its declared box (its def's size, which its build is held
  // to), stretched by its own sx / sz and scale, plus 8 m
  if (d.make.gen === 'kit/2') {
    const box = (d as { size?: { box?: unknown } }).size?.box;
    if (!Array.isArray(box) || box.length !== 3 || !box.every((v) => Number.isFinite(v))) return BLOCK_REACH;
    const stretch = Math.max(1, Math.abs(num(pr.sx, 1)), Math.abs(num(pr.sz, 1)));
    return Math.min(BLOCK_REACH, 3 * Math.hypot(box[0] as number, box[2] as number) * stretch * scale + 8);
  }
  if (d.make.gen !== 'building/1') return BLOCK_REACH;
  let w = num(pr.w, NaN), dd = num(pr.d, NaN);
  const plan = pr.plan as { floors?: { rooms?: { rect?: unknown }[] }[] } | undefined;
  for (const f of plan?.floors ?? []) for (const room of f?.rooms ?? []) { const rc = room?.rect; if (Array.isArray(rc) && rc.length === 4 && rc.every(Number.isFinite)) { w = Math.max(Number.isFinite(w) ? w : 0, Math.abs(rc[0]), Math.abs(rc[2]), Math.abs(rc[2] - rc[0])); dd = Math.max(Number.isFinite(dd) ? dd : 0, Math.abs(rc[1]), Math.abs(rc[3]), Math.abs(rc[3] - rc[1])); } }
  if (!(w > 0) || !(dd > 0)) return BLOCK_REACH;
  return Math.min(BLOCK_REACH, (2 * Math.hypot(w, dd) + 12) * scale);
}
/** A spatial test for "something is already here": solid footprints and paved / road surfaces (block-test.ts). */
export function blockedBy(model: WorldModel, self: Entity, pad = 0.6): (x: number, z: number) => boolean {
  return blockTest(blockCellsOf(model, pad, regionOf(self)), BLOCK_CELL, self.id);
}
/** Whether a plant `h` tall whose foot is at (x, y, z) would come up through boards that lie over the ground there (a pier, a low bridge). */
export function underBoards(model: WorldModel, self: Entity, pad = 0.6): (x: number, y: number, z: number, h: number) => boolean {
  const cells = blockCellsOf(model, pad, regionOf(self));
  return (x, y, z, h) => (cells.get(`${Math.floor(x / BLOCK_CELL)},${Math.floor(z / BLOCK_CELL)}`) ?? []).some((s) => !!s.low && s.id !== self.id && throughBoard(s.low, y, h) && shapeHits(s, x, z));
}
function regionOf(e: Entity): [number, number, number, number] | undefined {
  const area = e.shape && 'area' in e.shape ? e.shape.area as number[][] : null; if (!area?.length) return undefined;
  const r: [number, number, number, number] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const [x, z] of area) { r[0] = Math.min(r[0], x); r[1] = Math.min(r[1], z); r[2] = Math.max(r[2], x); r[3] = Math.max(r[3], z); }
  return r;
}
const OUTSIDE_SLOTS = new Set(['front', 'porch', 'balcony']);
function addBlocks(model: WorldModel, e: Entity, pad: number, cells: BlockCells, C = BLOCK_CELL): void {
  // cut to the world, and a thing's own box to 1 km across (packages/ground cells.ts), whatever its state has made of it
  const world = model.ground().extent;
  const put = (x0: number, z0: number, x1: number, z1: number, s: BlockShape) => eachCell([x0, z0, x1, z1], C, world, (gx, gz) => { const k = `${gx},${gz}`; const l = cells.get(k); if (l) l.push(s); else cells.set(k, [s]); });
  const own = (c: readonly number[], h: readonly number[], pad: number, s: BlockShape) => { const r = ownReach(Math.hypot(h[0], h[1]) + pad); put(c[0] - r, c[1] - r, c[0] + r, c[1] + r, s); };
  {
    // t4-phone: a thing in a building's room or floor stands inside its floor plan, which the building blocks whole (below):
    // no slot pose or bake for it (Eden 2026: ~3,200 pieces of furniture; their poses bake every house's layout). The
    // front stand, porch, balcony and wall hang points are outside that plan and keep their own.
    const slot = e.in.slot;
    if (slot && !OUTSIDE_SLOTS.has(slot) && !slot.startsWith('wall-') && e.in.parent !== 'world') { const up = model.get(e.in.parent), ud = up && model.resolvedDef(up.def); if (ud && ud.make.kind === 'gen' && ud.make.gen === 'building/1') return; }
    const d = model.resolvedDef(e.def); if (!d) return;
    const gen = d.make.kind === 'gen' ? d.make.gen : '';
    // #11096, #11475: a deck laid along a line has only its rails as footprint. Its boards lie where the world laid them (`planks`),
    // which is how it is drawn (planks.ts); one without them at the height its bake says, stretch by stretch
    const laid = (e.params as { planks?: Plank[] } | undefined)?.planks;
    const board = (s: BlockShape) => { const b = shapeBox(s); put(b[0], b[1], b[2], b[3], s); };
    if (laid) for (const k of laid) board(boardShape(e.id, k.ring, k.y));
    if (gen === 'scatter/1' || gen === 'scatter/2' || gen === 'landform/1' || gen === 'lake/1' || gen === 'river/1' || gen.startsWith('cliff') || gen.startsWith('terrace') || gen.startsWith('brush') || gen.startsWith('channel') || gen === 'lawn/1' || gen === 'shore/1') return;
    if ((gen === 'road/1' || gen === 'path/1') && e.shape && 'path' in e.shape) {
      const c = centreLine(e.shape), w = num(e.params?.width, gen === 'road/1' ? 6 : 1.6) + 2 * (num(e.params?.shoulder, gen === 'road/1' ? 0.6 : 0)) + pad * 2;
      for (let i = 1; i < c.length; i++) put(Math.min(c[i - 1][0], c[i][0]) - w, Math.min(c[i - 1][1], c[i][1]) - w, Math.max(c[i - 1][0], c[i][0]) + w, Math.max(c[i - 1][1], c[i][1]) + w, { kind: 'line', c: [c[i - 1], c[i]], w: w / 2, id: e.id });
      return;
    }
    if (e.shape && 'area' in e.shape && (gen === 'plaza/1' || gen === 'pitch/1' || gen === 'parking/1' || gen === 'deck/1' || gen === 'garden-bed/1' || gen === 'orchard/1')) {
      const p = e.shape.area as [number, number][]; let x0 = Infinity, z0 = Infinity, x1 = -Infinity, z1 = -Infinity; for (const [x, z] of p) { x0 = Math.min(x0, x); z0 = Math.min(z0, z); x1 = Math.max(x1, x); z1 = Math.max(z1, z); }
      put(x0 - pad, z0 - pad, x1 + pad, z1 + pad, { kind: 'poly', p, id: e.id }); return;
    }
    // a building's whole floor plan is blocked, not only its walls: no flowers or saplings growing indoors
    if (gen === 'building/1') { const fp = model.footprint(e, d), yaw = model.worldPose(e).yaw, co = Math.cos(yaw), si = Math.sin(yaw); let a0 = Infinity, b0 = Infinity, a1 = -Infinity, b1 = -Infinity, cx = 0, cz = 0;
      for (const o of fp) { cx += o.c[0] / fp.length; cz += o.c[1] / fp.length; }
      for (const o of fp) { const oc = Math.cos(o.yaw), os = Math.sin(o.yaw); for (const [i, j] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) { const x = o.c[0] + i * o.half[0] * oc + j * o.half[1] * os - cx, z = o.c[1] - i * o.half[0] * os + j * o.half[1] * oc - cz, a = x * co - z * si, b = x * si + z * co; a0 = Math.min(a0, a); a1 = Math.max(a1, a); b0 = Math.min(b0, b); b1 = Math.max(b1, b); } }
      if (fp.length) { const ma = (a0 + a1) / 2, mb = (b0 + b1) / 2, c: [number, number] = [cx + ma * co + mb * si, cz - ma * si + mb * co], h: [number, number] = [(a1 - a0) / 2 + pad, (b1 - b0) / 2 + pad]; own(c, h, 0, { kind: 'obb', c, h, yaw, id: e.id }); }
    }
    if (e.shape && !laid) for (const q of model.bake(d, e.params ?? {}, e.seed ?? 0, e.shape).surfaces ?? []) if (q.abs && Number.isFinite(q.y)) board(boardShape(e.id, q.polygon as [number, number][], q.y));
    for (const o of model.footprint(e, d)) own(o.c, o.half, pad, { kind: 'obb', c: o.c, h: [o.half[0] + pad, o.half[1] + pad], yaw: o.yaw, id: e.id });
    // #8249: a kit thing's floor lying on the ground (a dance floor's tiles, a rug) is too low to be a collider (kit.ts:
    // under 0.3 m), so it has no footprint, but nothing grows through it either: each such shape is blocked, padded as a
    // footprint is (a scattered plant's point is jittered after its test)
    if (gen === 'kit/2' && d.make.kind === 'gen') for (const o of groundShapes(model, e, d.make.args)) if (o.ring) { const b = shapeBox({ kind: 'poly', p: o.ring, id: e.id }); put(b[0], b[1], b[2], b[3], { kind: 'poly', p: o.ring, id: e.id, ...(o.low ? { low: o.low } : {}) }); } else { const p = o.low ? BOARD_PAD : pad; own(o.c, o.half, p, { kind: 'obb', c: o.c, h: [o.half[0] + p, o.half[1] + p], yaw: o.yaw, id: e.id, ...(o.low ? { low: o.low } : {}) }); }
    // #870: a footprinted kit's (or a mesh sidecar's) ground rooms are walkable floor, not colliders, but no meadow either:
    // each floor-0 room polygon is blocked in the thing's world pose (the bake footprint() just made, memoised). Only a
    // def with a footprint has rooms: the rest skip the second bake lookup
    if (d.make.kind === 'mesh' ? d.make.footprint : d.make.kind === 'gen' && d.make.gen === 'kit/2' && d.make.args?.footprint) {
      const rooms = model.bake(d, e.params ?? {}, e.seed ?? 0, e.shape).rooms;
      if (rooms?.length) {
        const world = d.form !== 'point' && e.in.parent === 'world', wp = world ? null : model.worldPose(e), co = wp ? Math.cos(wp.yaw) : 1, si = wp ? Math.sin(wp.yaw) : 0;
        for (const room of rooms) {
          if (room.floor !== 0 || !(room.polygon?.length >= 3)) continue;
          const p = room.polygon.map(([x, z]): [number, number] => wp ? [wp.x + (x * co + z * si) * wp.s, wp.z + (-x * si + z * co) * wp.s] : [x, z]);
          let x0 = Infinity, z0 = Infinity, x1 = -Infinity, z1 = -Infinity; for (const [x, z] of p) { x0 = Math.min(x0, x); z0 = Math.min(z0, z); x1 = Math.max(x1, x); z1 = Math.max(z1, z); }
          if (Number.isFinite(x0 + z0 + x1 + z1)) put(x0, z0, x1, z1, { kind: 'poly', p, id: e.id });
        }
      }
    }
  }
}

/** #8249: the shapes of a kit thing that lie flat on the ground under it (a floor's tiles, a rug, a mat): upright boxes
 *  and cylinders no taller than a collider, and plates cut to an outline (`ring`: the floor of a building drawn by its own
 *  shapes, #11831), their underside within 5 cm of the ground and at least 0.5 m across, as
 *  world boxes. A taller shape has a footprint already. One above the ground there (a bridge's boards, a plate on a table) goes
 *  with its height (`low`): the ground under its ends need not be the ground under its middle. */
const BOARD_PAD = 0.15;   // a blade leans so far
const BOARD_THICK = 0.2;  // boards and the beams under them
/** A board of a deck, its top at `y`: what would stand through it does not grow. */
export const boardShape = (id: string, p: [number, number][], y: number): BlockShape => ({ kind: 'poly', p, id, low: [y - BOARD_THICK, y] });
const BOARD_UP = 1.8;     // no plant that asks for boards is taller, the reeds of a bank neither: a board higher above its thing's foot is left out
function groundShapes(model: WorldModel, e: Entity, args: unknown): GroundShape[] {
  const shapes = flatShapesOf(args, (e.params ?? {}) as Record<string, unknown>); if (!shapes.length) return [];
  const world = e.in.parent === 'world' && model.resolvedDef(e.def)?.form !== 'point', wp = world ? null : model.worldPose(e);
  const co = wp ? Math.cos(wp.yaw) : 1, si = wp ? Math.sin(wp.yaw) : 0, s = wp?.s ?? 1, out: GroundShape[] = [];
  for (const { at, half, h, yaw, ring } of shapes) {
    const x = wp ? wp.x + (at[0] * co + at[2] * si) * s : at[0], z = wp ? wp.z + (-at[0] * si + at[2] * co) * s : at[2];
    const y = model.terrain.sample(x, z), under = wp ? wp.y + (at[1] - h / 2) * s : at[1] - h / 2 + y, lies = Math.abs(under - y) <= 0.05;
    if (!lies && at[1] - h / 2 > BOARD_UP) continue;
    const cut = ring?.map(([a, b]): [number, number] => { const lx = a * Math.cos(yaw) + b * Math.sin(yaw), lz = b * Math.cos(yaw) - a * Math.sin(yaw); return [x + (lx * co + lz * si) * s, z + (lz * co - lx * si) * s]; });
    out.push({ c: [x, z], half: [half[0] * s, half[1] * s], yaw: (wp?.yaw ?? 0) + yaw, ...(cut ? { ring: cut } : {}), ...(lies ? {} : { low: [under, under + h * s] as const }) });
  }
  return out;
}
type GroundShape = { c: [number, number]; half: [number, number]; yaw: number; low?: Board; ring?: [number, number][] };
type FlatShape = { at: readonly number[]; half: readonly [number, number]; h: number; yaw: number; ring?: readonly (readonly number[])[] };
/** The upright, low, wide shapes of a kit in its own frame. They follow from its program and the thing's params alone, so
 *  they are read once for each pair, not for every thing with every change of the world: reading the programs was 0.37 of
 *  the 0.5 s a world with 200 Souls spent on blocked ground before its card went (#10100). Freed with the def. */
const flatShapes = new WeakMap<object, Map<string, readonly FlatShape[]>>();
const FLAT_PARAMS = 512;   // the most params kept for one kit: past them it starts over
function flatShapesOf(args: unknown, params: Record<string, unknown>): readonly FlatShape[] {
  if (!args || typeof args !== 'object') return [];   // no program
  let of = flatShapes.get(args); if (!of) flatShapes.set(args, of = new Map());
  const key = JSON.stringify(params); let out = of.get(key);
  if (!out) { out = readFlatShapes(args, params); if (of.size >= FLAT_PARAMS) of.clear(); of.set(key, out); }
  return out;
}
function readFlatShapes(args: object, params: Record<string, unknown>): FlatShape[] {
  let shapes: KitShape[];
  try { shapes = expandKitProgram(args, params).shapes; } catch { return []; }
  const out: FlatShape[] = [];
  for (const sh of shapes) {
    if (!kitWhen(sh.when, params) || Math.abs(sh.pitch ?? 0) > 1e-6 || Math.abs(sh.roll ?? 0) > 1e-6) continue;
    if (sh.kind === 'extrude' && sh.polygon) {   // its `at` is under it, its outline about that; a hole is walked round on the same line, there and back, and stays open ground
      const k = sh.scale ?? [1, 1, 1], outer = sh.polygon, ring = (sh.holes ?? []).reduce((all, hole) => [...all, ...hole, hole[0], outer[0]], [...outer, outer[0]]).map(([x, z]) => [x * k[0], z * k[2]]), h = (sh.h ?? 0.2) * k[1];
      const half = [0, 1].map((i) => (Math.max(...ring.map((p) => p[i])) - Math.min(...ring.map((p) => p[i]))) / 2) as [number, number];
      if (h < 0.3 && Math.min(...half) >= 0.25) out.push({ at: [sh.at[0], sh.at[1] + h / 2, sh.at[2]], half, h, yaw: sh.yaw ?? 0, ring });
      continue;
    }
    const box = sh.kind === 'box' || sh.kind === 'rbox', h = box ? sh.size?.[1] ?? 1 : sh.kind === 'cyl' ? sh.h ?? 1 : NaN;
    const half: [number, number] = box ? [(sh.size?.[0] ?? 1) / 2, (sh.size?.[2] ?? 1) / 2] : [sh.r ?? 0.5, sh.r ?? 0.5];
    if (!(h < 0.3) || Math.min(half[0], half[1]) < 0.25) continue;
    out.push({ at: sh.at, half, h, yaw: sh.yaw ?? 0 });
  }
  return out;
}

const tint = new THREE.Color();
/** W2 sway: scattered plants bend in the wind (trees and bushes from the root, grasses and flowers flutter); rocks and
 *  cacti stay still. Their own vertex-colour material, so the wind never patches the rocks that share the scatter. */
const STILL_KINDS = new Set(['rock', 'boulder', 'cactus']), GRASS_KINDS = new Set(['grass', 'reed', 'fern', 'flower']);
const swayMats = new Map<string, THREE.Material>();
function swayOf(kind: string): { mode: 'crown' | 'grass'; mat: THREE.Material } | null {
  if (STILL_KINDS.has(kind)) return null;
  const mode = GRASS_KINDS.has(kind) ? 'grass' : 'crown';
  let mat = swayMats.get(mode); if (!mat) { mat = vertexMaterial().clone(); mat.name = `scatter plants ${mode}`; swayMats.set(mode, mat); }
  return { mode, mat };
}
function instance(group: THREE.Group, geo: THREE.BufferGeometry, mat: THREE.Material | THREE.Material[], pts: { x: number; y: number; z: number; s: number; yaw: number; tone: number; sink?: number }[], name: string, local?: THREE.Matrix4, windMode?: string) {
  if (!pts.length) return;
  const im = new THREE.InstancedMesh(geo, mat, pts.length), m = new THREE.Matrix4(), q = new THREE.Quaternion(), up = new THREE.Vector3(0, 1, 0);
  pts.forEach((p, i) => { q.setFromAxisAngle(up, p.yaw); m.compose(new THREE.Vector3(p.x, p.y - (p.sink ?? 0) * p.s, p.z), q, new THREE.Vector3(p.s, p.s, p.s)); if (local) m.multiply(local); im.setMatrixAt(i, m); tint.setRGB(0.85 + p.tone * 0.3, 0.88 + p.tone * 0.24, 0.85 + p.tone * 0.25); im.setColorAt(i, tint); });
  im.instanceMatrix.needsUpdate = true; if (im.instanceColor) im.instanceColor.needsUpdate = true;
  im.castShadow = true; im.receiveShadow = true; im.name = name; im.computeBoundingSphere(); scatterSight(im);
  if (windMode) im.userData.edenWindMode = windMode;
  group.add(im);
}

/** Instance an arbitrary def's mesh half (palette entry with `def`): each Mesh in its object becomes one InstancedMesh. */
function instanceDef(group: THREE.Group, ctx: MeshCtx, ref: string, pts: { x: number; y: number; z: number; s: number; yaw: number; tone: number }[]): boolean {
  const def = ctx.model.resolvedDef(ref); if (!def) return false;
  const b = meshFor(def); if (!b || b.world) return false;
  const fake = { id: `${ctx.entity.id}:${ref}`, def: def.ref, in: { parent: 'world' }, by: 'viewer', born: 0, v: 1 } as Entity;
  const obj = b.build({ ...ctx, def, entity: fake, params: {}, args: def.make.kind === 'gen' ? ((def.make.args ?? {}) as Record<string, unknown>) : {}, baked: ctx.model.bake(def, {}, 0), tint: (_k, f) => f });
  if (!obj) return false;
  obj.updateMatrixWorld(true);
  obj.traverse((o) => { const mesh = o as THREE.Mesh; if (mesh.isMesh && !(mesh as unknown as THREE.InstancedMesh).isInstancedMesh) instance(group, mesh.geometry, mesh.material, pts, `scatter:${ref}`, mesh.matrixWorld.clone(), mesh.userData.edenWindMode); });
  return true;
}

/** How tall a species stands at scale 1. */
function heightOf(kind: string): number { const g = speciesGeometry(kind); if (!g.boundingBox) g.computeBoundingBox(); return g.boundingBox!.max.y; }
function ground(ctx: MeshCtx) { return (x: number, z: number) => ctx.model.terrain.sample(x, z); }

/** #11851: what each wood was dealt. An edit that lays ground over a wood (`makeRoom`) takes the plants it covers and moves no
 *  other: a new deal would, as it fills up the places it lost. `cut`: its next picture is drawn from `pts`, not from a new
 *  deal, as long as the wood's own words and the ground under its plants are the same. */
type Deal = { of: string; pts: ScatterPoint[]; y: number[]; cut: boolean };
const deals = new WeakMap<WorldModel, Map<string, Deal>>();
function dealOf(ctx: MeshCtx, area: [number, number][], g: (x: number, z: number) => number): Deal {
  const e = ctx.entity; let all = deals.get(ctx.model); if (!all) deals.set(ctx.model, all = new Map());
  const of = JSON.stringify([e.def, area, ctx.params, e.seed ?? null]), had = all.get(e.id);
  if (had?.cut && had.of === of && had.pts.every((p, i) => g(p.x, p.z) === had.y[i])) return had;
  const pts = scatter2Points(area, ctx.params, e.seed ?? hashSeed(e.id), queryOf(ctx.model), blockedBy(ctx.model, e)), deal = { of, pts, y: pts.map((p) => g(p.x, p.z)), cut: false };
  all.set(e.id, deal); return deal;
}
const FLOOR_HALF = 1;   // m: a flat shape at least this far to each side of its middle is a floor, not a mat or a basket
/** Whether a thing lies on the ground as a path, an area, a building or a floor does. A small thing set down is none: whoever puts
 *  a basket beside a trunk does not fell the tree. */
function laysGround(model: WorldModel, e: Entity): boolean {
  if (e.in.parent !== 'world') return false;
  if (e.shape) return true;
  const d = model.resolvedDef(e.def); if (!d || d.make.kind !== 'gen') return false;
  return d.make.gen === 'building/1' || d.make.gen === 'kit/2' && groundShapes(model, e, d.make.args).some((o) => !o.low && Math.min(o.half[0], o.half[1]) >= FLOOR_HALF);
}
/** The woods that lose plants to `things`, as they lie in the model now: each is to be drawn again. */
export function makeRoom(model: WorldModel, things: readonly Entity[]): Entity[] {
  const all = deals.get(model), out: Entity[] = [], cells: BlockCells = new Map(); if (!all?.size) return out;
  model.readPass(() => { for (const e of things) if (laysGround(model, e)) addBlocks(model, e, 0.6, cells); });
  if (cells.size) for (const [id, deal] of all) {
    const e = model.get(id); if (!e) { all.delete(id); continue; }
    const under = blockTest(cells, BLOCK_CELL, id), stays = deal.pts.map((p) => !under(p.x, p.z)); if (stays.every(Boolean)) continue;
    all.set(id, { of: deal.of, pts: deal.pts.filter((_, i) => stays[i]), y: deal.y.filter((_, i) => stays[i]), cut: true }); out.push(e);
  }
  return out;
}

registerMesh({
  gen: 'scatter/2', world: true,
  build(ctx) {
    const e = ctx.entity; if (!e.shape || !('area' in e.shape)) return null;
    const pal = paletteOf(ctx.params);
    const group = new THREE.Group(); group.name = `scatter ${e.name ?? e.id}`;
    const g = ground(ctx), { pts } = dealOf(ctx, e.shape.area as [number, number][], g), boards = underBoards(ctx.model, e), tall = pal.map((q) => q.def ? 0 : heightOf(q.kind ?? 'oak')), byK = new Map<number, { x: number; y: number; z: number; s: number; yaw: number; tone: number; sink?: number }[]>();
    for (const p of pts) { const l = byK.get(p.k) ?? []; const kind = pal[p.k].kind; const y = g(p.x, p.z); if (boards(p.x, y, p.z, tall[p.k] * p.s)) continue; l.push({ x: p.x, y, z: p.z, s: p.s, yaw: p.yaw, tone: p.tone, sink: pal[p.k].def ? 0 : kind === 'rock' || kind === 'boulder' ? 0.15 : 0.05 }); byK.set(p.k, l); }
    for (const [k, list] of byK) {
      const entry = pal[k];
      if (entry.def && instanceDef(group, ctx, entry.def, list)) continue;
      const sway = swayOf(entry.kind ?? 'oak');
      instance(group, speciesGeometry(entry.kind ?? 'oak'), sway?.mat ?? vertexMaterial(), list, `scatter:${entry.kind ?? 'oak'}`, undefined, sway?.mode);
    }
    group.userData.points = pts.length;
    return group.children.length ? group : null;
  },
});

registerMesh({
  gen: 'orchard/1', world: true,
  build(ctx) {
    const e = ctx.entity; if (!e.shape || !('area' in e.shape)) return null;
    const pts = orchardPoints(e.shape.area as [number, number][], num(ctx.params.spacing, 5), e.seed ?? 0), g = ground(ctx), h = num(ctx.params.height, 4.5) / 4.2;
    const group = new THREE.Group(); group.name = `orchard ${e.name ?? e.id}`;
    instance(group, speciesGeometry(String(ctx.params.species ?? 'apple')), swayOf(String(ctx.params.species ?? 'apple'))?.mat ?? vertexMaterial(), pts.map((p, i) => ({ x: p.x, y: g(p.x, p.z), z: p.z, s: p.s * h, yaw: i * 2.39, tone: (i * 0.618) % 1, sink: 0.05 })), 'orchard-trees', undefined, swayOf(String(ctx.params.species ?? 'apple'))?.mode);
    return group;
  },
});
function hashSeed(s: string) { let h = 0; for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) | 0; return (h >>> 0) % 100000; }
