// What a thing gives off: steam from a spout, smoke from a chimney, sparks from a forge, drops from an eave. A creator says
// it in the kind's record (`looks.gives_off`), a list of rows beside `looks.table`, for a thing drawn from shapes and for one
// with a model of its own alike:
//
//   { "like": "steam", "from": [180, 240, 0], "field": "heat", "range": [80000, 100000], "to": [0, 1000] }
//
//   like       steam, smoke, sparks or drops: how one of them looks, and what every value left out is
//   from       the spot on the thing, mm (x, y up, z; the record's own frame, as `looks.shape` and `looks.lights`), at most 3 m
//              outside its `geometry.bounds_mm`
//   over       [x, z] mm: it comes off a patch this large around the spot, a bath's water or an eave's edge, not a point
//   part       a part (its role) the spot moves with
//   amount     permille, always the same; or, as in `looks.table`, `field` with `at`, or with `range` and `to`
//   color      #rrggbb, by day; glow: permille of a light of its own, so 0 is as dark as the night
//   size_mm    how large one is as it leaves; spread_mm: how far they wander apart; lasts_ms: how long one is seen
//   rise_mm_s  up, or below 0 down. Drops and sparks fall as things do; with a speed given they keep it (petals, bubbles)
//   out_mm_s   [x, y, z]: thrown this way at first, soon slowed for steam and smoke
//
// Plain functions, whole numbers in and out: the page draws the answer (apps/web/src/fx/given-off.ts).

import { checkTable, looks, NAME, type LookRow, type Value } from './looks.ts';

export const LIKES = Object.freeze(['steam', 'smoke', 'sparks', 'drops'] as const);
export type Like = (typeof LIKES)[number];
export const MAX_GIVES_OFF = 8;
/** How far outside its thing's own size a spot may be, and how far one of them may go under its own speed, mm: a creator's smoke stays
 *  about the thing it comes from. */
export const NEAR_MM = 3000, FAR_MM = 60_000;
export type GivesOffRow = {
  like: Like; from: [number, number, number]; over?: [number, number]; part?: string;
  amount?: number; field?: string; at?: Record<string, number>; range?: [number, number]; to?: [number, number];
  color?: string; glow?: number; size_mm?: number; spread_mm?: number; rise_mm_s?: number; out_mm_s?: [number, number, number]; lasts_ms?: number;
};
/** One row as it is drawn, every value there; `amount` in permille for the state asked, `falls`: by its own weight. */
export type GivenOff = Required<Omit<GivesOffRow, 'part' | 'field' | 'at' | 'range' | 'to'>> & { part?: string; falls: boolean };

const V0: [number, number, number] = [0, 0, 0];
const START: Record<Like, Omit<GivenOff, 'like' | 'from' | 'over' | 'amount' | 'part'>> = {
  steam: { color: '#eef2f7', glow: 0, size_mm: 70, spread_mm: 130, rise_mm_s: 260, out_mm_s: V0, lasts_ms: 2400, falls: false },
  smoke: { color: '#bdbdba', glow: 0, size_mm: 350, spread_mm: 700, rise_mm_s: 420, out_mm_s: V0, lasts_ms: 10000, falls: false },
  sparks: { color: '#ffa640', glow: 1000, size_mm: 22, spread_mm: 300, rise_mm_s: 0, out_mm_s: [0, 1800, 0], lasts_ms: 1100, falls: true },
  drops: { color: '#cfe0ec', glow: 0, size_mm: 12, spread_mm: 10, rise_mm_s: 0, out_mm_s: V0, lasts_ms: 1200, falls: true },
};
const KEYS = ['like', 'from', 'over', 'part', 'amount', 'field', 'at', 'range', 'to', 'color', 'glow', 'size_mm', 'spread_mm', 'rise_mm_s', 'out_mm_s', 'lasts_ms'];
const isObj = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null && !Array.isArray(v);
const whole = (v: unknown, lo: number, hi: number) => typeof v === 'number' && Number.isSafeInteger(v) && v >= lo && v <= hi;
const list = (v: unknown, n: number, lo: number, hi: number) => Array.isArray(v) && v.length === n && v.every((x) => whole(x, lo, hi));
type StateFields = Parameters<typeof checkTable>[1];
/** Whether a spot, with the patch around it, is too far outside a thing of this size (it stands on y 0, its middle over x 0, z 0). */
function outside([x, y, z]: number[], over: unknown, [w, h, d]: number[]): boolean {
  const [ox, oz] = list(over, 2, 0, 50_000) ? (over as number[]) : [0, 0];
  return Math.abs(x) + ox / 2 > w / 2 + NEAR_MM || Math.abs(z) + oz / 2 > d / 2 + NEAR_MM || y < -NEAR_MM || y > h + NEAR_MM;
}
/** How far one goes by the speeds and the time of its row, mm; what is thrown out of steam and smoke is soon slowed, and a fall is not counted. */
function goes(r: GivesOffRow): number {
  const s = START[r.like], secs = (r.lasts_ms ?? s.lasts_ms) / 1000, out = Math.hypot(...(r.out_mm_s ?? s.out_mm_s));
  return Math.abs(r.rise_mm_s ?? s.rise_mm_s) * secs + out * (s.falls ? secs : Math.min(secs, 1 / 3));
}

/** Everything wrong with one row, as readable lines (none: it is drawn). `fields`: the kind's state fields, `bounds` its size, when known. */
export function checkRow(r: unknown, p: string, fields?: StateFields, bounds?: unknown): string[] {
  if (!isObj(r)) return [`${p}: a row is an object`];
  const errs: string[] = [], bad = (k: string, what: string) => { errs.push(`${p}.${k}: ${what}`); };
  for (const k of Object.keys(r)) if (!KEYS.includes(k)) bad(k, `not a word of gives_off; it has ${KEYS.join(', ')}`);
  if (!LIKES.includes(r.like as Like)) bad('like', `one of ${LIKES.join(', ')}`);
  if (!list(r.from, 3, -1e6, 1e6)) bad('from', 'the spot on the thing, [x, y, z] in whole mm');
  else if (list(bounds, 3, 0, 1e9) && outside(r.from as number[], r.over, bounds as number[])) bad('from', `at most ${NEAR_MM} mm outside the thing's own size, with what it comes off ("over")`);
  if (r.over !== undefined && !list(r.over, 2, 0, 50_000)) bad('over', '[x, z] in whole mm, 0 to 50000 each');
  if (r.part !== undefined && (typeof r.part !== 'string' || !NAME.test(r.part))) bad('part', 'the role of a part');
  if (r.color !== undefined && (typeof r.color !== 'string' || !/^#[0-9a-fA-F]{6}$/.test(r.color))) bad('color', 'a colour #rrggbb');
  if (r.out_mm_s !== undefined && !list(r.out_mm_s, 3, -20_000, 20_000)) bad('out_mm_s', '[x, y, z] in whole mm a second, 20000 at most each way');
  for (const [k, lo, hi] of [['amount', 0, 1000], ['glow', 0, 1000], ['size_mm', 1, 5000], ['spread_mm', 0, 20_000], ['rise_mm_s', -20_000, 20_000], ['lasts_ms', 100, 30_000]] as const)
    if (r[k] !== undefined && !whole(r[k], lo, hi)) bad(k, `a whole number, ${lo} to ${hi}`);
  if (!errs.length && goes(r as GivesOffRow) > FAR_MM) bad('lasts_ms', `one would go ${Math.round(goes(r as GivesOffRow) / 1000)} m, ${FAR_MM / 1000} at most: a shorter time, or less rise_mm_s or out_mm_s`);
  if (r.field === undefined) { for (const k of ['at', 'range', 'to']) if (r[k] !== undefined) bad(k, 'only with a field'); }
  else {
    if (r.amount !== undefined) bad('amount', 'always the same, or by a field, not both');
    errs.push(...checkTable([asTable(r as GivesOffRow, 'x')], fields).map((e) => e.replace('looks.table.0', p)));
  }
  return errs;
}
/** Everything wrong with a kind's `looks.gives_off`. */
export function checkGivesOff(rows: unknown, fields?: StateFields, bounds?: unknown): string[] {
  if (!Array.isArray(rows)) return ['looks.gives_off is a list of rows'];
  return [...(rows.length > MAX_GIVES_OFF ? [`looks.gives_off has more than ${MAX_GIVES_OFF} rows`] : []), ...rows.flatMap((r, i) => checkRow(r, `looks.gives_off.${i}`, fields, bounds))];
}
/** The rows that can be drawn, at most as many as a thing has: one that can't be leaves the others and the thing as they are. */
export const drawable = (rows: unknown, bounds?: unknown): GivesOffRow[] => (Array.isArray(rows) ? rows.filter((r) => !checkRow(r, '', undefined, bounds).length).slice(0, MAX_GIVES_OFF) : []);

const asTable = (r: GivesOffRow, part: string): LookRow => ({ part, do: 'steam', field: r.field!, ...(r.at ? { at: r.at } : {}), ...(r.range ? { range: r.range } : {}), ...(r.to ? { to: r.to } : {}) });

/** Steam and smoke off a patch come in puffs as large as the patch makes them: small ones over a bath look like bubbles. */
const startSize = (r: GivesOffRow, one: number) => (r.over && (r.like === 'steam' || r.like === 'smoke') ? Math.max(one, Math.min(600, Math.round(Math.max(...r.over) / 5))) : one);

/** What each row gives in a state, in the rows' order; `now_us` and `fields` as in `looks`, for a field that changes with time. */
export function givesOff(rows: readonly GivesOffRow[], input: { state: Record<string, Value>; now_us?: number | bigint; fields?: Record<string, { min?: number | bigint; max?: number | bigint }> }): GivenOff[] {
  const placed = looks({ ...input, table: rows.flatMap((r, i) => (r.field === undefined ? [] : [asTable(r, String(i))])) });
  return rows.map((r, i) => {
    const s = START[r.like], amount = r.field === undefined ? r.amount ?? 1000 : placed[String(i)]?.steam_permille ?? 0;
    return { like: r.like, from: r.from, over: r.over ?? [0, 0], ...(r.part !== undefined ? { part: r.part } : {}), amount: Math.max(0, Math.min(1000, amount)),
      color: r.color ?? s.color, glow: r.glow ?? s.glow, size_mm: r.size_mm ?? startSize(r, s.size_mm), spread_mm: r.spread_mm ?? s.spread_mm, rise_mm_s: r.rise_mm_s ?? s.rise_mm_s,
      out_mm_s: r.out_mm_s ?? s.out_mm_s, lasts_ms: r.lasts_ms ?? s.lasts_ms, falls: s.falls && r.rise_mm_s === undefined };
  });
}
