// What stands in the way along a line (#11141, `sim::borders`: a hedge, a fence, a wall), as the page draws it: as thick and
// as high as the boxes the world laid, with a gap where it has none. The library's own kinds draw themselves; a creator's
// own kind that says so (`geometry.border`) is drawn along its line by the library's wall.

/** The field that names a thing's openings (`sim::borders::F_OPENINGS`): `[how far along the line its middle lies, how wide]`, mm. */
const F_OPENINGS = 172;
export type Border = { thick: number; high: number; colour?: string };
type Json = Record<string, unknown>;
const obj = (v: unknown): Json | undefined => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Json) : undefined);
const size = (v: unknown): v is number => typeof v === 'number' && Number.isInteger(v) && v > 0;

/** What a kind's entry says of how its things stand along their line, with the first colour it states. */
export function borderOf(geometry: Json): Border | undefined {
  const b = obj(geometry.border);
  if (!b || !size(b.thick_mm) || !size(b.high_mm)) return undefined;
  const parts = Array.isArray(geometry.parts) ? geometry.parts.map((p) => obj(p)?.color) : [];
  const colour = [...parts, ...Object.values(obj(geometry.palette) ?? {})].find((c) => typeof c === 'string' && /^#[0-9a-fA-F]{6}$/.test(c));
  return { thick: b.thick_mm / 1000, high: b.high_mm / 1000, ...(colour ? { colour: colour as string } : {}) };
}

/** The params a thing laid along a line is drawn with for that, none if it needs none: its openings, and a creator's own
 *  kind's sizes. */
export function borderParams(n: { fields?: Record<number, unknown> }, own?: Border): Json | undefined {
  const rows = n.fields?.[F_OPENINGS];
  const gates = (Array.isArray(rows) ? rows : []).filter((r): r is [number, number] => Array.isArray(r) && r.length === 2 && r.every((v) => typeof v === 'number')).map(([at, width]) => ({ at: at / 1000, width: width / 1000 }));
  if (!gates.length && !own) return undefined;
  return { ...(gates.length ? { gates } : {}), ...(own ? { height: own.high, thickness: own.thick, ...(own.colour ? { color: own.colour } : {}) } : {}) };
}
