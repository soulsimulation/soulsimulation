/** Where the hands hold a thing, by what its kind says of it (its `grip` points) and by its size; metres in its own frame, y up.
 *  The picture in the hand (WorldEntityLayer `heldPicture`) and the reach that takes it or puts it down (bridge.ts `gripAt`) ask
 *  the same, so it does not move as it goes into the hand or out of it. No imports: both load it. */
export type HoldPoint = readonly [number, number, number];
export type Hold = {
  /** The point in the palm; of a thing held on both sides, the middle between the two hands. */
  grip: HoldPoint;
  /** One held on both sides: where the left hand has it and where the right one has. */
  pair?: readonly [left: HoldPoint, right: HoldPoint];
  /** How it is turned about the vertical (rad) from the body's own frame (x ahead, z to its right) where the world gives it no turn:
   *  its long side across the body, its front to its holder, as it was taken. Absent for one held by its one grip. */
  turn?: number;
};
/** The most between two hands before a body, m; and the narrowest thing that wants both. */
const APART = 1, BROAD = 0.25;
/** How far from the middle a hand has a broad thing that names no grips, how far behind its near side, and how high at most. */
const HALF = 0.35, IN = 0.15, HIGH = 1.1;
const OUTSIDE = 0.15;
/** From here on, of the way from the middle to the side, a grip is at the rim. */
const RIM = 0.8;

/** One grip: that. Two or more: the two that lie most evenly about its middle, closer together where no arms span them. None: its
 *  middle, and a broad thing by its two sides. `box`: its size; without it one that names no grip is held where it stands. A grip
 *  far outside it is another picture's (a library's beam lies along another side than its kind's). `times`: how many times its
 *  kind's own size it is drawn: whether two grips are a crew's goes by the kind, so a small sofa is held as a large one. */
export function holdOf(named: readonly HoldPoint[], box?: { min: HoldPoint; max: HoldPoint } | null, times = 1): Hold {
  const small = Math.min(1, times);
  const grips = box ? named.filter((g) => g.every((v, k) => v > box.min[k] - OUTSIDE && v < box.max[k] + OUTSIDE)) : named;
  if (grips.length === 1) return { grip: grips[0] };
  if (!grips.length && !box) return { grip: [0, 0, 0] };
  const mean = (k: 0 | 1 | 2) => grips.reduce((sum, g) => sum + g[k], 0) / grips.length;
  const middle = (k: 0 | 1 | 2) => (box ? (box.min[k] + box.max[k]) / 2 : mean(k));
  let best: { left: HoldPoint; right: HoldPoint; off: number; apart: number } | undefined;
  grips.forEach((a, i) => { for (const b of grips.slice(i + 1)) {
    const x = b[0] - a[0], z = b[2] - a[2], apart = Math.hypot(x, z);
    if (apart < BROAD / 2 || Math.abs(b[1] - a[1]) > apart) continue; // one above the other: not a hand on either side
    // as far apart as arms span, else as near to that as there are
    const off = Math.round(Math.hypot((a[0] + b[0]) / 2 - middle(0), (a[2] + b[2]) / 2 - middle(2)) / 0.05), fits = (d: number) => (d > APART ? 1 / d : 1 + d);
    if (best && (off > best.off || (off === best.off && fits(apart) <= fits(best.apart)))) continue;
    const left = Math.abs(x) >= Math.abs(z) ? x > 0 : z > 0; // the thing's own left, as one stands before it (its front is +z)
    best = { left: left ? a : b, right: left ? b : a, off, apart };
  } });
  // #12181: two in the middle of a broad thing that no arms span are for two, one at each end: one alone has it as if it named neither
  if (best && box && best.apart > APART * small && best.off * 0.05 < BROAD / 2 && Math.min(box.max[0] - box.min[0], box.max[2] - box.min[2]) > BROAD * small) {
    const { left, right } = best;
    return holdOf(grips.filter((g) => g !== left && g !== right), box, times);
  }
  if (best) {
    const { left, right, apart } = best, part = (p: HoldPoint, q: HoldPoint, k: number): HoldPoint => [p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k, p[2] + (q[2] - p[2]) * k];
    const grip = part(left, right, 0.5), k = apart > APART ? 2 * HALF / apart : 1;
    return { grip, pair: k === 1 ? [left, right] : [part(grip, left, k), part(grip, right, k)], turn: Math.atan2(left[0] - right[0], right[2] - left[2]) };
  }
  const y = Math.min(grips.length ? mean(1) : middle(1), HIGH);
  if (!box) return { grip: [mean(0), y, mean(2)] };
  const across = box.max[0] - box.min[0], deep = box.max[2] - box.min[2], x = middle(0), z = middle(2), wide = across >= deep * 0.9;
  const turn = wide ? -Math.PI / 2 : 0, half = (wide ? across : deep) / 2;
  if (2 * half <= BROAD) return { grip: [x, y, z], turn };
  // by its two sides, near its holder; one too broad for that by its near side
  const out = Math.min(half, HALF), into = half > HALF ? 0 : Math.min(IN, (wide ? deep : across) / 2);
  const near = wide ? box.max[2] - into : box.min[0] + into, at = (side: number): HoldPoint => (wide ? [x + side, y, near] : [near, y, z + side]);
  return { grip: at(0), pair: [at(-out), at(out)], turn };
}

/** The grips of kind entry `box` (its size), for a thing that borrows that entry and has another shape. One at the rim of a broad
 *  kind (a chair's back) lies on that kind's own shape: the borrower is held by its two sides, as one that names none. One of a
 *  small kind, or nearer the middle (a lamp's pole, a can's handle), holds for the borrower too. */
export const lentGrips = (grips: readonly HoldPoint[], box?: { min: HoldPoint; max: HoldPoint } | null): readonly HoldPoint[] =>
  (box && grips.length === 1 && holdOf([], box).pair && Math.max(Math.abs(grips[0][0]) / box.max[0], Math.abs(grips[0][2]) / box.max[2]) > RIM ? [] : grips);
