// #11731: what a library thing does by itself (a mill turns, a flag sways, a fountain sounds) stands in the page's own
// definition of it, not in its record. A creator's copy of it, drawn by shapes of its own, names it (`looks.like`,
// "eden:windmill") and does the same, with the parts it still has. How it opens, glows and what it gives off come with its record.
import type { StoredDef } from '@souls/world-compiler';
import { rideMotionDef } from '../gen-mesh/kits/ride-balloon.ts';

type Does = StoredDef['components'];
type Args = { shapes?: unknown; looks_table?: unknown };
const rows = (v: unknown): Record<string, unknown>[] => (Array.isArray(v) ? v.filter((x) => x && typeof x === 'object') : []);

/** What `def`, a creator's thing drawn by `args`, does as the library's `was`: a part it has not, or that its own record
 *  turns, is not turned; what `def` does already stays. */
export function doesAs(def: Pick<StoredDef, 'components'>, args: Args, was: StoredDef): Does {
  const { spin, swing, sway, hover, route, sound } = rideMotionDef(was).components, own = def.components;
  const has = new Set(rows(args.shapes).map((s) => s.role)), turned = new Set(rows(args.looks_table).filter((r) => r.do === 'rotate').map((r) => r.part));
  const free = (part: unknown) => (part === undefined ? !turned.size : has.has(part) && !turned.has(part));
  const parts = swing?.parts.filter((p) => free(p.role));
  return { ...(spin && free(spin.role) ? { spin } : {}), ...(parts?.length ? { swing: { ...swing!, parts } } : {}), ...(sway ? { sway } : {}), ...(hover ? { hover } : {}), ...(route ? { route } : {}), ...(sound ? { sound } : {}), ...own };
}
