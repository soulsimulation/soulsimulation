/** #10946: one step of a turn (or a move) that starts and ends softly and never runs past its goal: a spring at rest without swinging.
 *  `at` goes towards `goal`, `v` is its speed so far (all in m and s), `spring` how quick (3: most of the way in a second), `dt` the time
 *  since the last picture; the same path at any number of pictures a second. */
export type Point = readonly [number, number, number];
export function softTurn(at: Point, goal: Point, v: Point, spring: number, dt: number): { at: [number, number, number]; v: [number, number, number] } {
  const e = Math.exp(-spring * dt), d = at.map((x, i) => x - goal[i]), t = d.map((x, i) => (v[i] + spring * x) * dt);
  return { at: goal.map((g, i) => g + (d[i] + t[i]) * e) as [number, number, number], v: v.map((x, i) => (x - spring * t[i]) * e) as [number, number, number] };
}
