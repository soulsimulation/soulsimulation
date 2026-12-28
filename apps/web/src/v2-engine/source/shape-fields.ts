// What says a thing's shape in its record: its outline, slot points and floor surfaces, the line it is laid along and how
// wide, its water's level, its scale, a creator's paint, how worn and overgrown it is; and how far a Soul's body has wound down. The stream's reader and the history's both read it here, so a thing of the past is
// another only when it was. No decoder is imported: either decoder's values will do.
import type { NodeRec } from './source.ts';
import { windDownOf } from './wind-down.ts';

const num = (v: unknown): number => (typeof v === 'bigint' ? Number(v) : (v as number));
const text = (t: unknown) => (typeof t === 'string' ? t : t instanceof Uint8Array ? new TextDecoder().decode(t) : null);
const rows = (v: unknown) => (v as unknown[][]).map((r) => r.map(num));
export function shapeFields(rec: Pick<NodeRec, 'outline' | 'slots' | 'surfaces' | 'line' | 'lineWidth' | 'openings' | 'waterLevel' | 'scale' | 'tint' | 'weathered' | 'windDown'>, f: ReadonlyMap<number, unknown>): void {
  if (Array.isArray(f.get(11))) rec.outline = rows(f.get(11));
  if (Array.isArray(f.get(13))) rec.slots = rows(f.get(13));
  if (f.has(14)) rec.surfaces = (f.get(14) as unknown[][]).map((r) => [num(r[0]), rows(r[1])]);
  if (Array.isArray(f.get(16))) rec.line = rows(f.get(16));
  if (f.has(17)) rec.lineWidth = num(f.get(17));
  if (Array.isArray(f.get(172))) rec.openings = rows(f.get(172));
  if (f.has(18)) rec.waterLevel = num(f.get(18));
  if (f.has(23)) rec.scale = num(f.get(23));
  // R4 (0.134): a creator's tint, `[part, rgb]` rows (field 145)
  const tint = f.get(145);
  if (Array.isArray(tint)) rec.tint = tint.flatMap((r) => (Array.isArray(r) && r.length === 2 && text(r[0]) !== null ? [[text(r[0])!, num(r[1])] as [string, number]] : []));
  if (Array.isArray(f.get(175))) rec.weathered = (f.get(175) as unknown[]).map(num); // #11553
  const wound = windDownOf(f); // #10989: whether this Soul has wound down, also for a page that opens later
  if (wound) rec.windDown = wound;
}
