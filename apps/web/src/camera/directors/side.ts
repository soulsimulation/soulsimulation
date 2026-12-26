// #10945: another turn within one group of idle Souls is filmed from a clearly different side: the places round the group that the planner
// is not to take for it (follow-page.ts `avoiding`), the side it was filmed from until now. With no other side left it finds no view, and
// the director leaves the group.
type P = readonly number[];
/** The side from which `eye` sees `souls`: WIDE degrees to either hand, from near to far (metres). */
export const WIDE = 45;
export function sideOf(eye: P, souls: readonly P[]): [number, number, number][] {
  if (!souls.length) return [];
  const c = [0, 2].map((k) => souls.reduce((n, p) => n + p[k], 0) / souls.length), at = Math.atan2(eye[2] - c[1], eye[0] - c[0]), out: [number, number, number][] = [];
  // (each place keeps the planner 1.5 m away: near the group a few are enough, far from it more)
  for (let d = 2; d <= 14; d += 1.5) { const n = Math.ceil(2 * WIDE / 180 * Math.PI * d / 2); for (let i = 0; i <= n; i++) { const a = at + (2 * i / n - 1) * WIDE / 180 * Math.PI; for (let y = 0; y <= 4; y += 2) out.push([c[0] + d * Math.cos(a), souls[0][1] + 1 + y, c[1] + d * Math.sin(a)]); } }
  return out;
}
