// A creator's own shapes in the kit's contract 2 (full-kit.ts) and the light of their glow (own-lights.ts).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import * as THREE from 'three';
import { kindDef } from './creator-kinds.ts';
import { drawnFull, fullKit, plainOutline } from './full-kit.ts';
import { solidsDef } from './source/stream-scene.ts';
import { lampLights, lampLit, ownLights, saidLights, shareSpots, shines } from './own-lights.ts';
import { buildKit } from '../gen-mesh/kit.mesh.ts';
import { MaterialLib } from '../gen-mesh/materials.ts';

const rev = 'a'.repeat(16);
const bytes = (r: object) => new TextEncoder().encode(JSON.stringify({ format: 'souls-entry/1', owner: 'thing', text: { card: 'a thing' }, ...r }));
const looked = (shape: object, more: object = {}, kind = 'mine:thing') => kindDef(`${kind}@${rev}`, bytes({ kind, geometry: { bounds_mm: [2000, 2000, 2000] }, looks: { shape, ...(more as { looks?: object }).looks }, ...Object.fromEntries(Object.entries(more).filter(([k]) => k !== 'looks')) }))!;
const args = (d: ReturnType<typeof looked>) => (d.def.make as unknown as { args: { v?: number; surfaces?: boolean; shapes: Record<string, unknown>[] } }).args;
const lib = new MaterialLib();
const meshes = (a: object) => { const out: THREE.Mesh[] = []; buildKit(a as never, { materials: lib, tint: (_t: unknown, c: string) => c } as never).traverse((o) => { if ((o as THREE.Mesh).isMesh) out.push(o as THREE.Mesh); }); return out; };
const ball = { kind: 'sphere', at: [0, 1000, 0], r: 300, color: '#ff3c00', glow: 600 };

test('a creator\'s own shapes get the whole kit; a record that says v: 1 keeps the old look', () => {
  assert.equal(drawnFull(undefined), true); assert.equal(drawnFull(1), false);
  const plain = looked({ v: 1, shapes: [ball] }), full = looked({ shapes: [ball] });
  assert.equal(args(plain).v, undefined); assert.equal(plain.def.components.lights, undefined); assert.equal(plain.shine, undefined);
  assert.equal(args(full).v, 2); assert.equal(args(full).surfaces, true);
  assert.notEqual(plain.def.hash, full.def.hash);
});
test('geometry parts get it too, and their holes are in metres', () => {
  const ring = [[-200, -200], [200, -200], [200, 200], [-200, 200]], outer = ring.map((p) => p.map((x) => x * 4));
  const d = kindDef(`mine:wall@${rev}`, bytes({ kind: 'mine:wall', geometry: { bounds_mm: [1600, 200, 1600], parts: [{ kind: 'extrude', at: [0, 0, 0], h: 200, polygon: outer, holes: [ring], material: 'stone' }] } }))!;
  assert.deepEqual(args(d).shapes[0].holes, [[[-0.2, -0.2], [0.2, -0.2], [0.2, 0.2], [-0.2, 0.2]]]);
  assert.ok(!d.def.name.endsWith('-box'));
});
test('the world\'s own kinds and the page\'s keep their look', () => {
  for (const kind of ['eden:thing', 'mars:thing']) {
    const d = looked({ shapes: [ball] }, {}, kind);
    assert.equal(args(d).v, undefined, kind); assert.equal(d.def.components.lights, undefined, kind);
    const boxes = solidsDef(`${kind}@${rev}`, [[0, 0, 500, 500, 0, 0, 1000]])!;
    assert.equal((boxes.make as unknown as { args: { v?: number } }).args.v, undefined, kind);
  }
});
test('a face whose number has no unit is left out, the shape and its other faces stay', () => {
  const faces = [{ side: 'front', text: 'THE SEA', lines: 3 }, { side: 'back', text: 'THE SEA' }];
  const d = kindDef(`mine:board@${rev}`, bytes({ kind: 'mine:board', geometry: { bounds_mm: [1000, 1000, 100], parts: [{ kind: 'box', at: [0, 500, 0], size: [1000, 1000, 100], material: 'wood', faces }] } }))!;
  assert.deepEqual(args(d).shapes[0].faces, [faces[1]]); assert.ok(!d.def.name.endsWith('-box'));
});
test('a coloured glow keeps its colour, metal shines, a wall has its hole, a board its words', () => {
  const glow = meshes(fullKit({ shapes: [{ kind: 'sphere', at: [0, 1, 0], r: 0.3, color: '#ff3c00', glow: 0.6 }] }))[0];
  assert.ok(glow.name.startsWith('kit:paint:') && (glow.material as THREE.MeshStandardMaterial).userData.kitGlowIntensity > 0);
  const metal = meshes(fullKit({ shapes: [{ kind: 'box', at: [0, 1, 0], size: [1, 1, 1], material: 'metal' }] }))[0];
  assert.ok((metal.material as THREE.MeshStandardMaterial).metalness > 0);
  const board = meshes(fullKit({ shapes: [{ kind: 'box', at: [0, 1, 0], size: [1, 1, 0.1], material: 'wood', faces: [{ side: 'front', text: 'THE SEA' }] }] }));
  assert.equal(board.length, 2);
  const loft = fullKit({ shapes: [{ kind: 'loft', at: [0, 0, 0], h: 2, polygon: [[-1, -1], [1, -1], [1, 1], [-1, 1]], top: [[-0.4, -0.4], [0.4, -0.4], [0.4, 0.4], [-0.4, 0.4]] }] }) as { v?: number };
  assert.equal(loft.v, 2);
});
test('what contract 2 refuses is drawn as before, an idle field is only left out', () => {
  const odd = { shapes: [{ kind: 'nothing-we-know', at: [0, 0, 0] }] };
  assert.equal(fullKit(odd), odd);
  const own = { v: 1, shapes: [{ kind: 'box', at: [0, 0, 0], size: [1, 1, 1] }] };
  assert.equal(fullKit(own), own);
  const idle = fullKit({ shapes: [{ kind: 'box', at: [0, 0, 0], size: [1, 1, 1], arc: 1 }] }) as { v?: number; shapes: Record<string, unknown>[] };
  assert.equal(idle.v, 2); assert.equal('arc' in idle.shapes[0], false);
});
test('a glow lights the ground in its colour, a pinprick does not, near ones are one light', () => {
  const one = ownLights([{ kind: 'sphere', at: [0, 1, 0], r: 0.3, color: '#ff0000', glow: 1 }])!;
  assert.equal(one.lights.length, 1); assert.equal(one.lights[0].color, '#ff0000'); assert.deepEqual(one.lights[0].at, [0, 1, 0]);
  assert.ok(one.lights[0].range > 5 && one.lights[0].range <= 14);
  assert.deepEqual(ownLights([{ kind: 'sphere', at: [0, 1, 0], r: 0.01, glow: 1 }])!.lights, []);
  assert.equal(ownLights([{ kind: 'box', at: [0, 1, 0], size: [1, 1, 1] }]), null);
  // a hanging strand shines from where it hangs, not from where its thing stands
  const strand = ownLights([{ kind: 'sweep', at: [0, 0, 0], path: [[2, 3, 0], [2, 1, 0]], r: 0.03, glow: 1 }])!;
  assert.deepEqual(strand.lights[0].at, [2, 1, 0]);
  // two dozen beads are not a floodlight
  assert.ok(ownLights(Array.from({ length: 24 }, (_, i) => ({ kind: 'sphere', at: [0.01 * i, 0.8, 0], r: 0.015, glow: 1 })))!.lights[0].range < 6);
  // two colours of neon are two lights, and beads are dimmer than a lamp's bulb
  assert.deepEqual(ownLights([{ kind: 'sphere', at: [0, 1, 0], r: 0.3, color: '#ff3c00', glow: 1 }, { kind: 'sphere', at: [0.7, 1, 0], r: 0.3, color: '#2070ff', glow: 1 }])!.lights.map((l) => l.color).sort(), ['#2070ff', '#ff3c00']);
  assert.ok(parseInt(ownLights([{ kind: 'sphere', at: [0, 1, 0], r: 0.05, color: '#ffffff', glow: 1 }])!.lights[0].color.slice(1, 3), 16) < 128);
  // a large thing that shines faintly lights softly
  assert.ok(parseInt(ownLights([{ kind: 'box', at: [0, 1, 0], size: [3, 3, 1], color: '#004000', glow: 1 }])!.lights[0].color.slice(3, 5), 16) < 100);
  // a hoop's light is on its rim, not in the empty middle
  assert.deepEqual(ownLights([{ kind: 'torus', at: [0, 1.4, 0], r: 0.35, r2: 0.05, glow: 1 }])!.lights[0].at, [0, 1.05, 0]);
  // what lights the grass is the brightest thing there: a dark paint's glow is drawn stronger, a bright one's as it is
  assert.deepEqual(['#29503a', '#2f6a58', '#84743e', '#8a8a70', '#ff3c00'].map((color) => ownLights([{ kind: 'sphere', at: [0, 1, 0], r: 0.3, color, glow: 1 }])!.gain), [8, 4, 2, 2, 1]);
  const row = Array.from({ length: 30 }, (_, i) => ({ kind: 'sphere', at: [i * 0.5, 2, 0], r: 0.15, glow: 1 }));
  assert.ok(ownLights(row)!.lights.length <= 8);
  assert.equal(ownLights([{ kind: 'sphere', at: [0, 1, 0], r: 0.3, glow: 1 }, { kind: 'sphere', at: [0.4, 1, 0], r: 0.3, glow: 1 }])!.lights.length, 1);
});
test('a lamp that is out lights nothing: its glow, its flame or the lamp itself put away by the looks table', () => {
  const table = [{ part: 'bulb', field: 'lit', do: 'glow', at: { true: 1000, false: 0 } }], fire = [{ part: 'fire', field: 'burning', do: 'flame', at: { true: 1000, false: 0 } }];
  assert.equal(shines(['bulb'], table, { lit: true }), true); assert.equal(shines(['bulb'], table, { lit: false }), false);
  assert.equal(shines([null], table, { lit: false }), true); assert.equal(shines(['bulb', 'other'], table, { lit: false }), true);
  assert.equal(shines(['fire'], fire, { burning: false }), false);
  const logs = ownLights([{ kind: 'cyl', at: [0, 0.2, 0], r: 0.4, h: 0.3, role: 'fire', color: '#4a3220' }], {}, fire)!;
  assert.match(logs.lights[0].color, /^#ff/); assert.equal(ownLights([{ kind: 'cone', at: [0, 1, 0], r: 0.3, h: 0.9, role: 'flame', glow: 0.001 }])!.parts[0], 'flame');
  // a brazier's fire reaches about as far as the library's fires, a great one further
  const reach = (r: number, h: number) => ownLights([{ kind: 'cone', at: [0, 1, 0], r, h, role: 'flame' }])!.lights[0].range;
  assert.ok(reach(0.35, 0.9) < 9 && reach(0.35, 0.9) > 6 && reach(1.5, 3) > 12, `${reach(0.35, 0.9)} ${reach(1.5, 3)}`);
  assert.deepEqual(logs.parts, ['fire']);
  // #12091: a flame on a wick lights the table it stands on, a glowing pinprick still lights nothing
  const wick = ownLights([{ kind: 'cone', at: [0, 0.1, 0], r: 0.012, h: 0.05, role: 'flame' }])!.lights[0];
  assert.ok(wick.range > 2.5 && wick.range < 3.5, JSON.stringify(wick)); assert.equal(wick.color, '#a6875f'); // paler than a fire: wood stays wood and skin skin
});
test('an uploaded model lights the ground as its record says; what is malformed is left out', () => {
  const model = `upload:1220${'b'.repeat(64)}`, lit = looked(undefined as never, { looks: { model, lights: [{ at: [0, 2400, 100], reach_mm: 6000, color: '#FFC566' }, { at: [0, 1], reach_mm: 1 }, null] } });
  assert.deepEqual(lit.def.components.lights, [{ at: [0, 2.4, 0.1], range: 6, color: '#ffc566', on: true }]);
  assert.equal(looked(undefined as never, { looks: { model } }).def.components.lights, undefined);
  assert.deepEqual(saidLights(Array.from({ length: 20 }, () => ({ at: [0, 0, 0], reach_mm: 90000 }))).map((l) => l.range), Array(8).fill(14));
});
test('at night what gives light is the brightest thing there, whatever its paint: dark, middle or pale', () => {
  const NIGHT = 1.65, linear = (c: string) => new THREE.Color(c), top = (c: THREE.Color) => Math.max(c.r, c.g, c.b);
  for (const color of ['#29503a', '#2f4164', '#84743e', '#6d8fd0', '#e8e2c0']) {
    const d = looked({ shapes: [{ kind: 'sphere', at: [0, 1000, 0], r: 300, color, glow: 1000 }] }), [light] = d.def.components.lights as { color: string }[];
    const glow = (meshes(args(d))[0].material as THREE.MeshStandardMaterial).emissiveIntensity * NIGHT * top(linear(color));
    assert.ok(glow > 0.3, `${color} shines ${glow.toFixed(2)}`);
    // the palest grass it can fall on gives back a third of it
    assert.ok(glow > top(linear(light.color)) / 3, `${color}: ${glow.toFixed(2)} against its light ${light.color}`);
  }
});
test('two shapes of one part that name two pivots are drawn in the full look, about the first', () => {
  const leaf = (x: number) => ({ kind: 'cyl', at: [x, 500, 0], r: 200, h: 100, role: 'lid', pivot: [x, 500, 0] });
  const d = args(looked({ shapes: [leaf(-300), leaf(300), { kind: 'extrude', at: [0, 0, 0], polygon: [[-400, -400], [400, -400], [0, 400]], h: 100, holes: [[[-50, -200], [50, -200], [0, -100]]] }] }));
  assert.equal(d.v, 2); assert.deepEqual(d.shapes.map((s: { pivot?: number[] }) => s.pivot), [[-0.3, 0.5, 0], undefined, undefined]);
});
test('#12100: a ring drawn in one line, or a first point said twice, does not put a whole thing back to the old look', () => {
  const round = (r: number, n = 12, from = 0): [number, number][] => Array.from({ length: n }, (_, i) => [r * Math.cos(from + (i * 2 * Math.PI) / n), r * Math.sin(from + (i * 2 * Math.PI) / n)]);
  const out = round(0.23), hole = round(0.12), ring = [...out, out[0], hole[0], ...hole.slice(1).reverse(), hole[0]];
  // wherever the line begins: on the outside, at the cut, or inside the hole
  for (const k of [0, 1, 7, 12, 13, 14, 20, 25]) {
    const cut = plainOutline([...ring.slice(k), ...ring.slice(0, k)]);
    assert.equal(cut.polygon.length, 12, `from ${k}`); assert.equal(cut.holes.length, 1); assert.equal(cut.holes[0].length, 12);
    assert.ok(cut.polygon.every((p) => Math.hypot(...p) > 0.2) && cut.holes[0].every((p) => Math.hypot(...p) < 0.13));
  }
  assert.deepEqual(plainOutline([[0, 0], [1, 0], [1, 1], [0, 0]]), { polygon: [[0, 0], [1, 0], [1, 1]], holes: [] });
  const a = fullKit({ shapes: [{ kind: 'extrude', at: [0, 1, 0], h: 0.05, polygon: ring, color: '#d9a441', glow: 0.1 }, { kind: 'extrude', at: [0, 2, 0], h: 0.1, polygon: [[0, 0], [1, 0], [1, 1], [0, 0]] }] }) as { v?: number; shapes: { holes?: unknown[] }[] };
  assert.equal(a.v, 2); assert.equal(a.shapes[0].holes?.length, 1); assert.equal(a.shapes[1].holes, undefined);
  // a line that truly crosses itself is no outline: that thing keeps the old look
  const eight = { shapes: [{ kind: 'extrude', at: [0, 1, 0], h: 0.1, polygon: [[0, 0], [1, 1], [1, 0], [0, 1]] }] }; assert.equal(fullKit(eight), eight);
});
test('#12100: in the old look a lit eye does not make the whole moving body shine', () => {
  const body = { kind: 'sphere', at: [0, 1, 0], r: 1, color: '#2f78b0', role: 'wheel' }, eye = { kind: 'sphere', at: [0.9, 1.2, 0], r: 0.1, color: '#ffcc66', role: 'wheel', glow: 0.6 };
  const lit = (m: THREE.Mesh) => (m.material as THREE.MeshStandardMaterial).emissiveIntensity > 0 && (m.material as THREE.MeshStandardMaterial).emissive.getHex() > 0;
  const two = meshes({ v: 1, shapes: [body, eye] }); assert.equal(two.length, 2);
  assert.deepEqual(two.map((m) => [lit(m), m.geometry.boundingSphere ?? (m.geometry.computeBoundingSphere(), m.geometry.boundingSphere!)].map((x) => (typeof x === 'boolean' ? x : (x as THREE.Sphere).radius < 0.5))), [[true, true], [false, false]]);
  // one paint, one mesh, as before, where all of it glows or none does; a flame and a screen stay whole
  for (const all of [[body, body], [eye, eye], [{ ...body, role: 'flame' }, { ...eye, role: 'flame' }], [{ ...body, role: 'screen' }, { ...eye, role: 'screen' }]]) assert.equal(meshes({ v: 1, shapes: all }).length, 1);
});

test('#12091: the library\'s lamps whose def names no light light by their flame or bulb, and go out with it', () => {
  const entry = (name: string) => kindDef(`eden:${name}@${rev}`, readFileSync(new URL(`../../../../content/kinds/lights/${name}.json`, import.meta.url)), true)!.def, lantern = entry('oil_lantern'), l = lampLights(lantern)!;
  assert.ok(l.lights.length === 1 && l.lights[0].range > 2.5 && l.lights[0].range < 3.5, JSON.stringify(l));
  assert.deepEqual([{}, { lit: true }, { lit: false }].map((state) => lampLit(lantern, l, state)), [false, true, false], 'as its entry has it: put out until somebody lights it');
  assert.equal(lampLights({ components: { light: { range: 5 } }, make: { args: { shapes: [{ kind: 'cone', at: [0, 1, 0], r: 0.1, h: 0.2, role: 'flame' }] } } }), null, 'one that names its light keeps it');
  assert.equal(lampLights({ make: { args: { shapes: [{ kind: 'box', at: [0, 1, 0], size: [0.4, 0.3, 0.02], role: 'screen', glow: 1 }] } } }), null, 'a screen is seen and lights nothing');
});
test('#12091: many small lamps on one spot give no more than one street lamp, and one that stands alone keeps all it has', () => {
  const lamp = (x: number, z: number, more: object = {}) => ({ x, z, base: 0, radius: 0.9, intensity: 0.8, color: '#a68d64', ...more }), linear = new THREE.Color('#a68d64').r;
  const at = (pools: ReturnType<typeof lamp>[], x: number, z: number) => pools.reduce((n, p) => n + p.intensity * linear * Math.exp(-((p.x - x) ** 2 + (p.z - z) ** 2) / p.radius ** 2), 0);
  const alone = [lamp(0, 0), lamp(5, 0)]; shareSpots(alone, 0.8); assert.deepEqual(alone.map((p) => p.intensity), [0.8, 0.8]);
  const heap = Array.from({ length: 40 }, (_, i) => lamp((i % 8) * 0.3, Math.floor(i / 8) * 0.3)); assert.ok(at(heap, 1, 0.6) > 3); shareSpots(heap, 0.8);
  for (const p of heap) assert.ok(at(heap, p.x, p.z) <= 0.8001, `${at(heap, p.x, p.z)}`);
  assert.ok(at(heap, 1, 0.6) > 0.5, 'and together they still light it');
  // four on a long table give way a little; one upstairs over them, and one full lamp alone, do not
  const table = [0, 0.7, 1.4, 2.1].map((x) => lamp(x, 0)), up = lamp(0.7, 0, { base: 3 }), full = lamp(9, 9, { color: '#ffffff' }); shareSpots([...table, up, full], 0.8);
  assert.equal(up.intensity, 0.8); assert.equal(full.intensity, 0.8); assert.ok(table.every((p) => p.intensity > 0.6));
});
