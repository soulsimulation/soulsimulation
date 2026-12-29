// #11801: a standing library house whose creator changed its openings: closed, changed, or one more.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { buildingLayout, buildingPhysics } from './building.ts';
import type { Baked } from './types.ts';

const P = { style: 'cottage', w: 8, d: 6 }, ARGS = { style: 'cottage', doorThings: 2 };
const openAt = (b: Baked, x: number, z: number, y: number) => !b.colliders.some((o) => {
  const c = Math.cos(o.yaw), s = Math.sin(o.yaw), dx = x - o.c[0], dz = z - o.c[1];
  return y >= o.y0 && y <= o.y1 && Math.abs(dx * c - dz * s) <= o.half[0] + 1e-6 && Math.abs(dx * s + dz * c) <= o.half[1] + 1e-6;
});
const ids = (list?: unknown, more = {}) => buildingLayout({ ...P, ...more, openings: list }, ARGS).openings.map((o) => o.id);

test('a house that says nothing, or nothing that can be made, is as its plan makes it', () => {
  const was = buildingPhysics(P, ARGS);
  const none = [undefined, null, 'x', {}, [], [null, 3, {}, { of: [0, 0] }, { of: 'x' }, { kind: 'arch', at: [0, 2.89] }, { kind: 'window', at: [0, 0.4], floor: 0, width: 1, height: 1, sill: 1 }]];
  for (const openings of none) assert.deepEqual(buildingPhysics({ ...P, openings }, ARGS), was, JSON.stringify(openings));
  assert.equal(buildingLayout({ ...P, openings: [] }, ARGS).before, undefined);
});

test("the plan's own openings: a window closed is wall, a front door made wider and higher is open there, all others as they were", () => {
  const was = buildingLayout(P, ARGS), win = was.openings.find((o) => o.kind === 'window')!, door = was.openings.find((o) => o.id === 'front-door')!;
  const b0 = buildingPhysics(P, ARGS), shut = buildingPhysics({ ...P, openings: [{ of: win.at, shut: true }] }, ARGS), y = 0.1 + win.sill + win.height / 2;
  assert.ok(openAt(b0, win.at[0], win.at[1], y)); assert.ok(!openAt(shut, win.at[0], win.at[1], y), 'closed');
  assert.deepEqual(ids([{ of: win.at, shut: true }]), was.openings.map((o) => o.id).filter((id) => id !== win.id), 'the others keep their names');
  const wide = buildingPhysics({ ...P, openings: [{ of: door.at, width: 1.6, height: 2.4 }] }, ARGS), side = door.at[0] + 0.7, over = 0.1 + 2.3;
  assert.ok(!openAt(b0, side, door.at[1], 1) && openAt(wide, side, door.at[1], 1), 'wider'); assert.ok(!openAt(b0, door.at[0], door.at[1], over) && openAt(wide, door.at[0], door.at[1], over), 'higher');
  assert.ok(wide.notes!.some((n) => n.startsWith('reachable from outside: all')), 'and every room is reached');
});

test('one more window or door, in an outside wall and between two rooms, where there is room for it', () => {
  const was = buildingLayout(P, ARGS);
  const west = was.openings.filter((q) => q.kind === 'window' && q.at[0] < -3.8).map((q) => ({ of: q.at, shut: true }));
  const b = buildingPhysics({ ...P, openings: [...west, { kind: 'window', at: [-3.8, 1.2], floor: 0, width: 0.9, height: 1.2, sill: 0.9 }] }, ARGS);
  assert.ok(openAt(b, -3.89, 1.2, 1.6), 'open'); assert.ok(!openAt(b, -3.89, 1.2, 0.6), 'wall below its sill');
  const inside = was.walls.find((w) => !w.exterior && w.floor === 0 && !was.openings.some((q) => q.wallId === w.id))!;
  assert.ok(inside, 'a wall between two rooms without a door');
  const at = [(inside.a[0] + inside.b[0]) / 2, (inside.a[1] + inside.b[1]) / 2];
  assert.ok(openAt(buildingPhysics({ ...P, openings: [{ kind: 'door', at, floor: 0, width: 1, height: 2.1 }] }, ARGS), at[0], at[1], 1), 'a door between two rooms');
});

test('what has no room is left as it was: over another opening, past the wall end, through the ceiling, nothing wide', () => {
  const was = buildingLayout(P, ARGS), win = was.openings.find((o) => o.kind === 'window')!, all = was.openings;
  for (const c of [{ kind: 'window', at: win.at, floor: 0, width: 1, height: 1, sill: 1 }, { of: win.at, width: 40 }, { of: win.at, at: [-3.4, win.at[1]] }, { of: win.at, height: 9 }, { of: win.at, width: 0 }, { of: win.at, sill: -1 }]) assert.deepEqual(buildingLayout({ ...P, openings: [c] }, ARGS).openings, all, JSON.stringify(c));
});

test("a house turned to another front takes places in its own frame, as its solids are", () => {
  for (const front of ['n', 'e', 'w']) {
    const p = { ...P, front }, b = buildingPhysics(p, ARGS), win = b.openings!.find((o) => o.kind === 'window')!, own = buildingLayout(p, ARGS).openings.find((o) => o.id === win.id)!;
    const back = buildingPhysics({ ...p, openings: [{ of: win.at, shut: true }, { kind: 'window', at: win.at, floor: 0, width: own.width, height: own.height, sill: own.sill }] }, ARGS);
    assert.ok(openAt(back, win.at[0], win.at[1], 0.1 + own.sill + own.height / 2), front);
  }
});
