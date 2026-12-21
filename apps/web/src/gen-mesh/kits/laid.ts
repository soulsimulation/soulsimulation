// #9293: what a thing holds laid out on it (`looks.shape.laid`, docs/soul-actions/entry-format.md): each record of one of its
// list fields stands in a cell of a grid and looks as its value says, so a game's pieces stand where the world has them.
// The world's list is the only source: the page keeps what it was last given, to slide what went from one cell to another,
// and nothing here knows a game. Fed by creator-kinds.ts, drawn by the sign mesh (sign.mesh.ts), which may build the
// same thing again at any time (its state changed too), so what is under way is kept here by the thing, not in a build.
import * as THREE from 'three';
import { kitArgs } from '@souls/generators';
import { buildKit } from '../kit.mesh.ts';
import type { MeshCtx } from '../registry.ts';

type V3 = [number, number, number];
/** An entry's `laid` as the page draws it, metres. `values`: a record's `look` number to the shapes it is drawn with. */
export type Laid = { columns: number; first: V3; column: V3; row: V3; values: Record<string, { shapes: unknown[]; tint: string; yaw?: number }> };
/** A record: the cell it is in and what is there. */
export type LaidRow = { cell: number; value: number };
/** One thing laid: in `cell`, since `at` on its way there `from` another; `gone`: taken, and drawn until then. */
type Piece = LaidRow & { from?: number; at: number; gone?: number };

/** How long a piece takes from cell to cell, ms, and how high it is lifted on the way, m. */
export const SLIDE_MS = 700, LIFT = 0.05;
/** More than this many at once is no move but another board (set out, cleared, a page that was away): drawn as it is. */
const MOVES = 2;

/** Where the middle of a cell is. */
export const cellAt = (l: Pick<Laid, 'columns' | 'first' | 'column' | 'row'>, cell: number): V3 => {
  const c = cell % l.columns, r = Math.floor(cell / l.columns);
  return [0, 1, 2].map((i) => l.first[i] + c * l.column[i] + r * l.row[i]) as V3;
};

/** The pieces after the world's list became `rows` at `now`: one whose value stands in a new cell and is gone from an old
 *  one went there; one whose cell another took stays until that one is there. `was` null: seen for the first time. */
export function laidAfter(was: readonly Piece[] | null, rows: readonly LaidRow[], now: number): Piece[] {
  const plain = rows.map((r) => ({ ...r, at: 0 }));
  if (!was || !rows.length) return plain;
  const live = was.filter((p) => p.gone === undefined), stays = (p: Piece) => rows.some((r) => r.cell === p.cell && r.value === p.value);
  const left = live.filter((p) => !stays(p)), come = rows.filter((r) => !live.some((p) => p.cell === r.cell && p.value === r.value));
  if (come.length > MOVES) return plain;
  const out: Piece[] = [...live.filter(stays), ...was.filter((p) => p.gone !== undefined && p.gone > now)];
  for (const r of come) {
    const i = left.findIndex((p) => p.value === r.value);
    out.push(i < 0 ? { ...r, at: 0 } : { ...r, from: left.splice(i, 1)[0].cell, at: now });
  }
  const moving = out.some((p) => p.from !== undefined && p.at === now);
  if (moving) for (const p of left) out.push({ ...p, from: undefined, gone: now + SLIDE_MS });
  return out;
}

/** Where a piece is drawn at `now`, or null: taken and gone. */
export function pieceAt(l: Laid, p: Piece, now: number): V3 | null {
  if (p.gone !== undefined && now >= p.gone) return null;
  const to = cellAt(l, p.cell), k = p.from === undefined ? 1 : Math.min(1, Math.max(0, (now - p.at) / SLIDE_MS));
  if (k >= 1) return to;
  const from = cellAt(l, p.from!), e = k * k * (3 - 2 * k);
  return [from[0] + (to[0] - from[0]) * e, from[1] + (to[1] - from[1]) * e + Math.sin(Math.PI * k) * LIFT, from[2] + (to[2] - from[2]) * e];
}

type View = { redraw(): void; dispose(): void };
const held = new Map<string, Piece[]>(), views = new Map<string, View>();
const clock = () => (globalThis as any).__frameMs ?? performance.now();
const same = (a: readonly Piece[], b: readonly LaidRow[]) => { const live = a.filter((p) => p.gone === undefined); return live.length === b.length && b.every((r) => live.some((p) => p.cell === r.cell && p.value === r.value)); };

/** What `entity` holds now; the same list again changes nothing. */
export function showLaid(entity: string, rows: readonly LaidRow[], now = clock()): void {
  const filter = (globalThis as any).__boardFeed;
  if (filter && filter(entity, rows, (t: number)=>showLaid(entity, rows, t))) return;
  const was = held.get(entity) ?? null;
  if (was && same(was, rows)) return;
  held.set(entity, laidAfter(was, rows, now));
  views.get(entity)?.redraw();
}
/** The thing is no longer in the page's world. */
export function forgetLaid(entity: string): void { held.delete(entity); views.get(entity)?.dispose(); views.delete(entity); }
/** For checks: what is held for a thing. */
export const laidHeld = (entity: string): readonly LaidRow[] => (held.get(entity) ?? []).filter((p) => p.gone === undefined).map(({ cell, value }) => ({ cell, value }));

/** The group of `entity`'s pieces, kept as the world has them while it is drawn. `live` false (a preview, a recorded
 *  capture): as they are now, once. */
export function laidGroup(entity: string, l: Laid, ctx: Pick<MeshCtx, 'materials' | 'tint'>, live = true): THREE.Group {
  const root = new THREE.Group(), made = new Map<string, THREE.Object3D | null>(), drawn = new Map<Piece, THREE.Object3D>();
  root.name = 'laid';
  if (live && typeof window !== 'undefined') (window as any).__boardView = () => ({
    live: !!root.parent, moving: !!root.userData.renderDynamic,
    rows: root.children.map((o)=>[o.userData.cell,o.userData.value,...o.position.toArray()])
  });
  const model = (value: number): THREE.Object3D | null => {
    const key = String(value);
    if (!made.has(key)) {
      const v = l.values[key], shapes = v?.shapes.map((s) => ({ ...(s as object), tint: v.tint })), args = shapes ? kitArgs.safeParse({ shapes }) : null;
      made.set(key, args?.success ? buildKit(args.data, ctx) : null);
    }
    return made.get(key)!;
  };
  let frame = 0;
  const draw = () => {
    frame = 0;
    const now = clock(), pieces = held.get(entity) ?? [];
    let moving = false;
    for (const [p, o] of drawn) if (!pieces.includes(p)) { root.remove(o); drawn.delete(p); }
    for (const p of pieces) {
      const at = pieceAt(l, p, now);
      let o = drawn.get(p);
      if (!at) { if (o) { root.remove(o); drawn.delete(p); } continue; }
      if (!o) { const m = model(p.value); if (!m) continue; o = m.clone(); o.rotation.y = l.values[p.value].yaw ?? 0; o.userData.cell = p.cell; o.userData.value = p.value; drawn.set(p, o); root.add(o); }
      // the layer stops looking at a thing that stands still (WorldEntityLayer `freeze`), so what moves on it is placed here
      o.position.set(...at); o.updateMatrix(); o.updateMatrixWorld(true);
      moving ||= p.gone !== undefined || (p.from !== undefined && now < p.at + SLIDE_MS);
    }
    if (moving && live) root.userData.renderDynamic = true; else delete root.userData.renderDynamic; // merged with what stands still only when it does
    if (moving && live && typeof requestAnimationFrame === 'function') frame = requestAnimationFrame(draw);
  };
  if (live) {
    views.get(entity)?.dispose();
    views.set(entity, { redraw: () => { if (!frame) draw(); }, dispose: () => {
      if (frame) cancelAnimationFrame(frame);
      frame = 0;
      root.clear();
      for (const m of made.values()) m?.traverse((o) => (o as THREE.Mesh).geometry?.dispose()); // every piece of a value shares its geometry
    } });
  }
  draw();
  return root;
}
