// What says a thing's shape in its record: its outline, slot points and floor surfaces, the line it is laid along and how
// wide, its water's level, its scale. The stream's reader and the history's both read it here, so a thing of the past is
// another only when it was. No imports but a type: either decoder's values will do.
import type { NodeRec } from './source.ts';

const num = (v: unknown): number => (typeof v === 'bigint' ? Number(v) : (v as number));
const rows = (v: unknown) => (v as unknown[][]).map((r) => r.map(num));
export function shapeFields(rec: Pick<NodeRec, 'outline' | 'slots' | 'surfaces' | 'line' | 'lineWidth' | 'waterLevel' | 'scale'>, f: ReadonlyMap<number, unknown>): void {
  if (Array.isArray(f.get(11))) rec.outline = rows(f.get(11));
  if (Array.isArray(f.get(13))) rec.slots = rows(f.get(13));
  if (f.has(14)) rec.surfaces = (f.get(14) as unknown[][]).map((r) => [num(r[0]), rows(r[1])]);
  if (Array.isArray(f.get(16))) rec.line = rows(f.get(16));
  if (f.has(17)) rec.lineWidth = num(f.get(17));
  if (f.has(18)) rec.waterLevel = num(f.get(18));
  if (f.has(23)) rec.scale = num(f.get(23));
}
