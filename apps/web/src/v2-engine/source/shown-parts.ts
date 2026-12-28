// #11679: a library thing shows its state. The library's own definition of a fridge was made before things had a state: none
// of its shapes has a name, so nothing in it opens, turns, fills or goes. The kind's entry (content/kinds) has the same
// shapes with the names of the parts that change, and the table that says how each value of the state looks. The library's
// definition stays as it is (its params, tags, components, name), and gets those: `partsOf` finds them while the page is
// built (vite.config.ts `kindBounds`), `shownBy` lays them on the definition where the page asks the library for it.
//
// Only where the thing at rest looks as it did: every shape of the library's has its own among the entry's, and what the
// entry has more is a part its table names (the water in a sink).
import { turningParts } from '../seat-turns.ts';

type Json = Record<string, unknown>;
type Def = { form: string; make: { kind: string; gen?: string; args?: unknown }; palette?: Record<string, string>; params?: Record<string, unknown>; state?: Record<string, unknown>; components?: unknown };
/** What a library definition gets from its kind's entry. `parts`: by the shape's number, the part's name, the point it turns
 *  about and when it is drawn ('': always). `more`: shapes only the entry has. `rows`: the looks table's. `state`: the fields they read. */
export type ShownParts = { parts: Record<number, { role?: string; pivot?: number[]; when?: string }>; more: Json[]; rows: Json[]; state: Record<string, Json>; palette?: Record<string, string> };

const obj = (v: unknown): Json | null => (v && typeof v === 'object' && !Array.isArray(v) ? v as Json : null);
const LENGTH = new Set(['at', 'size', 'r', 'r2', 'h', 'round', 'profile', 'path', 'polygon', 'p', 'pivot', 'width', 'height', 'depth', 'holes', 'top', 'w']);
const ANGLE = new Set(['roll', 'arc', 'yaw', 'pitch']);
/** An entry's whole numbers (mm, millidegrees, permille) as the library writes them (metres, radians, fractions). */
function inMetres(v: unknown, key = ''): unknown {
  if (Array.isArray(v)) return v.map((x) => inMetres(x, key));
  if (obj(v)) return Object.fromEntries(Object.entries(v as Json).map(([k, x]) => [k, inMetres(x, k)]));
  if (typeof v !== 'number') return v;
  return LENGTH.has(key) || key === 'scale' || key === 'glow' ? v / 1000 : ANGLE.has(key) ? (v * Math.PI) / 180_000 : v;
}
/** What of a shape says where it is and how large: not its name, its colour, nor when it is drawn. */
const APART = new Set(['role', 'pivot', 'when', 'tint', 'color', 'glow', 'segments', 'round']);
const near = (a: unknown, b: unknown): boolean => typeof a === 'number' && typeof b === 'number' ? Math.abs(a - b) < 0.0016
  : Array.isArray(a) && Array.isArray(b) ? a.length === b.length && a.every((x, i) => near(x, b[i])) : a === b;
const alike = (a: Json, b: Json) => { const keys = new Set([...Object.keys(a), ...Object.keys(b)].filter((k) => !APART.has(k)));
  return [...keys].every((k) => near(a[k] ?? (ANGLE.has(k) ? 0 : undefined), b[k] ?? (ANGLE.has(k) ? 0 : undefined))); };

/** The rows of an entry's table that change how the thing looks, as this page may show them: not a sound, not one of a field
 *  kept to some, not one that turns a part its riders' seats turn (seat-turns.ts), and only of fields the page is told. */
function rowsOf(entry: Json): Json[] {
  const state = obj(entry.state) ?? {}, table = obj(entry.looks)?.table, ring = turningParts(entry as Parameters<typeof turningParts>[0]);
  return (Array.isArray(table) ? table : []).flatMap((r) => { const row = obj(r), f = obj(state[String(row?.field)]);
    if (!row || !row.do && !row.at || row.do === 'sound' || row.sound !== undefined || !f || !['bool', 'int', 'enum'].includes(String(f.type)) || typeof f.n !== 'number') return [];
    if (obj(f.audience) && obj(f.audience)!.rule !== 'everyone') return [];
    return row.do === 'rotate' && ring?.parts.has(String(row.part)) ? [] : [row]; });
}
const RUNS = ['on', 'lit', 'playing', 'running'];
const named = (rows: Json[]) => new Set(rows.flatMap((r) => [r.part, ...(r.do === 'pick' ? Object.values(obj(r.at) ?? {}) : [])]).filter((x): x is string => typeof x === 'string'));
export type Why = 'nothing changes' | 'drawn by its entry' | 'not made of shapes' | 'has a table' | 'shows it already' | 'looks different at rest';

/** What `def` gets from `entry`, or why it gets nothing. */
export function partsOf(def: Def, entry: Json): ShownParts | Why {
  const rows = rowsOf(entry), shape = obj(obj(entry.looks)?.shape), theirs = Array.isArray(shape?.shapes) ? shape.shapes as Json[] : [];
  if (!rows.length || !theirs.length) return 'nothing changes';
  const args = obj(def.make.args) ?? {}, ours = Array.isArray(args.shapes) ? args.shapes as Json[] : null;
  if (args.looks_table) return 'has a table';
  if (def.form === 'point' && (def.make.kind === 'parts' || def.make.kind === 'none')) return 'drawn by its entry'; // (stream-scene.ts NO_DRAWING)
  if (def.form !== 'point' || def.make.kind !== 'gen' || def.make.gen !== 'kit/2' || !ours) return 'not made of shapes';
  const names = named(rows), comps = obj(def.components), has = (k: string) => Object.hasOwn(def.state ?? {}, k);
  // as world-state.ts `drawnState` hands a thing's state to it: a field by its own name, and whether it runs by any name for that
  const knows = rows.some((r) => has(String(r.field)) || (RUNS.includes(String(r.field)) || r.field === 'level' || (obj(obj(entry.state)?.[String(r.field)])?.values as unknown[] | undefined)?.includes('off')) && RUNS.some(has));
  // a gate's door, a candle's flame, a screen's lit face: the library's own definition has the part and the state it goes by
  if (knows && (comps?.light || comps?.lights || ours.some((s) => names.has(String(s.role)) || String(s.when ?? '').includes('@')))) return 'shows it already';
  const left = theirs.map((s) => inMetres(s) as Json), parts: ShownParts['parts'] = {};
  for (const [i, s] of ours.entries()) {
    // of several the same (a cushion on a cushion), one with a name is this one's
    const same = left.filter((x) => alike(s, x)), its = same.find((x) => names.has(String(x.role))) ?? same[0];
    if (!its) return 'looks different at rest';
    left.splice(left.indexOf(its), 1);
    const role = names.has(String(its.role)) ? String(its.role) : undefined, when = typeof its.when === 'string' && its.when.includes('@') ? its.when
      // a part the table shows and hides goes by it alone, not by a state only the library's definition has (`@playing` for a tap that is `flowing`)
      : role && String(s.when ?? '').startsWith('@') && rows.some((r) => r.do === 'show' && r.part === role) ? '' : undefined;
    if (role || when !== undefined) parts[i] = { ...(role ? { role, ...(Array.isArray(its.pivot) ? { pivot: its.pivot as number[] } : {}) } : {}), ...(when !== undefined ? { when } : {}) };
  }
  // what the entry has more is a part its table names; where the thing shows a picture, one would lie over it
  if (left.some((s) => !names.has(String(s.role))) || left.length && comps?.display) return 'looks different at rest';
  // a colour the library's definition has under the same name goes with it (a table painted red has a red drawer); another
  // name's colour comes along, and one that is another colour here is written on its shape
  const colours = obj(shape!.palette) ?? {}, palette: Record<string, string> = {};
  const ofOurs = (k: string) => def.palette?.[k] ?? obj(def.params?.[k])?.default;
  const more = left.map((s) => { const k = s.tint, c = typeof k === 'string' ? colours[k] : undefined; if (typeof k !== 'string' || typeof c !== 'string' || s.color !== undefined) return s;
    const o = ofOurs(k); if (typeof o === 'string' && o.toLowerCase() === c.toLowerCase()) return s;
    if (o === undefined) { palette[k] = c; return s; }
    const { tint: _t, ...rest } = s; return { ...rest, color: c }; });
  const fields = new Set([...rows.map((r) => String(r.field)), ...[...Object.values(parts), ...more].flatMap((s) => typeof s.when === 'string' ? [...s.when.matchAll(/@([a-z][a-z0-9_]*)/gi)].map((m) => m[1]) : [])]);
  const state = Object.fromEntries([...fields].flatMap((k) => { const f = obj(obj(entry.state)?.[k]); if (!f) return [];
    return [[k, f.type === 'bool' ? { type: 'bool', default: f.default ?? false } : f.type === 'enum' ? { type: 'enum', values: f.values, default: f.default } : { type: 'number', default: f.default ?? 0, ...(typeof f.min === 'number' ? { min: f.min } : {}), ...(typeof f.max === 'number' ? { max: f.max } : {}) }]]; }));
  return { parts, more, rows, state, ...(Object.keys(palette).length ? { palette } : {}) };
}

/** A library definition with its kind's parts laid on it: the same thing under the same name, whose state shows. */
export function shownBy<D extends Def>(def: D, p: ShownParts): D {
  const args = def.make.args as { shapes: Json[] } & Json;
  return { ...def, make: { ...def.make, args: { ...args, shapes: [...args.shapes.map((s, i) => { if (!p.parts[i]) return s; const { when, ...its } = { ...s, ...p.parts[i] }; return when ? { ...its, when } : its; }), ...p.more], looks_table: p.rows } },
    ...(p.palette ? { palette: { ...p.palette, ...def.palette } } : {}), state: { ...def.state, ...p.state } };
}
