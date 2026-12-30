// A creator's own shapes are drawn with all the drawing kit can do: metal shines, a glow keeps its colour, wood, brick and
// stone have their grain, words stand on a board, a wall has holes. The kit calls that its contract 2; a kit that names
// none gets contract 1, one plain paint for every material. What contract 2 refuses is drawn as before, never as a box.
import { kitArgs } from '@souls/generators';

type Kit = Record<string, unknown> & { shapes: unknown[] };
/** Whether a record's shapes are drawn so: all are, but those that ask for the old look (`v: 1` beside their shapes).
 *  `?ownkit=0` in the address turns it off, to compare the two. */
const OFF = typeof location !== 'undefined' && new URLSearchParams(location.search).get('ownkit') === '0';
export const drawnFull = (v: unknown): boolean => !OFF && v !== 1;
/** Refusals of contract 2 that name a field which only does nothing: without it the shape is the same. */
const IDLE = /has no effect on|needs an animation role|conflicts with another pivot|is not a kit field|would be clamped/;

type P = [number, number];
const same = (a: P, b: P): boolean => Math.hypot(a[0] - b[0], a[1] - b[1]) < 1e-8;
const area = (p: P[]): number => Math.abs(p.reduce((n, a, i) => { const b = p[(i + 1) % p.length]; return n + a[0] * b[1] - b[0] * a[1]; }, 0));
/** #12100: an outline as contract 2 takes it: no point twice in a row, and a ring drawn in one line (out along a cut to
 *  its hole, round it, and back along the same cut) as an outline and its holes. */
export function plainOutline(line: P[]): { polygon: P[]; holes: P[][] } {
  let polygon = line.filter((p, i) => !same(p, line[(i + 1) % line.length])); const holes: P[][] = [];
  for (let i = 0; i < polygon.length && polygon.length > 6; i++) {
    const n = polygon.length, at = (k: number): P => polygon[(i + k) % n];
    for (let k = 4; k <= n - 3; k++) if (same(at(0), at(k)) && same(at(1), at(k - 1))) {
      const turn = Array.from({ length: n }, (_, j) => at(j)), a = turn.slice(1, k - 1), b = turn.slice(k), out = area(a) > area(b);
      if (a.length < 3) continue;
      holes.push(out ? b : a); polygon = out ? a : b; i = -1; break;
    }
  }
  return { polygon, holes };
}

/** `args` in the kit's contract 2 with its materials' surfaces, or `args` itself when the kit takes it only as contract 1. */
export function fullKit<T extends Kit>(args: T): T {
  if (args.v !== undefined) return args;
  const shapes = args.shapes.map((s) => ({ ...(s as Record<string, unknown>) }));
  const full = { ...args, v: 2, surfaces: true, shapes };
  for (let turn = 0; turn < 3; turn++) {
    const read = kitArgs.safeParse(full);
    if (read.success) return full;
    for (const issue of read.error.issues) {
      const [list, i, field] = issue.path;
      if (list !== 'shapes' || typeof i !== 'number' || typeof field !== 'string') return args;
      const s = shapes[i];
      if (IDLE.test(issue.message)) delete s[field];
      else if (turn === 0 && field === 'polygon' && s.kind === 'extrude' && s.polygon) {
        const { polygon, holes } = plainOutline(s.polygon as P[]);
        s.polygon = polygon; if (holes.length) s.holes = [...((s.holes as P[][]) ?? []), ...holes];
      } else return args;
    }
  }
  return args;
}
