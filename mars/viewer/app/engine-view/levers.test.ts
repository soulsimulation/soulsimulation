// #11068: node --test mars/viewer/app/engine-view/levers.test.ts
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { leverHands, leverTurns, strokeAt, type Levers } from './levers.ts';

const boat: Levers = { at: [[[.612, .54, -.04], [.425, .623, -.407]], [[-.612, .54, -.04], [-.425, .623, -.407]]], seat: [0, 0, .1, Math.PI] };
// a hand car: two upright bars before whoever stands behind them, facing the thing's back
const car: Levers = { at: [[[-.3, .4, 0], [-.05, 1, .1]], [[.3, .4, 0], [.05, 1, .1]]], seat: [0, .2, .9, Math.PI] };
const S = 1e6, T = 1_798_000_000 * S;
const apart = (a: readonly number[], b: readonly number[]) => Math.hypot(...a.map((x, i) => x - b[i]));
const near = (a: readonly number[], b: readonly number[], by = 1e-9) => assert.ok(apart(a, b) <= by, `${a} is not ${b}`);
const way = (l: Levers) => Math.cos(l.seat[3]) < 0 ? -1 : 1;
const turned = (l: Levers, i: 0 | 1, at: readonly number[], us: number, swing = 1) => { const [p] = l.at[i], t = leverTurns(l.at, swing, us, way(l), l.seat[2])![i]; return p.map((x, k) => x + t[k].reduce((s, r, j) => s + r * (at[j] - p[j]), 0)); };

test('the hands go to the levers first and bring them in; as the thing stands they lay them down and let go; no step in between', () => {
  const at = (s: number, to?: number) => strokeAt({ from: T, ...(to === undefined ? {} : { to: T + to * S }) }, T + s * S);
  for (const x of [0, .5]) assert.deepEqual(at(x), { swing: 0, hands: 0 }, 'it glides off first'); assert.deepEqual(at(.9), { swing: 0, hands: 1 }); assert.deepEqual(at(2), { swing: 1, hands: 1 });
  assert.deepEqual(at(5, 5), { swing: 1, hands: 1 }); assert.deepEqual(at(6, 5), { swing: 0, hands: 1 }); assert.deepEqual(at(6.5, 5), { swing: 0, hands: 0 });
  for (const to of [undefined, .3, .8, 1.4, 5]) for (let s = 0; s < 8; s += .02) { const a = at(s, to), b = at(s + .02, to); assert.ok(Math.abs(a.swing - b.swing) < .06 && Math.abs(a.hands - b.hands) < .09, `at ${s}, stopped ${to}`); }
});

test('a lever turns about its pivot, stiff, from where it is built; the far end is low on the way back and over it on the way forward', () => {
  for (const l of [boat, car]) for (const i of [0, 1] as const) {
    near(turned(l, i, l.at[i][1], T, 0), l.at[i][1]);
    const [p, g] = l.at[i]; for (let s = 0; s < 2; s += .05) { near([apart(turned(l, i, g, T + s * S), p)], [apart(g, p)], 1e-9); near(turned(l, i, p, T + s * S), p); }
  }
  // the boat's blade tips, 1.2 m out: they go back through the water (it stands 0.17 m high in the boat's frame) and forward over it
  for (const i of [0, 1] as const) {
    const [p, g] = boat.at[i], tip = p.map((x, k) => x - (g[k] - x) * 1.2 / .42), at = (s: number) => turned(boat, i, tip, T + s * S);
    assert.ok(at(.5)[1] < .08 && at(1.5)[1] > .2, `${at(.5)[1]} and ${at(1.5)[1]}`);
    assert.ok(at(.9)[2] < at(.1)[2] - .6, 'back through the water');
  }
});

test('both hands are on the levers where these are turned to, each on its own side, wherever the thing is and whichever way whoever drives it faces', () => {
  for (const l of [boat, car]) for (const yaw of [0, 1.1, -2.5]) for (const s of [2, 2.5, 3.3]) {
    const p = [40, 3, -7], swung = new Map(), r = leverHands({ levers: { ...l, pulls: { from: T } }, seatIn: 'e_thing' }, T + s * S, p, yaw, swung)!;
    assert.equal(r.carryWeight, 1);
    // the thing's own frame, laid so that the body's ground point and heading are where the page has them
    const f = l.seat[3], turn = Math.PI / 2 - yaw - f, out = (q: readonly number[]) => { const x = q[0] - l.seat[0], z = q[2] - l.seat[2]; return [p[0] + x * Math.cos(turn) + z * Math.sin(turn), p[1] + q[1] - l.seat[1], p[2] - x * Math.sin(turn) + z * Math.cos(turn)]; };
    const grips = ([0, 1] as const).map((i) => out(turned(l, i, l.at[i][1], T + s * S)));
    for (const h of [r.hands.left, r.hands.right]) assert.ok(grips.some((g) => apart(g, h) < 1e-6), `${h} is on neither of ${grips}`);
    const right = (h: readonly number[]) => (h[2] - p[2]) * Math.cos(yaw) - (h[0] - p[0]) * Math.sin(yaw);
    assert.ok(right(r.hands.left) < 0 && right(r.hands.right) > 0, 'arms not crossed');
    assert.deepEqual(swung.get('e_thing').turns, leverTurns(l.at, 1, T + s * S, way(l), l.seat[2]), 'the parts are turned by the same');
  }
});

test('#11169: long oars that turn far before the seat are pulled no further than the hands go, and the library\'s boat as before', () => {
  const long: Levers = { at: [[[.784, .628, -.994], [.36, .717, -.388]], [[-.784, .628, -.994], [-.36, .717, -.388]]], seat: [0, 0, -.008, Math.PI] };
  for (const [l, least] of [[long, .2], [boat, .25]] as const) {
    const ahead = Array.from({ length: 40 }, (_, k) => l.seat[2] - turned(l, 0, l.at[0][1], T + k / 20 * S)[2]), most = Math.max(...ahead);
    assert.ok(most <= .58 && Math.min(...ahead) > .12 && most - Math.min(...ahead) > least - .05, `from ${Math.min(...ahead)} to ${most} m before the seat`);
  }
  for (let k = 0; k < 40; k++) assert.deepEqual(leverTurns(boat.at, 1, T + k / 20 * S, -1, boat.seat[2]), leverTurns(boat.at, 1, T + k / 20 * S, -1));
});

test('nobody\'s hands are on levers of a thing that stands, and what the take cannot say is no stroke', () => {
  const swung = new Map(), state = (x: object) => ({ levers: { ...boat, ...x }, seatIn: 'e_thing' });
  for (const s of [{}, { levers: null }, state({}), state({ pulls: null }), state({ pulls: { from: T - 9 * S, to: T - 4 * S } }), state({ pulls: { from: T - 9 * S }, until: T - S }), state({ pulls: { from: T - 9 * S }, at: [[[0, 0, NaN], [0, 0, 0]], [[1, 0, 0], [0, 0, 0]]] })])
    assert.equal(leverHands(s, T, [0, 0, 0], 0, swung), null, JSON.stringify(s));
  assert.equal(swung.size, 0);
  // a boat placed before its seat was turned: its rower sits with their back to the oars, and does not reach behind it
  const pulls = { from: T - 9 * S }; assert.ok(leverHands(state({ pulls }), T, [0, 0, 0], 0, new Map())); assert.equal(leverHands(state({ pulls, seat: [0, 0, .1, 0] }), T, [0, 0, 0], 0, swung), null); assert.equal(swung.size, 0);
});
