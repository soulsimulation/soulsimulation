/** #6895: how a thing placed on an outline lies on it, as the world lays it (import-eden `OnOutline`): the def's or the
 *  entry's footprint fitted to the outline's box, each axis stretched from the footprint to the box about the box's
 *  middle, a quarter turn when their long sides differ (never on a square, which has no long side; the entry's x to the
 *  box's z, as a turn of +90° about y). One rule for what is drawn there (vocab-look.ts) and for the places the thing
 *  has there (v2-engine/bridge.ts). Metres. */
export type OnOutline = { middle: [number, number]; stretch: [number, number]; turned: boolean };

/** How a footprint of `bounds` (x, z) lies on the outline `o`; null for no outline of three points or more, or no width. */
export function fitOutline(o: unknown, bounds: readonly [number, number]): OnOutline | null {
  if (!Array.isArray(o)) return null;
  const pts = o.filter((p): p is [number, number] => Array.isArray(p) && Number.isFinite(p[0]) && Number.isFinite(p[1]));
  if (pts.length < 3 || pts.length !== o.length) return null;
  const lo = [0, 1].map((k) => Math.min(...pts.map((p) => p[k]))), hi = [0, 1].map((k) => Math.max(...pts.map((p) => p[k])));
  const size = [hi[0] - lo[0], hi[1] - lo[1]];
  if ([...size, ...bounds].some((v) => !(v > 0))) return null;
  // the world compares whole micrometres; the outline came from whole millimetres
  const um = (v: number) => Math.round(v * 1e6);
  const turned = um(size[0]) !== um(size[1]) && (um(bounds[0]) >= um(bounds[1])) !== (um(size[0]) > um(size[1]));
  return { middle: [(lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2], turned,
    stretch: turned ? [size[1] / bounds[0], size[0] / bounds[1]] : [size[0] / bounds[0], size[1] / bounds[1]] };
}

/** A place's row (`[n, x, y, z, yaw mdeg, capacity]`, mm) of an entry of `bounds` (mm) laid on the outline (mm) of the
 *  thing that has it, as the world lays its places; the row itself with no outline to lay it on. */
export function rowOnOutline(row: number[], outline: number[][] | undefined, bounds: readonly number[] | undefined): number[] {
  const m = (v: number) => v / 1000;
  const o = outline && bounds ? fitOutline(outline.map((p) => p.map(m)), [m(bounds[0]), m(bounds[2])]) : null;
  if (!o) return row;
  const [n, x, y, z, yaw, ...rest] = row, a = x * o.stretch[0], b = z * o.stretch[1], c = o.middle.map((v) => v * 1000);
  return o.turned ? [n, c[0] + b, y, c[1] - a, yaw + 90_000, ...rest] : [n, c[0] + a, y, c[1] + b, yaw, ...rest];
}
