// #10951: a double click on a building goes inside it, or before its door. The rooms are a real town's: one building of each
// of its fifteen kinds, as the stream names them (enter-building.sample.json). Its walls are drawn here from its rooms, open
// where its windows and doors are. Things a player made have no rooms: those are boxes with faces, seen from their front only.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { afterEach, beforeEach, test } from 'node:test';
import * as THREE from 'three';
import type { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { createWorldOrbitControls } from '../WorldNavigation.ts';
import { cameraGround } from '../WorldCameraGround.ts';
import { loadInside, WorldRtsCamera } from '../WorldRtsCamera.ts';
import { buildingOf, ENTER, enterBuilding, onWay, roomsOf, stands, throughDoor, type Building, type Entry, type Room } from './enter-building.ts';
import { choosing, type Body, type Click, type LandingWorld } from './landing.ts';
import type { MapNode } from './space-map/inputs.ts';
import type { V3 } from './place-shot.ts';

// The page thinks for a few milliseconds a picture. Here each look at the clock is 0.05 ms later: every picture does the same share on a fast machine and on a busy one.
const machine = performance.now; let ms = 0;
beforeEach(() => { ms = 0; performance.now = () => ms += .05; }); afterEach(() => { performance.now = machine; });

const DEG = Math.PI / 180, DESK = 16 / 9, PHONE = 390 / 844, HALF = Math.tan(22.5 * DEG);
const read = (f: string | URL) => new Map((JSON.parse(readFileSync(f, 'utf8')) as MapNode[]).map((n) => [n.id, n])), leaf = (k: string) => k.split('@')[0].split(':').pop()!;
const town = read(new URL('./enter-building.sample.json', import.meta.url));
const holds = (r: Room, x: number, z: number) => { let i = false; r.ring.forEach(([a, b], k) => { const [c, d] = r.ring[(k + 1) % r.ring.length]; if (b > z !== d > z && x < ((c - a) * (z - b)) / (d - b) + a) i = !i; }); return i; };
const roomAt = (rooms: readonly Room[], p: V3) => rooms.find((r) => p[1] > r.y0 && p[1] < r.y1 && holds(r, p[0], p[2])) ?? null;

/** A building's walls, floors, ceilings, a flat roof and its things, from its rooms; `ways` in it are open. */
function drawn(b: Building, bodies: Body[] = [], land = Math.min(...b.rooms.map((r) => r.y0)) - 0.1, tree: V3 | null = null): LandingWorld & { hit(from: V3, dir: V3): { d: number; normal: V3 | null } | null } {
  const top = Math.max(...b.rooms.map((r) => r.y1)) + 0.4, boxes = [...b.things.values()].flat(), shell = b.rooms.map((r) => r.ring);
  const cast = (from: V3, u: V3, far: number) => {
    let d = far, normal: V3 | null = null; const take = (t: number, n: V3 | null) => { if (t > 1e-4 && t < d) { d = t; normal = n; } };
    for (const [i, ring] of shell.entries()) { const r = b.rooms[i];
      ring.forEach(([a, z], k) => { const [c, e] = ring[(k + 1) % ring.length], ex = c - a, ez = e - z, det = u[0] * ez - u[2] * ex; if (Math.abs(det) < 1e-9) return; const t = ((a - from[0]) * ez - (z - from[2]) * ex) / det, s = ((a - from[0]) * u[2] - (z - from[2]) * u[0]) / det; if (s < 0 || s > 1) return;
        const x = from[0] + u[0] * t, y = from[1] + u[1] * t, w = from[2] + u[2] * t; if (y < r.y0 - 0.1 || y > r.y1 + 0.2) return;
        if (b.openings.some((o) => { const p = x - o.at[0], q = w - o.at[2]; return Math.abs(p * o.way[0] + q * o.way[2]) < 0.5 && Math.abs(-p * o.way[2] + q * o.way[0]) < o.half && y > o.y0 && y < o.y1; })) return;
        const l = Math.hypot(ex, ez), side = u[0] * ez - u[2] * ex > 0 ? -1 : 1; take(t, [(side * ez) / l, 0, (-side * ex) / l]); });
      if (Math.abs(u[1]) > 1e-9) for (const y of [r.y0, r.y1, ...(r.y1 + 0.5 > top ? [top] : [])]) { const t = (y - from[1]) / u[1]; if (t > 0 && holds(r, from[0] + u[0] * t, from[2] + u[2] * t)) take(t, [0, -Math.sign(u[1]), 0]); }
    }
    for (const x of boxes) { const c = Math.cos(x.yaw), s = Math.sin(x.yaw), px = from[0] - x.x, pz = from[2] - x.z, o = [px * c - pz * s, from[1], px * s + pz * c], v = [u[0] * c - u[2] * s, u[1], u[0] * s + u[2] * c], lo = [-x.hx, x.y0, -x.hz], hi = [x.hx, x.y1, x.hz]; let t0 = -Infinity, t1 = Infinity;
      for (let i = 0; i < 3; i++) { if (Math.abs(v[i]) < 1e-9) { if (o[i] < lo[i] || o[i] > hi[i]) t1 = -Infinity; continue; } const p = (lo[i] - o[i]) / v[i], q = (hi[i] - o[i]) / v[i]; t0 = Math.max(t0, Math.min(p, q)); t1 = Math.min(t1, Math.max(p, q)); } if (t0 <= t1 && t0 > 0) take(t0, null); }
    if (tree) { const px = from[0] - tree[0], py = from[1] - tree[1], pz = from[2] - tree[2], q = px * u[0] + py * u[1] + pz * u[2], disc = q * q - (px * px + py * py + pz * pz - 2.25); if (disc > 0) take(-q - Math.sqrt(disc), back(u)); }
    if (u[1] < 0) take((land - from[1]) / u[1], null);
    return d < far ? { d, normal } : null;
  };
  return { bodies, ground: () => land, solid: (f, u, far) => cast(f, u, far)?.d ?? null, hit: (f, u) => cast(f, u, 500) };
}
const back = (u: V3): V3 => [-u[0], -u[1], -u[2]], unit = (a: V3, b: V3): V3 => { const l = Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]); return [(b[0] - a[0]) / l, (b[1] - a[1]) / l, (b[2] - a[2]) / l]; };
function click(w: ReturnType<typeof drawn>, eye: V3, at: V3, aspect = DESK): Click { const u = unit(eye, at), h = w.hit(eye, u) ?? { d: 60, normal: null }; return { eye, yaw: Math.atan2(u[0], -u[2]), point: [eye[0] + u[0] * h.d, eye[1] + u[1] * h.d, eye[2] + u[2] * h.d], normal: h.normal, half: HALF, aspect }; }
/** What every landing holds: nobody in a wall, a thing or a body, a wall never at the nose, a person's height, level. */
function good(w: LandingWorld, e: Entry, floor: number, what: string) {
  const [x, y, z] = e.to.eye, over = y - floor; assert.ok(over > 1.45 && over < 1.75, `${what}: ${over.toFixed(2)} m over the floor`); assert.ok(e.to.pitch >= -8.01 * DEG && e.to.pitch <= 14.01 * DEG, `${what}: pitch`);
  assert.ok(stands(w, e.to.eye, 0.3, 0.95, 1.6), `${what}: the eye stands in something at ${[x, y, z].map((v) => v.toFixed(2))}`);
  const ahead = w.solid(e.to.eye, [Math.sin(e.to.yaw), 0, -Math.cos(e.to.yaw)], 9) ?? 9; assert.ok(ahead > 1.2, `${what}: a wall ${ahead.toFixed(2)} m before the nose`);
}
const box = (r: readonly Room[]) => { const p = r.flatMap((q) => q.ring), x = p.map((q) => q[0]), z = p.map((q) => q[1]), c: V3 = [(Math.min(...x) + Math.max(...x)) / 2, 0, (Math.min(...z) + Math.max(...z)) / 2]; return { c, r: Math.hypot(Math.max(...x) - c[0], Math.max(...z) - c[2]) }; };

/** The nodes without the rooms of the other buildings: only this one is drawn here, and a look may cross where they stand. */
const alone = (nodes: ReadonlyMap<string, MapNode>, all: readonly Room[], id: string) => { const others = new Set(all.filter((r) => r.building !== id).map((r) => r.id)); return new Map([...nodes].filter(([k]) => !others.has(k))); };
/** Every building of a world, clicked on each storey from four sides and on its roof, on a desktop and an upright phone. */
function everyBuilding(nodes: ReadonlyMap<string, MapNode>) {
  const all = roomsOf(nodes), table: Record<string, { buildings: number; clicks: number; inside: number; doorstep: number; none: number }> = {};
  for (const id of new Set(all.map((r) => r.building))) {
    const own = alone(nodes, all, id), b = buildingOf(own, all, id), w = drawn(b), { c, r } = box(b.rooms), kind = leaf(nodes.get(id)!.kind), t = (table[kind] ??= { buildings: 0, clicks: 0, inside: 0, doorstep: 0, none: 0 }), top = Math.max(...b.rooms.map((q) => q.y1)); t.buildings++;
    const ask = (what: string, from: V3, at: V3, aspect: number, storey: number | null) => {
      const k = click(w, from, at, aspect), e = enterBuilding({ click: k, world: w, nodes: own, thing: id }); t.clicks++; assert.notEqual(e, 'stay', what); if (!e || e === 'stay') { t.none++; return; }
      t[e.how === 'inside' ? 'inside' : 'doorstep']++; if (e.how !== 'inside') { good(w, e, w.ground(0, 0)!, what); return; }
      const room = roomAt(b.rooms, e.to.eye); assert.ok(room, `${what}: it says inside, and stands in no room`); assert.equal(room.id, e.room); good(w, e, room.y0, what);
      if (storey !== null) assert.equal(room.y0, storey, `${what}: another storey`);
    };
    for (const y of new Set(b.rooms.map((q) => q.y0))) for (let i = 0; i < 4; i++) { const a = i * 90 * DEG + 0.2; ask(`${kind} ${id}, storey at ${y.toFixed(1)}, side ${i}`, [c[0] + Math.sin(a) * (r + 12), y + 2.4, c[2] + Math.cos(a) * (r + 12)], [c[0], y + 1.5, c[2]], i % 2 ? PHONE : DESK, y); }
    ask(`${kind} ${id}, its roof`, [c[0] + 9, top + 25, c[2] + 6], [b.rooms[0].ring[0][0] * 0.3 + c[0] * 0.7, top, b.rooms[0].ring[0][1] * 0.3 + c[2] * 0.7], DESK, null);
  }
  return table;
}
test('every kind of building in the town: each storey from four sides and the roof give a room or a doorstep, never nothing', () => {
  const table = everyBuilding(town), rows = Object.values(table); assert.equal(rows.length, 15); assert.equal(rows.reduce((n, t) => n + t.none, 0), 0, JSON.stringify(table)); assert.ok(rows.every((t) => t.inside >= t.clicks * 0.9), JSON.stringify(table));
});
test('a whole recorded world (KEPT_NODES: its nodes as a file)', { skip: !process.env.KEPT_NODES }, () => { const table = everyBuilding(read(process.env.KEPT_NODES!)); console.table(table); assert.equal(Object.values(table).reduce((n, t) => n + t.none, 0), 0); });

// ---- one house of two storeys, 8 by 6 m: a hall and a kitchen below, a bedroom above, a door to the street (south) and windows
const node = (id: string, kind: string, parent: string | null, at: V3, more: Partial<MapNode> = {}): MapNode => ({ id, kind: `eden:${kind}`, parent, slot: null, pos: [at[0] * 1e6, at[1] * 1e6, at[2] * 1e6], rot: [2 ** 30, 0, 0, 0], ...more } as MapNode);
const oblong = (w: number, d: number) => [[-w * 500, -d * 500], [w * 500, -d * 500], [w * 500, d * 500], [-w * 500, d * 500]];
const windowAt = (id: string, room: string, x: number, z: number, turn: number) => node(id, 'window', room, [x, 0, z], { rot: [Math.round(Math.cos(turn / 2) * 2 ** 30), 0, Math.round(Math.sin(turn / 2) * 2 ** 30), 0], fields: { 8: 1000, 9: 1200, 10: 900 } } as Partial<MapNode>);
const house = (more: MapNode[] = [], own: Partial<MapNode> = {}) => new Map([node('world', 'place', null, [0, 0, 0]), node('land', 'ground', 'world', [0, 0, 0]), node('house', 'cottage', 'land', [0, 0, 0], own), node('f0', 'floor', 'house', [0, 0, 0]), node('f1', 'floor', 'house', [0, 0, 0]),
  node('hall', 'room', 'f0', [-2, 0.1, 0], { outline: oblong(3.8, 6), fields: { 9: 2600 }, doorways: [[-2000, 3100, 0, 1000, 2100], [0, 0, 90000, 900, 2100]] } as Partial<MapNode>), node('kitchen', 'room', 'f0', [2, 0.1, 0], { outline: oblong(3.8, 6), fields: { 9: 2600 } } as Partial<MapNode>),
  node('bedroom', 'room', 'f1', [0, 3, 0], { outline: oblong(7.8, 6), fields: { 9: 2600 } } as Partial<MapNode>), windowAt('up', 'bedroom', 2, 3, 0), windowAt('down', 'kitchen', 0, 3, 0), ...more].map((n) => [n.id, n]));
const place = (nodes: ReadonlyMap<string, MapNode>, bodies: Body[] = [], tree: V3 | null = null) => { const all = roomsOf(nodes), b = buildingOf(nodes, all, 'house'); return { nodes, all, b, w: drawn(b, bodies, 0, tree) }; };
const into = (p: ReturnType<typeof place>, eye: V3, at: V3, thing: string | null = 'house', aspect = DESK) => enterBuilding({ click: click(p.w, eye, at, aspect), world: p.w, nodes: p.nodes, thing });
const got = (e: ReturnType<typeof into>): Entry => { assert.ok(e && e !== 'stay', `an answer, not ${e}`); return e; };
const faces = (e: Entry): V3 => [Math.sin(e.to.yaw), 0, -Math.cos(e.to.yaw)];

test('an upstairs window gives the room upstairs, one below the room below, a wall the room behind it, the roof the topmost', () => {
  const p = place(house()), street: V3 = [1, 1.7, 16];
  for (const [what, at, room] of [['the window upstairs', [2, 4.5, 3], 'bedroom'], ['the wall upstairs', [-2, 4.4, 3], 'bedroom'], ['the window below', [2, 1.6, 3], 'kitchen'], ['the wall below', [-3.4, 1.4, 3], 'hall']] as [string, V3, string][]) { const e = got(into(p, street, at)); assert.equal(e.how, 'inside', what); assert.equal(e.room, room, what); good(p.w, e, p.b.rooms.find((r) => r.id === room)!.y0, what); }
  assert.equal(got(into(place(house([windowAt('behind', 'bedroom', 2, -3, Math.PI)])), [2, 4.5, 16], [2, 4.5, 3], null)).room, 'bedroom', 'a look in at a window and out at the next');
  assert.equal(into(place(house([windowAt('behind', 'bedroom', 2, -3, Math.PI), node('mill', 'mill', 'land', [2, 0, -30], { solids: [[0, 0, 2000, 2000, 0, 0, 9000, 0, 0]] } as Partial<MapNode>)])), [2, 4.5, 16], [2, 4.5, 3], 'mill'), null, 'a mill seen through both is the mill');
  const e = got(into(p, [3, 30, 9], [1, 6, 0])); assert.equal(e.room, 'bedroom'); assert.equal(got(into(p, [3, 30, 9], [1, 6, 0], null)).room, 'bedroom', 'the page does not say whose roof it is');
});
test('a tree or a cart before the wall is the tree or the cart; without one the wall is the house', () => {
  const p = place(house([node('tree', 'tree', 'land', [2, 0, 5])]), [], [2, 2.2, 5]); assert.equal(into(p, [2, 1.7, 16], [2, 1.7, 3], 'tree'), null); assert.equal(got(into(p, [-6, 1.7, 14], [-3.4, 1.7, 3])).room, 'hall');
});
test('a roof is the topmost room, also where the mouse is far over it: a gable, a chimney', () => {
  const p = place(house()); for (const thing of ['house', null]) { const c: Click = { eye: [6, 12, 14], yaw: 0, point: [0.5, 9.4, 0.5], normal: [0, 0, 1], half: HALF, aspect: DESK }; assert.equal(got(enterBuilding({ click: c, world: p.w, nodes: p.nodes, thing })).room, 'bedroom', `clicked: ${thing}`); }
});
test('what is under the mouse decides: a Soul, a fence, a bush or the ground before a house is not the house', () => {
  const p = place(house()), eye: V3 = [-3.4, 1.7, 14];
  for (const far of [0.3, 1, 2, 3]) {
    const at: V3 = [-3.4, 1.2, 3 + far], c: Click = { eye, yaw: 0, point: at, normal: [0, 0, 1], half: HALF, aspect: DESK };
    assert.equal(enterBuilding({ click: { ...c, soul: { at: [-3.4, 0, 3 + far], face: [0, 0, 1] } }, world: p.w, nodes: p.nodes, thing: null }), null, `a Soul ${far} m before the wall`);
    assert.equal(enterBuilding({ click: c, world: p.w, nodes: p.nodes, thing: null, wild: true }), null, `a tree ${far} m before the wall`);
    for (const nodes of [p.nodes, place(house([node('fence', 'fence', 'land', [-3.4, 0, 3 + far])])).nodes, null]) assert.equal(enterBuilding({ click: { ...c, thing: { center: [-3.4, 0.6, 3 + far - 0.05], radius: 0.8, front: null } }, world: p.w, nodes, thing: nodes?.has('fence') ? 'fence' : null }), null, `a fence ${far} m before the wall, ${nodes ? nodes.has('fence') ? 'known' : 'not known to the page' : 'no rooms known'}`);
    if (far >= 1) assert.equal(enterBuilding({ click: { ...c, point: [-3.4, 0.05, 3 + far], normal: far > 1.5 ? [0, 1, 0] : null }, world: p.w, nodes: p.nodes, thing: null }), null, `the ground ${far} m before the wall`);
  }
});
test('two houses that share a wall: the one that was clicked, by its wall and by its roof, whether the page names it or not', () => {
  const two = new Map(house()); for (const [k, n] of house()) if (!['world', 'land'].includes(k)) two.set(`b-${k}`, { ...n, id: `b-${k}`, parent: n.parent === 'land' ? 'land' : `b-${n.parent}`, ...(k === 'house' ? { pos: [7.8e6, 0, 0] } : {}) } as MapNode);
  const all = roomsOf(two), a = buildingOf(two, all, 'house'), b = buildingOf(two, all, 'b-house'), w = drawn({ rooms: [...a.rooms, ...b.rooms], openings: [...a.openings, ...b.openings], things: new Map() }, [], 0);
  for (const [x, id] of [[3.6, 'house'], [4.2, 'b-house']] as [number, string][]) for (const at of [[x, 1.4, 3], [x, 4.4, 3], [x, 6, 1]] as V3[]) for (const thing of [id, null]) {
    const e = got(enterBuilding({ click: click(w, at[1] > 5 ? [x, 25, 14] : [x, at[1], 14], at), world: w, nodes: two, thing })); assert.equal(all.find((r) => r.id === e.room)?.building, id, `${at} named ${thing}`); good(w, e, all.find((r) => r.id === e.room)!.y0, `${at}`);
  }
});
test('rooms and windows are known by what they are, not by what they are called', () => {
  const called = new Map([...house()].map(([k, n]) => [k, { ...n, kind: `player:${k.length}-thing@1` }])), p = place(called), q = place(house()); assert.deepEqual(p.all, q.all); assert.deepEqual(p.b.openings, q.b.openings);
  assert.equal(got(into(p, [1, 1.7, 16], [2, 4.5, 3])).room, 'bedroom');
});
test('Souls in the room are in the picture, and nobody is stood in', () => {
  const soul: Body = { at: [-3, 3, 1.8], face: [0, 0, 1] }, p = place(house(), [soul]), e = got(into(p, [2, 1.7, 16], [2, 4.5, 3])), d: V3 = [soul.at[0] - e.to.eye[0], 0, soul.at[2] - e.to.eye[2]], f = faces(e), l = Math.hypot(d[0], d[2]);
  assert.equal(e.room, 'bedroom'); assert.ok(l > 1 && (d[0] * f[0] + d[2] * f[2]) / l > Math.cos(Math.atan(HALF * DESK)), 'the Soul is in the picture');
});
test('a cupboard no camera fits in gives another room of the house; a hut of one such room its doorstep, facing the door', () => {
  const full = (id: string, w: number) => node(`${id}-shelf`, 'shelf', id, [0, 0, 0], { solids: [[0, 0, w * 500, 2900, 0, 0, 2200, 0, 0]] } as Partial<MapNode>);
  const e = got(into(place(house([full('kitchen', 3.6)])), [2, 1.7, 16], [3.4, 1.6, 3])); assert.equal(e.how, 'inside'); assert.equal(e.room, 'hall');
  const p = place(house([full('kitchen', 3.6), full('hall', 3.6), node('bedroom-shelf', 'shelf', 'bedroom', [0, 0, 0], { solids: [[0, 0, 3800, 2900, 0, 0, 2200, 0, 0]] } as Partial<MapNode>)])), d = got(into(p, [9, 1.7, 16], [3.4, 1.6, 3])), f = faces(d);
  assert.equal(d.how, 'doorstep'); good(p.w, d, 0, 'before the door'); assert.ok(d.to.eye[2] > 4.5, 'outside, on the street'); const to = unit(d.to.eye, [-2, d.to.eye[1], 3.1]); assert.ok(f[0] * to[0] + f[2] * to[2] > 0.98, 'facing the door');
});
test('out again: a window (upstairs too) and the front door lead out in front of them, looking away; the inner door to the next room; a wall nowhere', () => {
  const p = place(house());
  for (const [what, eye, at, x] of [['the window upstairs', [1, 4.6, -1], [2, 4.6, 3], 2], ['the window below', [2, 1.7, -1], [2, 1.6, 3], 2], ['the front door', [-2, 1.7, -1], [-2, 1.3, 3.1], -2]] as [string, V3, V3, number][]) { const e = got(into(p, eye, at, null)), f = faces(e); assert.equal(e.how, 'out', what); good(p.w, e, 0, what); assert.ok(e.to.eye[2] > 4.5 && Math.abs(e.to.eye[0] - x) < 2.5, `${what}: before it`); assert.ok(f[2] > 0.5, `${what}: away from the house`); }
  const e = got(into(p, [-3, 1.7, 0], [0.4, 1.4, 0], null)); assert.equal(e.how, 'inside'); assert.equal(e.room, 'kitchen');
  assert.ok(e.by && Math.abs(e.by[0]) < 0.4, 'the way there goes as far as the door');
  for (const [eye, at] of [[[-2, 1.7, -1], [-2, 1.3, 3.1]], [[1, 4.6, -1], [2, 4.6, 3]]] as [V3, V3][]) { const by = got(into(p, eye, at, null)).by; assert.ok(by && by[2] > 2.6 && by[2] < 3.4, `out: as far as the door or the window, not on to what is seen through it (${by})`); }
  const through = got(into(place(house([windowAt('behind', 'bedroom', 2, -3, Math.PI)])), [2, 4.5, 16], [2, 4.5, 3], null)).by; assert.ok(through && through[2] > 2.6 && through[2] < 3.4, 'in at a window, out at the next: as far as the first');
  assert.equal(into(p, [-2, 1.7, 0], [-2, 1.7, -3], null), 'stay'); assert.equal(into(p, [-2, 1.7, 1], [-2, 0.1, -1], null), null, 'the floor of the room one is in is a landing as anywhere');
});
test('a cellar under the land the camera cannot be in: the room over it', () => {
  const p = place(house([node('f-1', 'floor', 'house', [0, 0, 0]), node('cellar', 'room', 'f-1', [0, -2.8, 0], { outline: oblong(7.8, 6), fields: { 9: 2600 } } as Partial<MapNode>)])), e = enterBuilding({ click: { eye: [1, 1.7, 16], yaw: 0, point: [1, -0.4, 3.1], normal: [0, 0, 1], half: HALF, aspect: DESK }, world: p.w, nodes: p.nodes, thing: 'house' }); assert.ok(e && e !== 'stay' && e.how === 'inside'); assert.ok(e.to.eye[1] > 1.4);
});
test('chosen a slice a frame, the answer is the same one, and the rooms are read once', () => {
  let reads = 0; const p = place(house()), nodes = new Map(p.nodes); nodes.values = () => { reads++; return Map.prototype.values.call(nodes) as ReturnType<typeof nodes.values>; };
  for (const [eye, at] of [[[1, 1.7, 16], [2, 4.5, 3]], [[3, 30, 9], [1, 6, 0]], [[1, 4.6, -1], [2, 4.6, 3]]] as [V3, V3][]) {
    const c = click(p.w, eye, at), memo = new Map<string, unknown>(), next = choosing(p.w, (w) => enterBuilding({ click: c, world: w, nodes, thing: null, memo }), 0); reads = 0;
    let got = next(), slices = 1; for (; !got && slices < 9999; slices++) got = next(); assert.ok(got && slices > 5, `${slices} slices`); assert.equal(reads, 2, 'the rooms once and the house once');
    assert.deepEqual(got.chosen, enterBuilding({ click: c, world: p.w, nodes: p.nodes, thing: null }));
  }
});
test('when the time to choose is over the search ends soon, with the best so far or none, never with a bad place', () => {
  // six rooms full of shelves: the longest search there is
  const full = ['hall', 'kitchen', 'bedroom'].map((id) => node(`${id}-shelf`, 'shelf', id, [0, 0, 0])), p = place(house(full)), wall: LandingWorld = { ...p.w, solid: (a, u, far) => (u[1] === -1 && a[2] < 3 ? 0.2 : p.w.solid(a, u, far)) };
  const run = (world: LandingWorld, limit: number) => { let rays = 0; const memo = new Map<string, unknown>(), c = click(p.w, [1, 1.7, 16], [2, 4.5, 3]), next = choosing({ ...world, solid: (a, u, far) => { rays++; return world.solid(a, u, far); } }, (w) => enterBuilding({ click: c, world: w, nodes: p.nodes, thing: null, memo }), 0, () => true, limit); let got = next(), before = rays; for (let i = 0; !got && i < 9999; i++) { before = rays; got = next(); } assert.ok(got); return { at: got.chosen, last: rays - before, rays }; };
  const whole = run(wall, Infinity), cut = run(wall, -1); assert.ok(cut.rays < whole.rays / 2 && cut.last < 80, `${cut.rays} of ${whole.rays} rays, ${cut.last} in the last slice`);
  const at = run(p.w, -1).at; if (at && at !== 'stay') good(p.w, at, at.how === 'inside' ? p.b.rooms.find((r) => r.id === at.room)!.y0 : 0, 'cut short');
});
test('a house seen through both windows of the one before it is the one that was clicked', () => {
  const p = place(house([windowAt('behind', 'bedroom', 2, -3, Math.PI), node('barn', 'barn', 'land', [2, 0, -24]), node('bf', 'floor', 'barn', [0, 0, 0]), node('loft', 'room', 'bf', [0, 0.1, 0], { outline: oblong(9, 7), fields: { 9: 3000 } } as Partial<MapNode>)]));
  const e = got(enterBuilding({ click: { ...click(p.w, [2, 6, 16], [2, 4.4, 3]), point: [2, 1.6, -20.3], normal: [0, 0, 1] }, world: p.w, nodes: p.nodes, thing: 'barn' })); assert.equal(e.how, 'inside'); assert.equal(e.room, 'loft');
});
test('a dome\'s glass, a thing of its own round a room, leads into that room; a tree by the wall does not', () => {
  const more = [node('glass', 'glass', 'land', [0, 0, 0]), node('tree', 'tree', 'land', [6, 0, 5])], ask = (p: ReturnType<typeof place>, thing: string, center: V3, radius: number) => enterBuilding({ click: { ...click(p.w, [16, 7, 16], [6, 4, 5]), thing: { center, radius, front: null } }, world: p.w, nodes: p.nodes, thing });
  const e = got(ask(place(house(more)), 'glass', [0, 2.5, 0], 6)); assert.equal(e.how, 'inside'); assert.equal(ask(place(house(more), [], [6, 4, 5]), 'tree', [6, 4, 5], 1.5), null);
});
test('nobody is set down in a house that goes about', () => { assert.equal(into(place(house()), [2, 1.7, 16], [2, 1.6, 3]) === null, false); const nodes = house([], { course: new Uint8Array(1) } as Partial<MapNode>); assert.equal(roomsOf(nodes).length, 0); });

// ---- things a player made: only drawn. A drawn face stops a ray from its front alone.
type Block = readonly [x: number, y: number, z: number, w: number, h: number, d: number];
const mesh = ([x, y, z, w, h, d]: Block, side: THREE.Side = THREE.FrontSide) => { const m = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), new THREE.MeshBasicMaterial({ side })); m.position.set(x, y + h / 2, z); return m; };
function scene(meshes: THREE.Mesh[]) {
  const all = new THREE.Group(), land = new THREE.Mesh(new THREE.PlaneGeometry(400, 400).rotateX(-Math.PI / 2), new THREE.MeshBasicMaterial()); all.add(land, ...meshes); all.updateMatrixWorld(true); const ray = new THREE.Raycaster();
  const cast = (f: V3, u: V3, far: number) => { ray.set(new THREE.Vector3(...f), new THREE.Vector3(...u)); ray.far = far; return ray.intersectObject(all, true)[0] ?? null; };
  return { all, land, bodies: [], ground: () => 0, solid: (f: V3, u: V3, far: number) => cast(f, u, far)?.distance ?? null, hit: (f: V3, u: V3) => { const h = cast(f, u, 500); return h && { d: h.distance, normal: h.object === land ? null : (h.face!.normal.toArray() as unknown as V3) }; } };
}
const ask = (w: ReturnType<typeof scene>, eye: V3, at: V3) => enterBuilding({ click: click(w as unknown as ReturnType<typeof drawn>, eye, at), world: w, nodes: null, thing: null });
/** Four walls of planks 0.1 m thick, one with a gap, and a roof. */
const shed = (w: number, d: number, h: number, gap: number): THREE.Mesh[] => [mesh([0, 0, -d / 2, w, h, 0.1]), mesh([-w / 2, 0, 0, 0.1, h, d]), mesh([w / 2, 0, 0, 0.1, h, d]), mesh([0, h, 0, w + 0.4, 0.1, d + 0.4]), ...(gap ? [mesh([-(w + gap) / 4, 0, d / 2, (w - gap) / 2, h, 0.1]), mesh([(w + gap) / 4, 0, d / 2, (w - gap) / 2, h, 0.1])] : [mesh([0, 0, d / 2, w, h, 0.1])])];
test('a shed a player built of planks: a wall and the roof lead inside; one with an open front too', () => {
  for (const [what, m] of [['a shed with a door', shed(5, 4, 2.6, 1)], ['a shop open to the street', shed(5, 4, 2.6, 5)]] as [string, THREE.Mesh[]][]) for (const [from, at] of [[[9, 3, 9], [2.4, 1.3, 0.5]], [[4, 14, 9], [0.5, 2.7, 0]]] as [V3, V3][]) {
    const w = scene(m), e = got(ask(w, from, at)); assert.equal(e.how, 'inside', what); good(w, e, 0, what); assert.ok(Math.abs(e.to.eye[0]) < 2.5 && Math.abs(e.to.eye[2]) < 2, `${what}: within its walls`); }
});
/** Whether a point lies in one of the drawn blocks, by their measures and not by rays. */
const within = (m: THREE.Mesh[], [x, y, z]: V3, by = 0.2) => m.some((b) => { const g = (b.geometry as THREE.BoxGeometry).parameters, p = b.position; return Math.abs(x - p.x) < g.width / 2 + by && Math.abs(y - p.y) < g.height / 2 + by && Math.abs(z - p.z) < g.depth / 2 + by; });
test('an eye in a solid thing is found out, though its faces stop no ray from inside', () => {
  const m = [mesh([0, 0, 0, 8, 2.8, 2.4])], w = scene(m); assert.ok(within(m, [1, 1.6, 0.3])); assert.equal(stands(w, [1, 1.6, 0.3], 0.35, 1, 1.6), false); assert.equal(stands(w, [1, 1.6, 4], 0.35, 1, 1.6), true);
  // a crate that fills half a shed: whoever comes in stands in the other half
  const c = [...shed(6, 5, 2.6, 1), mesh([-1.6, 0, 0, 2.6, 2.2, 4.6])], s = scene(c); for (const [from, at] of [[[9, 3, 9], [2.9, 1.3, 0.5]], [[-9, 3, 5], [-2.9, 1.3, 0.5]], [[4, 14, 9], [-1, 2.7, 0]]] as [V3, V3][]) { const e = got(ask(s, from, at)), what = String(from); assert.equal(e.how, 'inside', what); assert.ok(!within(c, e.to.eye), `in a thing at ${e.to.eye}`); good(s, e, 0, 'beside the crate'); }
});
test('never into a solid block, a closed box, a hut too small, under a crown or a bare canopy: these are landed before', () => {
  const crown = [mesh([0, 0, 0, 0.4, 3, 0.4]), mesh([0, 2.6, 0, 5, 3, 5])], canopy = [...[[-2, -2], [2, -2], [-2, 2], [2, 2]].map(([x, z]) => mesh([x, 0, z, 0.1, 2.6, 0.1])), mesh([0, 2.6, 0, 5, 0.1, 5])];
  for (const [what, m, h] of [['a solid block', [mesh([0, 0, 0, 8, 2.8, 2.4])], 2.8], ['a box with faces on both sides', [mesh([0, 0, 0, 8, 2.8, 2.4], THREE.DoubleSide)], 2.8], ['a shed without a door', shed(5, 4, 2.6, 0), 2.7], ['a hut of 1 by 1 m', shed(1, 1, 2.3, 0.8), 2.4], ['a kennel', shed(3, 3, 1.4, 1), 1.5], ['a tree', crown, 5.6], ['a canopy on posts', canopy, 2.7]] as [string, THREE.Mesh[], number][])
    for (const at of [[0.2, h * 0.6, 0.4], [0.2, h, 0.2]] as V3[]) { const w = scene(m), u = unit([7, h + 4, 9], at); if (!w.hit([7, h + 4, 9], u)?.normal) continue; assert.equal(ask(w, [7, h + 4, 9], at), null, what); }
});

// ---- the way in, with the page's own camera
test('a double click before the way into buildings is there lands before the house, as before; the next one goes in', async () => {
  const from: V3 = [1.8, 1.7, 9], at: V3 = [1.8, 1.4, 2], fly = () => { const { rts, camera, frame, light, end } = page(scene(shed(5, 4, 2.6, 1)), from, at, hut); try { frame(); frame(); rts.flyToPointer({ clientX: 800, clientY: 450 }); for (let n = 0; n < 240; n++) frame(); assert.equal(light(), 1); return camera.position.clone(); } finally { end(); } };
  const p = fly(); assert.ok(p.distanceTo(new THREE.Vector3(...from)) > 1 && Math.abs(p.z) > 2 && p.y > 1.2 && p.y < 2.2, `before it: ${p.toArray()}`);
  await loadInside(); const q = fly(); assert.ok(Math.abs(q.x) < 2.4 && Math.abs(q.z) < 1.9, `in it: ${q.toArray()}`);
});
function page(s: ReturnType<typeof scene>, from: V3, at: V3, nodes: ReadonlyMap<string, MapNode> | null, reduced = false) {
  const doc = Object.assign(new EventTarget(), { defaultView: new EventTarget(), activeElement: null, hidden: false, querySelector: () => null });
  const canvas: any = Object.assign(new EventTarget(), { ownerDocument: doc, style: {} as Record<string, string>, dataset: {}, clientWidth: 1600, clientHeight: 900, getRootNode: () => doc, focus() {}, blur() {}, setPointerCapture() {}, releasePointerCapture() {}, hasPointerCapture: () => false, getBoundingClientRect: () => ({ left: 0, top: 0, width: 1600, height: 900 }) });
  cameraGround.bindGround(() => 0, () => 0); const camera = new THREE.PerspectiveCamera(45, 16 / 9, 0.1, 2400); camera.position.set(...from); camera.lookAt(...at); camera.updateMatrixWorld();
  const controls: OrbitControls = createWorldOrbitControls(camera, canvas, new THREE.Vector3(...at), { mode: 'manual', navigation: 'orbit', lifecycle: '' }), root = new THREE.Scene(); root.add(s.all);
  const rts = new WorldRtsCamera(canvas, camera, { controls: () => controls, mode: () => 'manual', takeOver() {}, scene: () => root, pickRoots: () => [s.all], extent: () => [-200, -200, 200, 200], reducedMotion: () => reduced, nodes: () => nodes });
  const frame = () => { rts.update(1 / 60); controls.update(); rts.afterControls(); const up = cameraGround.apply(camera, root); if (up > 0) rts.raised(up); camera.updateMatrixWorld(); }, light = () => { const m = /brightness\(([\d.]+)\)/.exec(canvas.style.filter ?? ''); return m ? Number(m[1]) : 1; };
  return { rts, camera, frame, light, end: () => { rts.dispose(); controls.dispose(); cameraGround.bindGround(undefined); } };
}
/** The shed above as a building of the world's own, with its door in the front. */
const hut = new Map([node('world', 'place', null, [0, 0, 0]), node('land', 'ground', 'world', [0, 0, 0]), node('house', 'cabin', 'land', [0, 0, 0]), node('f0', 'floor', 'house', [0, 0, 0]), node('one', 'room', 'f0', [0, 0, 0], { outline: oblong(4.9, 3.9), fields: { 9: 2600 }, doorways: [[0, 2000, 0, 1000, 2100]] } as Partial<MapNode>)].map((n) => [n.id, n]));
test("#11104: out of Broadcast's 58 degrees one lands in a building as from the page's 45, the lens one has there", () => {
  for (const [from, at] of [[[1.5, 1.7, 9], [0, 1.2, 0]], [[3, 7, 14], [0, 1.1, 2]], [[1.5, 1.7, 9], [0, 0.1, -0.5]], [[0.8, 1.6, -1.2], [0, 1.4, 2.1]], [[1.8, 1.6, 1.2], [-1.6, 0.05, -0.6]]] as [V3, V3][]) {
    const ends = [45, 58].map((lens) => { const { rts, camera, frame, end } = page(scene(shed(5, 4, 2.6, 1)), from, at, hut); try { camera.fov = lens; camera.updateProjectionMatrix(); frame(); frame(); rts.flyToPointer({ clientX: 800, clientY: 450 }); for (let n = 0; n < 240; n++) frame(); return [...camera.position.toArray(), ...camera.quaternion.toArray()].map((v) => Math.round(v * 1e4)); } finally { end(); } });
    assert.deepEqual(ends[1], ends[0], `from ${from} to ${at}`);
  }
});
test('an open door is flown through in the light, in and out, on foot and from above; shut, or from behind the house, the picture goes dark', () => {
  const shut = mesh([0, 0, 2, 1, 2.6, 0.1]);
  for (const [what, from, at, more, inTheLight, ends] of [
    ['in by the door', [1.5, 1.7, 9], [0, 1.2, 0], [], true, true], ['the wall beside the door', [3, 1.7, 9], [1.8, 1.4, 2], [], true, true], ['from above', [3, 7, 14], [0, 1.1, 2], [], true, true],
    ['out by the door', [0.8, 1.6, -1.2], [0, 1.4, 2.1], [], true, false], ['shut', [1.5, 1.7, 9], [0, 1.2, 2], [shut], false, true], ['from behind', [1, 1.7, -9], [0.5, 1.4, -2], [], false, true],
  ] as [string, V3, V3, THREE.Mesh[], boolean, boolean][]) {
    const m = [...shed(5, 4, 2.6, 1), ...more], s = scene(m), { rts, camera, frame, light, end } = page(s, from, at, hut);
    try {
      frame(); frame(); rts.flyToPointer({ clientX: 800, clientY: 450 }); let least = 1, step = 0, turn = 0, was = camera.position.clone(), looks = camera.getWorldDirection(new THREE.Vector3());
      for (let n = 0; n < 240; n++) { frame(); const p = camera.position, l = camera.getWorldDirection(new THREE.Vector3()); least = Math.min(least, light()); if (light() > 0) assert.ok(!within(m, p.toArray() as V3, 0.1), `${what}: in the wall at ${p.toArray()}`); step = Math.max(step, p.distanceTo(was)); turn = Math.max(turn, l.angleTo(looks)); was = p.clone(); looks = l; }
      const inside = Math.abs(was.x) < 2.4 && Math.abs(was.z) < 1.9; assert.equal(inside, ends, `${what}: ends at ${was.toArray()}`); assert.equal(light(), 1, what);
      if (inTheLight) { assert.equal(least, 1, `${what}: never dark`); assert.ok(step < 0.6 && turn < 9 * DEG, `${what}: no leap (${step.toFixed(2)} m, ${(turn / DEG).toFixed(1)} degrees in one frame)`); } else assert.ok(least < 0.1, `${what}: dark`);
    } finally { end(); }
  }
});
test('a car, a tent, a building half built: into the tent or before it, before the others; never in a wall', () => {
  const car = [mesh([0, 0.3, 0, 1.8, 0.7, 4.2]), mesh([0, 1, -0.2, 1.6, 0.6, 2])];
  const cloth = (side: number) => { const m = new THREE.Mesh(new THREE.PlaneGeometry(3.4, 3.6), new THREE.MeshBasicMaterial({ side: THREE.DoubleSide })); m.rotation.set(-Math.PI / 2, side * 0.95, 0, 'ZYX'); m.position.set(side * 0.95, 1.35, 0); return m; };
  const half = [mesh([0, 0, -2, 5, 2.6, 0.1]), mesh([-2.5, 0, 0, 0.1, 2.6, 4]), mesh([2.5, 0, 0, 0.1, 1.2, 4])];
  for (const [what, m, at, may] of [['a car', car, [0.2, 0.8, 0.3], false], ['a tent', [cloth(1), cloth(-1)], [0.9, 1.4, 0.2], true], ['half built', half, [0.4, 1.5, -1.9], false]] as [string, THREE.Mesh[], V3, boolean][]) for (const from of [[7, 1.7, 7], [6, 7, 8]] as V3[]) {
    const s = scene(m), e = ask(s, from, at); if (!may) assert.equal(e, null, what); if (e && e !== 'stay') good(s, e, 0, what);
    const { rts, camera, frame, light, end } = page(s, from, at, null); try { frame(); frame(); rts.flyToPointer({ clientX: 800, clientY: 450 }); for (let n = 0; n < 200; n++) frame(); const p = camera.position.toArray() as V3; assert.equal(light(), 1, what); assert.ok(p[1] > 1.3 && p[1] < 4 && stands(s, p, 0.2, 0.9, 1.6), `${what} from ${from}: ends at ${p}`); } finally { end(); }
  }
});
test('a building taken away on the way, or while it is dark: the light comes back and the flight ends', () => {
  for (const [from, at, when] of [[[1, 1.7, -9], [0.5, 1.4, -2], 5], [[1, 1.7, -9], [0.5, 1.4, -2], 31], [[1.5, 1.7, 9], [0, 1.2, 0], 20]] as [V3, V3, number][]) {
    const m = shed(5, 4, 2.6, 1), s = scene(m), nodes = new Map(hut), { rts, camera, frame, light, end } = page(s, from, at, nodes);
    try { frame(); frame(); rts.flyToPointer({ clientX: 800, clientY: 450 }); for (let n = 0; n < 200; n++) { if (n === when) { for (const b of m) s.all.remove(b); nodes.clear(); } frame(); } const p = camera.position.clone(); assert.equal(light(), 1, `at frame ${when}`); assert.ok(p.toArray().every(Number.isFinite) && p.y > 1.3 && p.y < 2.2, `${p.toArray()}`); for (let n = 0; n < 30; n++) frame(); assert.ok(camera.position.distanceTo(p) < 0.01, 'and stays'); } finally { end(); }
  }
});
test('a door that shuts on the way: no flight through its leaf, the short dark and the room', () => {
  for (const [from, at, inside] of [[[1.5, 1.7, 9], [0, 1.2, 0], true], [[0.8, 1.6, -1.2], [0, 1.4, 2.1], false]] as [V3, V3, boolean][]) {
    const m = shed(5, 4, 2.6, 1), leaf = mesh([0, 0, 2, 1, 2.6, 0.1]), s = scene(m), { rts, camera, frame, light, end } = page(s, from, at, hut);
    try { frame(); frame(); rts.flyToPointer({ clientX: 800, clientY: 450 }); let least = 1; for (let n = 0; n < 240; n++) { if (n === 4) { s.all.add(leaf); s.all.updateMatrixWorld(true); } frame(); least = Math.min(least, light()); if (light() > 0) assert.ok(!within(n < 4 ? m : [...m, leaf], camera.position.toArray() as V3, 0.05), `in the light through the leaf at ${camera.position.toArray()}`); } assert.ok(least < 0.1, 'dark'); assert.equal(light(), 1); const p = camera.position; assert.equal(Math.abs(p.x) < 2.4 && Math.abs(p.z) < 1.9, inside); } finally { end(); }
  }
});
test('from far and at a slant: every step of the way that is flown was asked for, so none crosses a wall', () => {
  const m = shed(5, 4, 2.6, 1), s = scene(m); let ways = 0; const free = (a: V3, b: V3) => { const l = Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]); if (l < 1e-6) return true; const u = unit(a, b); return s.solid(a, u, l) === null && s.solid(b, back(u), l) === null; };
  for (let x = -60; x <= 60; x += 4) for (const z of [2.8, 4, 7, 14, 30, 60]) for (const y of [1.7, 9]) for (const to of [[-1.6, 1.6, -1], [1.6, 1.6, 0.9]] as V3[]) { const way = throughDoor(s, hut, [x, y, z], to); if (!way) continue; ways++; for (let i = 0; i + 1 < way.path.length; i++) assert.ok(free(way.path[i], way.path[i + 1]), `from ${[x, y, z]}: step ${i}`); }
  assert.ok(ways > 40, `${ways} ways`);
  // a thin post on the bend itself, which the straight line between the places before and after it misses
  const from: V3 = [-40, 9, 12], to: V3 = [-1.6, 1.6, -1], way = throughDoor(s, hut, from, to); assert.ok(way);
  const bend = way.path.map((p, i) => { const a = way.path[i - 1], b = way.path[i + 1]; return a && b && i % 2 ? Math.hypot(p[0] - (a[0] + b[0]) / 2, p[2] - (a[2] + b[2]) / 2) : 0; }), i = bend.indexOf(Math.max(...bend)); assert.ok(bend[i] > 0.06, `${bend[i]} m`);
  const [x, y, z] = way.path[i], post = scene([...m, mesh([x, y - 0.1, z, 0.03, 0.2, 0.03])]); assert.equal(throughDoor(post, hut, from, to), null, 'a post on the bend');
});
test('a scattered tree with a cover like a roof is no room: landed before, as any tree', () => {
  for (const wild of [false, true]) { const m = shed(5, 4, 2.6, 1); for (const b of m) b.userData.scatter = wild; const s = scene(m), { rts, camera, frame, end } = page(s, [9, 3, 9], [2.4, 1.3, 0.5], null); try { frame(); frame(); rts.flyToPointer({ clientX: 800, clientY: 450 }); for (let n = 0; n < 150; n++) frame(); const p = camera.position; assert.equal(Math.abs(p.x) < 2.5 && Math.abs(p.z) < 2, !wild, `wild ${wild}: ${p.toArray()}`); } finally { end(); } }
});
test('no way through a door somebody stands in, nor a long way round; the way ends where it should, looking as it should', () => {
  const s = scene(shed(5, 4, 2.6, 1)), from: V3 = [1.5, 1.7, 9], to: V3 = [-1, 1.6, -1], way = throughDoor(s, hut, from, to); assert.ok(way);
  assert.equal(throughDoor({ ...s, bodies: [{ at: [0, 0, 2], face: [0, 0, 1] }] }, hut, from, to), null, 'a Soul in the door');
  assert.equal(throughDoor(s, hut, [0, 1.7, -4], to), null, 'round the house'); assert.equal(throughDoor(s, hut, from, [4, 1.7, 9]), null, 'both outside');
  const a = { yaw: 0.2, pitch: 0 }, b = { yaw: 2.5, pitch: ENTER.pitch }, first = onWay(way, a, b, 0), last = onWay(way, a, b, 1); assert.deepEqual([first.eye, first.yaw].flat().map((v) => +v.toFixed(6)), [...from, 0.2]); assert.deepEqual([last.eye, last.yaw, last.pitch].flat().map((v) => +v.toFixed(6)), [...to, 2.5, +ENTER.pitch.toFixed(6)]);
});
test('the way in: on toward the wall, dark before it, light in the room; no frame in the wall, at once with reduced motion, also with a second click on the way', () => {
  for (const [reduced, again] of [[false, 0], [true, 0], [false, 12]] as [boolean, number][]) {
    const s = scene(shed(5, 4, 2.6, 1)), { rts, camera, frame, light, end } = page(s, [12, 4, 9], [2.5, 1.3, 0.3], null, reduced);
    try {
      frame(); frame();
      rts.flyToPointer({ clientX: 800, clientY: 450 }); let dark = false, n = 0, was = camera.position.clone();
      for (; n < 120; n++) { if (n && n === again) rts.flyToPointer({ clientX: 800, clientY: 450 });  // a second double click on the way
        frame(); const p = camera.position, within = Math.abs(p.x) < 2.5 && Math.abs(p.z) < 2; if (p.distanceTo(was) > 1.5) { assert.ok(reduced || light() < 0.2, `a leap in the light (${light()})`); dark = true; assert.ok(within, 'the leap ends in the room'); } if (light() > 0) assert.ok(s.solid(p.toArray(), [0, 1, 0], 9) !== null === within && Math.abs(Math.abs(p.x) - 2.5) > 0.3, `in the wall at ${p.toArray()}`); was = p.clone(); }
      assert.ok(dark); assert.ok(Math.abs(was.y - ENTER.eye) < 0.05 && Math.abs(was.x) < 2.2 && Math.abs(was.z) < 1.7, `ends in the room: ${was.toArray()}`); assert.equal(light(), 1);
    } finally { end(); }
  }
});
