// #11222: the net of a pitch laid out in an area blocks where the page draws it, and whoever comes to it goes round.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { GENERATORS } from './index.ts';
import type { Generator, LocalOBB, Vec2 } from './types.ts';

/** An area `wide` by `long` m about `c`, its long side along z, or along x. */
const area = (wide: number, long: number, c: Vec2 = [0, 0], alongX = false): Vec2[] => {
  const [x, z] = alongX ? [long / 2, wide / 2] : [wide / 2, long / 2];
  return [[c[0] - x, c[1] - z], [c[0] + x, c[1] - z], [c[0] + x, c[1] + z], [c[0] - x, c[1] + z]];
};
type Params = Parameters<Generator['physics']>[0]['params'];
const EDEN = area(12, 18, [99.5, 103.5]); // Eden 2026's first court
const bake = (shape: Vec2[], params: Params, gate = 0) => GENERATORS['pitch/1'].physics({ params, args: gate ? { gate } : {}, seed: 0, shape: { area: shape } });
const solid = (shape: Vec2[], params: Params, gate = 0) => bake(shape, params, gate).colliders;
/** How far a point is from a box, m, on the ground; 0 inside it. */
const from = (o: LocalOBB, [x, z]: Vec2) => {
  const dx = x - o.c[0], dz = z - o.c[1], cos = Math.cos(o.yaw), sin = Math.sin(o.yaw);
  return Math.hypot(Math.max(0, Math.abs(dx * cos - dz * sin) - o.half[0]), Math.max(0, Math.abs(dx * sin + dz * cos) - o.half[1]));
};
const BODY = 0.34, HIGH = 1.8, CELL = 0.1; // m: how near a body comes to a box, how high the engine keeps the way for one (BODY_HIGH), the step of the search
/** The shortest way for a body from `a` to `b` among `boxes` within `reach` m of the middle, or null. */
function way(boxes: readonly LocalOBB[], a: Vec2, b: Vec2, reach = 14): Vec2[] | null {
  const m: Vec2 = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2], n = Math.round((2 * reach) / CELL) + 1;
  const at = (i: number): Vec2 => [m[0] - reach + (i % n) * CELL, m[1] - reach + Math.floor(i / n) * CELL];
  const cell = ([x, z]: Vec2) => Math.round((z - m[1] + reach) / CELL) * n + Math.round((x - m[0] + reach) / CELL);
  const low = boxes.filter((o) => (o.y0 ?? 0) < HIGH), before = new Int32Array(n * n).fill(-1), start = cell(a), end = cell(b), queue = [start];
  before[start] = start;
  for (let q = 0; q < queue.length; q++) {
    const i = queue[q];
    if (i === end) { const out = [at(i)]; for (let k = i; k !== start; k = before[k]) out.push(at(before[k])); return out.reverse(); }
    for (const [dx, dz] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
      const x = (i % n) + dx, z = Math.floor(i / n) + dz, j = z * n + x;
      if (x < 0 || z < 0 || x >= n || z >= n || before[j] >= 0 || low.some((o) => from(o, at(j)) < BODY)) continue;
      before[j] = i; queue.push(j);
    }
  }
  return null;
}
const near = (got: number, want: number, what: string) => assert.ok(Math.abs(got - want) < 0.01, `${what}: ${got.toFixed(3)} m, not ${want}`);

test('the posts stand where the page draws them, on a small area too', () => {
  for (const [wide, long, post] of [[18.28, 36.58, 6.385], [12, 18, 4.298], [9, 40, 4.074], [4, 8, 1.164]]) for (const alongX of [false, true]) {
    const posts = solid(area(wide, long, [7, -3], alongX), { sport: 'tennis' }).filter((o) => o.tag === 'net-post');
    assert.equal(posts.length, 2);
    for (const o of posts) { near(Math.hypot(o.c[0] - 7, o.c[1] + 3), post, `a post on ${wide} by ${long}`); near(alongX ? o.c[0] - 7 : o.c[1] + 3, 0, 'halfway along'); assert.equal(o.y1, 1.07); }
  }
  for (const [wide, long, post] of [[12, 20, 4.6], [8, 12, 3.6]]) for (const o of solid(area(wide, long), { sport: 'volleyball' }).filter((o) => o.tag === 'net-post')) near(Math.abs(o.c[0]), post, 'a volleyball post');
});

test("Eden's fenced court: a body goes round the net's end, never through it, and out at both gates", () => {
  const boxes = solid(EDEN, { sport: 'tennis', fence: true }, 1.2);
  const south: Vec2 = [99.5, 93], north: Vec2 = [99.5, 114];
  const through = way(boxes, south, north)!;
  assert.ok(through, 'from outside one gate to outside the other');
  assert.ok(through.some(([x, z]) => Math.abs(z - 103.5) < 0.06 && Math.abs(x - 99.5) > 4.6 && Math.abs(x - 99.5) < 6), 'round the end, inside the fence');
  // Where two walkers went through it.
  const crossed: Vec2 = [100.646, 103.5];
  assert.ok(boxes.some((o) => o.tag === 'net' && from(o, crossed) === 0), 'the net is there');
  assert.ok(!through.some((p) => boxes.some((o) => from(o, p) < BODY)), 'never through it');
});

/** Whether something at `x`, m from the middle of Eden's court, and `y` high meets the net on its line. */
const meets = (() => {
  const net = solid(EDEN, { sport: 'tennis', fence: true }, 1.2).filter((o) => o.tag === 'net');
  return (x: number, y: number) => net.some((o) => from(o, [99.5 + x, 103.5]) === 0 && y >= (o.y0 ?? 0) && y <= o.y1);
})();
const ALONG = Array.from({ length: 35 }, (_, i) => -4.25 + i * 0.25);

test('a ball over the band crosses, all along the net', () => {
  // The band as it is drawn, dipping to the middle.
  for (const x of ALONG) assert.ok(!meets(x, 0.914 + 0.156 * (x / 4.298) ** 2 + 0.01), `just over the band at ${x}`);
});

test('a low crossing meets the net, all along it', () => {
  for (const x of ALONG) for (const y of [0.05, 0.4, 0.9]) assert.ok(meets(x, y), `${y} m high at ${x}`);
});

test('with a fence and no room round its ends the net does not shut half the court off, and the recipe says so', () => {
  let left = 0, stood = 0;
  for (let wide = 6; wide <= 20; wide += 0.2) for (const sport of ['tennis', 'volleyball']) {
    const params = { sport, fence: true }, shape = area(wide, 30), { colliders, notes } = bake(shape, params, 1.2);
    const net = colliders.some((o) => o.tag === 'net');
    if (net) stood++; else left++;
    assert.ok(net || wide < { tennis: 14.8, volleyball: 11.2 }[sport]!, `${sport}, ${wide} m wide: as wide as the note asks`);
    assert.equal(notes!.some((n) => n.includes('no room to go round')), !net, `${sport}, ${wide} m wide`);
    assert.ok(way(colliders, [0, -10], [0, 10]), `${sport}, ${wide} m wide: from one half to the other`);
    assert.ok(solid(shape, { sport }).some((o) => o.tag === 'net'), 'without a fence it always blocks');
  }
  assert.ok(left > 0 && stood > 0, `${left} left open, ${stood} stand`);
});

test('on an area far too narrow the net still has a width', () => {
  for (const wide of [0.6, 0.8, 1]) for (const o of solid(area(wide, 6), { sport: 'volleyball' })) assert.ok(o.half[0] > 0 && o.half[1] >= 0, `${o.tag} on ${wide} m`);
});

test('only a pitch with a net has one', () => {
  for (const sport of ['football', 'basketball', 'petanque']) assert.ok(!solid(area(20, 40), { sport }).some((o) => o.tag?.startsWith('net')));
});
