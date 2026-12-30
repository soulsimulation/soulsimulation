// #9293: what a thing holds laid out on it (`looks.shape.laid`, docs/soul-actions/entry-format.md): each record of one of its
// list fields stands in a cell of a grid and looks as its value says, so a game's pieces stand where the world has them.
// The world's list is the only source: the page keeps what it was last given, to slide what went from one cell to another,
// and nothing here knows a game. Fed by creator-kinds.ts, drawn by the sign mesh (sign.mesh.ts), which may build the
// same thing again at any time (its state changed too), so what is under way is kept here by the thing, not in a build.
type V3 = [number, number, number];
/** An entry's `laid` as the page draws it, metres. `values`: a record's `look` number to the shapes it is drawn with. */
export type Laid = { columns: number; first: V3; column: V3; row: V3; values: Record<string, { shapes: unknown[]; tint: string; yaw?: number }> };
/** A record: the cell it is in and what is there. */
export type LaidRow = { cell: number; value: number };
/** One thing laid: in `cell`, since `at` on its way there `from` another; `gone`: taken, and drawn until then. */
export type Piece = LaidRow & { from?: number; at: number; gone?: number };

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
/** #12209: while one looks back, what lay there at that moment: this comes before today's, which is kept beside it. */
let then = new Map<string, Piece[]>();
const clock = () => performance.now();
const same = (a: readonly Piece[], b: readonly LaidRow[]) => { const live = a.filter((p) => p.gone === undefined); return live.length === b.length && b.every((r) => live.some((p) => p.cell === r.cell && p.value === r.value)); };

/** What `entity` holds now; the same list again changes nothing. */
export function showLaid(entity: string, rows: readonly LaidRow[], now = clock()): void {
  const was = held.get(entity) ?? null;
  if (was && same(was, rows)) return;
  held.set(entity, laidAfter(was, rows, now));
  if (!then.has(entity)) views.get(entity)?.redraw();
}
/** #12209: what lay on each thing at the moment looked back to; none: the present. From one moment to the next a piece goes its
 *  way as it does in the present. */
export function laidThen(rows: ReadonlyMap<string, readonly LaidRow[]> = new Map(), now = clock()): void {
  const was = then;
  then = new Map([...rows].map(([entity, r]) => { const p = was.get(entity); return [entity, p && same(p, r) ? p : laidAfter(p ?? null, r, now)]; }));
  for (const entity of new Set([...was.keys(), ...then.keys()])) if (was.get(entity) !== then.get(entity)) views.get(entity)?.redraw();
}
/** The thing is no longer in the page's world. */
export function forgetLaid(entity: string): void { held.delete(entity); views.get(entity)?.dispose(); views.delete(entity); }
/** The page left the world: nothing of then is kept for the next one. */
export function forgetLaidThen(): void { then = new Map(); }
/** For checks: what is held for a thing. */
export const laidHeld = (entity: string): readonly LaidRow[] => (held.get(entity) ?? []).filter((p) => p.gone === undefined).map(({ cell, value }) => ({ cell, value }));

/** Keep the last list across mesh rebuilds. Replace only the drawing that observes it. */
export const piecesOf = (entity: string): readonly Piece[] => then.get(entity) ?? held.get(entity) ?? [];
export function watchLaid(entity: string, view: View): void {
  views.get(entity)?.dispose();
  views.set(entity, view);
}
