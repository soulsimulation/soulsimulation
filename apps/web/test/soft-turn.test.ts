import test from 'node:test'; import assert from 'node:assert/strict';
import { softTurn, type Point } from '../src/camera/soft-turn.ts';
const run = (fps: number, seconds: number, v: Point = [0, 0, 0]) => { let s: { at: Point; v: Point } = { at: [0, 0, 0], v }; const x = [0]; for (let i = 0; i < fps * seconds; i++) { s = softTurn(s.at, [1, 0, -2], s.v, 3, 1 / fps); x.push(s.at[0]); } return { ...s, x }; };
test('it starts and ends softly, arrives and never runs past its goal', () => {
  const { at, v, x } = run(60, 5), step = x.slice(1).map((b, i) => b - x[i]); assert.ok(step.every((d) => d > 0) && Math.max(...x) < 1); const most = Math.max(...step);
  assert.ok(step[0] < most / 5 && step.at(-1)! < most / 100, `${step[0]} ${most} ${step.at(-1)}`); assert.ok(Math.hypot(at[0] - 1, at[1], at[2] + 2) < .01 && Math.hypot(...v) < .01);
});
test('the same path at 10, 30 and 120 pictures a second, also when it was moving already', () => {
  for (const v of [[0, 0, 0], [.5, 0, 1]] as Point[]) { const a = run(120, 1, v).at; for (const fps of [10, 30]) run(fps, 1, v).at.forEach((x, i) => assert.ok(Math.abs(x - a[i]) < 1e-9)); }
});
