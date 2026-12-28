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
      if (list !== 'shapes' || typeof i !== 'number' || typeof field !== 'string' || !IDLE.test(issue.message)) return args;
      delete shapes[i][field];
    }
  }
  return args;
}
