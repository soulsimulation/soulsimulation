// Lane X (real-user fix, Gene item 2/3b): where the camera starts on a world made with "New world" (an entity world).
// The old framing put the eye up to 320 m (OrbitControls' maxDistance) from the middle of an empty plain: WASD (3 m/s),
// wheel steps and a double-click flight then changed almost nothing a person could see, and dragging orbited an empty
// point hundreds of metres away, which reads as the view spinning around itself. Arrival now frames what was built at
// a human distance (the scale /w/eden's camera works at) and runs once, on first arrival; afterwards the camera is the
// person's. Pure: no three.js, no DOM.
/** How far round a spot its things are counted, m. */
export const SPOT_R = 55;
/** The spot where most things stand: the middle of the things within SPOT_R of the one with the most neighbours (the first
 *  such thing decides a tie), or null with none. The middle of the box round everything is not that: a few things far out
 *  pull it onto empty land (#10604). Counts by cells of SPOT_R / 5 m, so a world of thousands of things costs a millisecond. */
export function busiestSpot(things: readonly (readonly [number, number])[]): [number, number] | null {
  const cell = SPOT_R / 5, cells = new Map<string, { n: number; x: number; z: number }>();
  for (const [x, z] of things) { if (!Number.isFinite(x) || !Number.isFinite(z)) continue; const k = `${Math.floor(x / cell)},${Math.floor(z / cell)}`, c = cells.get(k); if (c) { c.n++; c.x += x; c.z += z; } else cells.set(k, { n: 1, x, z }); }
  let best: [number, number] | null = null, most = 0;
  for (const c of cells.values()) {
    const cx = c.x / c.n, cz = c.z / c.n, i = Math.floor(cx / cell), j = Math.floor(cz / cell); let n = 0, x = 0, z = 0;
    for (let a = i - 6; a <= i + 6; a++) for (let b = j - 6; b <= j + 6; b++) { const o = cells.get(`${a},${b}`); if (o && Math.hypot(o.x / o.n - cx, o.z / o.n - cz) <= SPOT_R) { n += o.n; x += o.x; z += o.z; } }
    if (n > most) { most = n; best = [x / n, z / n]; }
  }
  return best;
}
/** Where a world too wide to be shown whole opens: a spot, or the middle of the wide thing it lies in (`wide` m across). */
export type ArrivalSpot = { c: readonly [number, number]; wide: number };
/** How far from the middle of one thing `wide` m across the camera stands, so that all of it is in a wide picture. */
export const standOff = (wide: number) => wide * 0.85;
export type ArrivalPose = { target: [number, number, number]; eye: [number, number, number]; distance: number };
/** Eye distance range (m): an empty plain starts near (WASD/zoom/double-click read at once); a built world is fitted
 * into the uncovered view up to ARRIVAL_MAX (the old framing went to OrbitControls' 320 m limit). */
export const ARRIVAL_MIN = 22, ARRIVAL_MAX = 110;
/** A world that names a thing `arrival` (Little Martians' arrival flag at the Ceramic Commons, as its source world arrived
 * there) is framed on that spot at this distance, instead of fitting everything that was built. */
export const ARRIVAL_AT = 45;
const ELEVATION = (16 * Math.PI) / 180; // 16° above the ground: the horizon stays in view (45° fov), so an empty plain still shows where you are
const AZIMUTH: [number, number] = [-0.9 / Math.hypot(0.9, 1.1), 1.1 / Math.hypot(0.9, 1.1)]; // from the south-west, as before (x −, z +)

/**
 * @param bounds   [x0, z0, x1, z1] of what was built (WorldEntityLayer.viewBounds)
 * @param built    how many things the world has (0: an empty plain; frame its middle at the near distance)
 * @param groundAt terrain height, or null outside the world
 * @param fovDeg   vertical field of view; aspect = width / height
 * @param visible  the fraction of the width left of the god panel (1: nothing covers the view); what was built is
 *                 framed in that part, so the panel does not hide it
 * @param arrival  [x, z] of the world's own arrival spot (a thing named `arrival`), or null: frame what was built
 * @param spot     where most things stand (WorldEntityLayer.viewSpot): the target when what was built is too wide to be shown
 *                 whole; null: the middle of it all
 */
export function entityArrivalPose(bounds: readonly [number, number, number, number], built: number, groundAt: (x: number, z: number) => number | null, fovDeg = 45, aspect = 16 / 9, visible = 1, arrival: readonly [number, number] | null = null, spot: ArrivalSpot | null = null): ArrivalPose {
  const [x0, z0, x1, z1] = bounds.every(Number.isFinite) ? bounds : [-20, -20, 20, 20];
  const own = arrival && arrival.every(Number.isFinite) ? arrival : null;
  const span = own ? 0 : built > 0 ? Math.max(x1 - x0, z1 - z0) : 0;
  const f = Number.isFinite(visible) ? Math.min(1, Math.max(0.3, visible)) : 1;
  const vfov = (fovDeg * Math.PI) / 180, tanH = Math.tan(vfov / 2) * (aspect > 0 ? aspect : 1), hfov = 2 * Math.atan(tanH * f);
  const half = Math.max(0.1, Math.min(vfov, hfov) / 2);
  const fit = span > 0 ? (span / 2) / Math.sin(half) * 0.9 : 0;
  // Portrait: the narrow width would push a built world out to the 110 m cap, which on a phone reads as a speck. Cap the
  // distance in proportion to the aspect (390x844 -> ~51 m) so the middle of what was built is framed large; the rest is a drag away.
  const cap = aspect >= 1 ? ARRIVAL_MAX : Math.max(ARRIVAL_MIN, ARRIVAL_MAX * Math.max(0.1, aspect));
  const busy = !own && fit > cap && spot?.c.every(Number.isFinite) ? spot : null;
  const cx = own ? own[0] : busy ? busy.c[0] : built > 0 ? (x0 + x1) / 2 : 0, cz = own ? own[1] : busy ? busy.c[1] : built > 0 ? (z0 + z1) / 2 : 0;
  const distance = Math.max(Math.min(cap, own ? ARRIVAL_AT : Math.max(ARRIVAL_MIN, fit)), busy ? standOff(busy.wide) : 0);
  const gy = groundAt(cx, cz) ?? 0;
  const h = Math.cos(ELEVATION) * distance;
  // Screen centre = the target. Put the built centre at the middle of the uncovered part: move the target right (the
  // camera's right, perpendicular to the azimuth) by (1 − f)/2 of the view's width at that distance.
  const shift = ((1 - f) / 2) * 2 * distance * tanH, rx = AZIMUTH[1], rz = -AZIMUTH[0]; // camera right = forward × up, forward = −AZIMUTH
  const tx = cx + rx * shift, tz = cz + rz * shift, ty = groundAt(tx, tz) ?? gy;
  const eye: [number, number, number] = [tx + AZIMUTH[0] * h, ty + Math.sin(ELEVATION) * distance, tz + AZIMUTH[1] * h];
  return { target: [tx, ty, tz], eye, distance };
}
