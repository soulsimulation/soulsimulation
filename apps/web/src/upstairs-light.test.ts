// Offline: node --test apps/web/src/upstairs-light.test.ts
// The night map is painted from above and one layer lights a whole storey, so the outside of a house glowed with the lamps
// in it (#11630). A lamp's pool now ends at the outline of the rooms on its storey.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { installNightLighting, type NightSource, PatternNightMap, ROOM_EDGE_GLSL, storeyLayers } from './WorldNightLights.ts';
import { housesOf, storeyRoom } from './world-env.ts';

const [, args, body] = /float edenRoomEdge\(([^)]*)\)\s*\{([\s\S]*?)\n\}/.exec(ROOM_EDGE_GLSL)!;
const fn = new Function('smoothstep', 'min', 'abs', ...args.split(',').map((a) => a.trim().split(' ')[1]), body) as (s: (a: number, b: number, x: number) => number, min: typeof Math.min, abs: typeof Math.abs, ...at: number[]) => number;
const edge = (x: number, z: number, hx: number, hz: number) => fn((a, b, v) => THREE.MathUtils.smoothstep(v, a, b), Math.min, Math.abs, x, z, hx, hz);
/** The map's points lie `grid` apart, the first at `from`; a surface reads between them. */
const read = (x: number, h: number, grid: number, from: number) => { const i = Math.floor((x - from) / grid), t = (x - from) / grid - i, at = (n: number) => edge(from + n * grid, 0, h, h); return at(i) * (1 - t) + at(i + 1) * t; };

test('nothing on the outer side of a house takes a lamp\'s light, a room\'s own walls take it all', () => {
  for (const grid of [0.2, 0.31, 0.36]) for (let from = -0.36; from < 0; from += 0.03) for (const h of [1.6, 2.5, 5.5]) {
    for (const out of [0.2, 0.25, 0.3, 0.6]) assert.ok(read(h + out, h, grid, from) < 0.12, `a ledge ${out} m out, half ${h}, points ${grid}`);
    assert.ok(read(h + 0.7, h, grid, from) < 0.01, 'the outer wall, which reads half a metre before it');
    assert.ok(read(h - 0.5, h, grid, from) > 0.95, 'the inner wall, which reads half a metre before it');
    assert.equal(edge(0, 0, h, h), 1, 'the middle of the floor');
  }
});
const world = (yaw: number, s = 1) => {
  const square = (w: number, d: number) => [[0, 0], [w, 0], [w, d], [0, d]]; let asked = 0;
  const rooms = [{ id: 'hall', kind: 'room', floor: 0, p: [-3, 0, -2], polygon: square(9, 9) }, { id: 'bed', kind: 'room', floor: 1, p: [-3, 3, -2], polygon: square(4, 4) }, { id: 'bath', kind: 'room', floor: 1, p: [1, 3, -2], polygon: square(2, 4) }, { id: 'balcony', kind: 'floor', floor: 1, p: [3, 3, -2], polygon: square(1, 4) }];
  const entities = new Map(['house', 'rock', 'far', 'broken'].map((def) => [def, { id: def, def }])), size: Record<string, number[]> = { house: [6, 5, 4], rock: [3, 1, 3], far: [6, 5, 4], broken: [6, 5, 4] };
  const m = { entities, resolvedDef: (d: string) => ({ size: { box: size[d] } }), worldPose: (e: unknown) => ({ x: (e as { id: string }).id === 'far' ? 900 : 10, y: 5, z: 20, yaw, s }), slotsOf: (e: unknown) => { asked++; if ((e as { id: string }).id === 'broken') throw Error('no'); return rooms; } };
  return { m, asked: () => asked };
};
test('the outline is that of all rooms on the lamp\'s storey, turned and scaled with the house; none on a balcony, on another floor or out of doors', () => {
  for (const [yaw, s] of [[0, 1], [0.7, 1], [-1.571, 2]]) {
    const { m, asked } = world(yaw, s), c = Math.cos(yaw), d = Math.sin(yaw), put = (x: number, y: number, z: number): [number, number, number] => [10 + (x * c + z * d) * s, 5 + y * s, 20 + (-x * d + z * c) * s], read = new WeakMap();
    const houses = housesOf(m, read, [{ x: 10, z: 20 }]); assert.deepEqual(houses.map((h) => h.id), ['house']); assert.equal(asked(), 2, 'only near things as big as a house');
    housesOf(m, read, [{ x: 10, z: 20 }]); assert.equal(asked(), 2, 'and once');
    const room = storeyRoom(houses, ...put(-2, 3, 1))!, [x, , z] = put(0, 3, 0); assert.ok(room);
    assert.ok(Math.abs(room.hx - 3 * s) < 1e-9 && Math.abs(room.hz - 2 * s) < 1e-9, `${room.hx} ${room.hz}`); assert.ok(Math.hypot(room.x - x, room.z - z) < 1e-9); assert.equal(room.yaw, yaw);
    assert.equal(storeyRoom(houses, ...put(3.4, 3, 0)), null, 'the balcony'); assert.equal(storeyRoom(houses, ...put(-2, 6, 1)), null, 'the roof'); assert.equal(storeyRoom(houses, ...put(40, 3, 0)), null, 'the street');
  }
  const none = world(0); assert.deepEqual(housesOf(none.m, new WeakMap(), []), []); assert.equal(none.asked(), 0, 'no lamp upstairs, nothing asked');
});
test('the map gets each lamp\'s outline, a lamp without one a boundless one; the shader reads upper layers before the surface, the ground\'s as before', () => {
  const map = new PatternNightMap(), at = { x: 0, z: 0, radius: 2, intensity: 1, color: '#fff' };
  map.setSources([at, { ...at, layer: 1, base: 3, room: { x: 1, z: 2, hx: 3, hz: 4, yaw: Math.PI / 2 } }], { x0: -50, z0: -50, x1: 50, z1: 50 });
  const g = (map as unknown as { geometry: THREE.InstancedBufferGeometry }).geometry, room = Array.from(g.getAttribute('room').array), turn = Array.from(g.getAttribute('turn').array);
  assert.deepEqual(room, [0, 0, 1e4, 1e4, 1, 2, 3, 4]); assert.ok(turn[0] === 1 && turn[1] === 0 && Math.abs(turn[2]) < 1e-6 && turn[3] === 1); map.dispose();
  installNightLighting(); const end = THREE.ShaderChunk.lights_fragment_end;
  assert.match(end, /edenNightLayer\(edenUv\+edenAhead,float\(edenI\),edenSole\)/); assert.match(end, /edenNightLayer\(edenUv,0\.0,edenSole\)/); assert.match(THREE.ShaderChunk.normal_fragment_begin, /vec3 nonPerturbedNormal = normal;/);
});

test('the roof over a lit storey stays dark where only one floor lights its layer; where storeys share one, all stays as it was', () => {
  const lamp = (x: number, base: number, room?: NightSource['room']): NightSource => ({ x, z: 0, radius: 3, halo: 6, intensity: 1, color: '#fff', base, layer: 1, room }), box = (x: number, yaw = 0) => ({ x, z: 0, hx: 3, hz: 3, yaw });
  const told = (...all: NightSource[]) => { storeyLayers(all); return all.map((s) => [s.layer, s.sole]); };
  assert.deepEqual(told(lamp(0, 3), lamp(2, 3.2)), [[1, true], [1, true]], 'one storey');
  assert.deepEqual(told(lamp(0, 3), lamp(0, 6)), [[1, true], [2, true]], 'two storeys, a layer each');
  assert.deepEqual(told(lamp(0, 3), lamp(0, 6), lamp(0, 9)).map((s) => s[1]).sort(), [false, false, true], 'three: two of them share');
  assert.deepEqual(told(lamp(0, 3, box(0)), lamp(6.4, 5, box(6.4))), [[1, true], [2, true]], 'houses side by side at different heights: a layer each, as before');
  const row = [lamp(0, 3, box(0)), lamp(6.4, 5, box(6.4)), lamp(12.8, 7, box(12.8))]; assert.deepEqual(told(...row).map((s) => s[1]), [true, true, true], 'also where two of them share one: each pool ends at its own walls');
  assert.deepEqual(told(lamp(0, 3, box(0)), lamp(0, 6, box(0)), lamp(0, 9, box(0)), lamp(6.4, 9, box(6.4))), [[1, false], [2, true], [1, false], [1, false]], 'one answer for houses that touch, for a point of the map holds light of both');
  const map = new PatternNightMap(), one = lamp(0, 3), two = { ...lamp(0, 3), sole: true }; map.setSources([one, two], { x0: -50, z0: -50, x1: 50, z1: 50 });
  const tint = (map as unknown as { geometry: THREE.InstancedBufferGeometry }).geometry.getAttribute('tint'); assert.ok(tint.getW(0) > 0); assert.equal(tint.getW(1), -tint.getW(0)); map.dispose();
  assert.match(THREE.ShaderChunk.lights_fragment_end, /if\(edenSole\)edenUpper\.rgb\*=edenUnderRoof/);
});
