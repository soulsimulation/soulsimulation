import type { KitArgs, KitShape } from '@souls/generators';

type Span = { x: [number, number]; y: [number, number]; z: [number, number] };
/** What an upright box, or an upright extruded outline, takes up, in the kit's metres; null for any other shape. */
function span(s: KitShape): Span | null {
  if (s.pitch || s.yaw || s.roll || s.scale) return null;
  const [x, y, z] = s.at;
  if (s.kind === 'box' && s.size) { const [w, h, d] = s.size; return { x: [x - w / 2, x + w / 2], y: [y - h / 2, y + h / 2], z: [z - d / 2, z + d / 2] }; }
  if (s.kind === 'extrude' && s.polygon) { const xs = s.polygon.map((p) => x + p[0]), zs = s.polygon.map((p) => z + p[1]); return { x: [Math.min(...xs), Math.max(...xs)], y: [y, y + (s.h ?? 0.2)], z: [Math.min(...zs), Math.max(...zs)] }; }
  return null;
}
/** A leaf ends this far under the beam it shuts against; a beam at most this far over it is its frame's. */
const PLAY = 0.012, OVER = 0.2;

/** The library's own door, the one a house's doorway is framed for (door-frame.ts). A door, gate or cupboard somebody made is not it. */
export const isHouseDoor = (def: { ref: string }): boolean => /^core[-/]door@\d+$/.test(def.ref);

/**
 * #11801: the library's door shuts against its frame's beam, and the posts carry it. As modelled it leaves 14 cm open over the leaf and
 * 4 cm over the posts, which a wall used to hide. The leaf's panel and the posts are drawn up to the beam; what is on the leaf stays
 * where it is, and so do the beam, the way through and every measure the world has. Asked only for that door ([`isHouseDoor`]): what a
 * creator built is drawn as it was built, its gaps too.
 */
export function leafToFrame(args: KitArgs): KitArgs {
  const leaf = args.shapes.filter((s) => s.role === 'door'); if (!leaf.length) return args;
  const still = args.shapes.flatMap((s) => { const at = s.role || s.when ? null : span(s); return at ? [{ s, at }] : []; });
  const to = new Map<KitShape, number>(); // the new top of each
  for (const s of leaf) {
    const at = s.kind === 'box' && s.pivot ? span(s) : null; if (!at) continue;
    const hinge = s.pivot![0], side = Math.min(Math.abs(hinge - at.x[0]), Math.abs(hinge - at.x[1]));
    // the panel: hinged at its own edge, and as high as all that is on it
    if (side > 0.06 || leaf.some((o) => { const b = span(o); return b && (b.y[1] > at.y[1] + 1e-6 || b.y[0] < at.y[0] - 1e-6); })) continue;
    const beam = still.find(({ at: b }) => b.y[0] > at.y[1] + PLAY && b.y[0] <= at.y[1] + OVER && b.x[0] <= at.x[0] && b.x[1] >= at.x[1] && b.z[0] <= at.z[0] && b.z[1] >= at.z[1]); if (!beam) continue;
    const under = beam.at.y[0], posts = still.filter(({ at: p }) => p.y[0] < at.y[0] + 0.1 && p.y[1] > at.y[1] && p.y[1] <= under + 1e-6 && (p.x[1] <= at.x[0] || p.x[0] >= at.x[1]));
    if (!posts.some(({ at: p }) => p.x[1] <= at.x[0]) || !posts.some(({ at: p }) => p.x[0] >= at.x[1])) continue;
    to.set(s, under - PLAY); for (const p of posts) to.set(p.s, under);
  }
  if (!to.size) return args;
  return { ...args, shapes: args.shapes.map((s) => { const top = to.get(s), at = top === undefined ? null : span(s); if (!at) return s;
    return s.kind === 'box' ? { ...s, at: [s.at[0], (at.y[0] + top!) / 2, s.at[2]], size: [s.size![0], top! - at.y[0], s.size![2]] } : { ...s, h: top! - at.y[0] }; }) };
}
