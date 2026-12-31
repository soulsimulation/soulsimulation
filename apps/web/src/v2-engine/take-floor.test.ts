// Where a sitter's feet rest, read from what is drawn (#11278).
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { CHARACTER_WIRE } from '../../../../mars/viewer/app/engine-view/character-wire.ts';
import type { HumanViews } from '../../../../mars/viewer/app/engine-view/humans.ts';
import { templateFromGltf } from '../../../../mars/viewer/app/engine-view/people.ts';
import { TakePeople } from '../../../../mars/viewer/app/engine-view/take-replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
// @ts-expect-error the look gate is plain JS.
import { shapeInMetres } from '../../../../tools/entry/look.mjs';
import { buildKit, parseKitArgs } from '../gen-mesh/kit.mesh.ts';
import { MaterialLib } from '../gen-mesh/materials.ts';
import { V2Bridge } from './bridge.ts';
import { bodySlotsOf, defaultLookOf, entityWithLook, seatOf } from './take-bodies.ts';
import { TICK_US } from './takes.ts';

const kinds = new URL('../../../../content/kinds/', import.meta.url);
type Entry = { kind: string; owner?: string; slots?: Record<string, { admits?: string; posture?: string; at_mm: number[] }>; looks?: { shape?: { shapes?: Record<string, unknown>[] } } };
const all = (readdirSync(kinds, { recursive: true }) as string[]).filter((f) => f.endsWith('.json')).map((f) => JSON.parse(readFileSync(new URL(f, kinds), 'utf8')) as Entry);
const of = (name: string) => all.find((e) => e.kind === `eden:${name}`)!;
const boat = of('sailboat'), deck = 730;

test('whoever sits in a boat of a creator\'s own has the feet on its deck, whatever its kind is called', () => {
  const own = structuredClone(boat); own.kind = 'mine:day_boat';
  const places = bodySlotsOf(own);
  assert.equal(places.length, 4);
  for (const p of places) {
    assert.equal(p.feet, deck, `place ${p.row[0]}`);
    assert.deepEqual(seatOf('mine:day_boat@1', p.row, p), { height: p.row[2] - deck, lie: false });
  }
});

test('in the library a floor is found where two feet stand on one, and nowhere else', () => {
  // (without the contact points, which say it first)
  const found = all.filter((e) => e.owner === 'thing' && e.slots).flatMap((e) => {
    const feet = new Set(bodySlotsOf({ ...e, points: {} }).flatMap((p) => p.posture === 'sit' && p.feet !== undefined ? [p.feet] : []));
    return feet.size ? [[e.kind, [...feet]]] : [];
  }).sort();
  assert.deepEqual(found, [['eden:canoe', [81, 156]], ['eden:family_car', [330]], ['eden:locomotive', [750]], ['eden:motorboat', [400]], ['eden:narrowboat', [730]], ['eden:open_bus', [620]], ['eden:open_car', [380]], ['eden:rail_wagon', [510]],
    ['eden:round_carpet', [15]], ['eden:rowing_boat', [105, 106, 104]], ['eden:rowing_punt', [125]], ['eden:sailboat', [730]], ['eden:tram_stop', [230]]]);
});

const lib = new MaterialLib(), down = new THREE.Vector3(0, -1, 0);
/** How high the page draws something flat under both feet of whoever sits at `at`, mm: rays onto what it builds of the shape, from just over the seat. */
function drawnUnder(shape: { round?: number; shapes: any[] }, at: readonly number[], yaw = 0): number {
  const flat = shape.shapes.filter((s) => ['box', 'rbox', 'cyl', 'extrude', 'lathe'].includes(s.kind) && !s.role && !s.when && !s.pitch && !s.roll); if (!flat.length) return 0;
  const m = shapeInMetres({ round: shape.round, shapes: flat }), args = parseKitArgs({ shapes: m.shapes, ...(m.round === undefined ? {} : { round: m.round }) }); assert.ok(args.success);
  const kit = buildKit(args.data, { materials: lib, tint: (_k, f) => f }), a = yaw / 1000 * Math.PI / 180, ray = new THREE.Raycaster(); kit.updateMatrixWorld(true);
  return Math.min(...[380, 480].flatMap((ahead) => [-130, 130].map((aside) => {
    ray.set(new THREE.Vector3(at[0] + ahead * Math.sin(a) + aside * Math.cos(a), at[1] + 41, at[2] + ahead * Math.cos(a) - aside * Math.sin(a)).divideScalar(1000), down);
    return Math.round((ray.intersectObject(kit, true)[0]?.point.y ?? 0) * 1000);
  })));
}
test('the floor of every seat in the library is where the page draws it, a round one to 5 mm (it is drawn in flat pieces)', () => {
  const off: string[] = []; let seats = 0;
  for (const e of all) if (e.owner === 'thing' && e.slots && e.looks?.shape?.shapes) for (const p of bodySlotsOf({ ...e, points: {} })) if (p.posture === 'sit') {
    seats++; const at = p.row.slice(1, 4), drawn = drawnUnder(e.looks.shape as { shapes: any[] }, at, p.row[4]), reach = drawn >= at[1] - 600 && drawn > 0 ? Math.min(drawn, at[1] - 20) : undefined;
    if (Math.abs((p.feet ?? 0) - (reach ?? 0)) > (e.looks.shape.shapes.some((s: { kind?: unknown }) => s.kind === 'lathe') ? 5 : 0)) off.push(`${e.kind} ${p.row[0]}: seat ${at[1]}, feet ${p.feet}, drawn ${drawn}`);
  }
  assert.ok(seats > 100); assert.deepEqual(off, []);
});

const seat = { admits: 'body', posture: 'sit', at_mm: [0, 700, 0] };
const box = (at: number[], size: number[], more = {}) => ({ kind: 'box', at, size, ...more });
const feet = (shapes: unknown, slot = seat, points = {}) => bodySlotsOf({ owner: 'thing', points, slots: { a: slot }, looks: { shape: { shapes } } })[0].feet;

test('a floor holds both feet, is within reach of the legs, and stays under the seat', () => {
  assert.equal(feet([box([0, 300, 400], [1000, 100, 1000])]), 350);
  assert.equal(feet([box([0, 300, 400], [200, 100, 1000])]), undefined, 'a plank between the feet');
  assert.equal(feet([box([0, 300, -400], [1000, 100, 1000])]), undefined, 'a floor behind it');
  assert.equal(feet([box([0, 20, 400], [1000, 40, 1000])]), undefined, 'too far down: the legs hang');
  assert.equal(feet([box([0, 700, 400], [1000, 60, 1000])]), 680, 'a deck a little over the seat: the legs lie along it');
  assert.equal(feet([box([0, 1100, 400], [1000, 60, 1000])]), undefined, 'a table is no floor');
  assert.equal(feet([box([0, 300, 400], [1000, 100, 1000]), box([0, 760, 400], [1000, 40, 1000])]), 350, 'nor does it hide one');
  assert.equal(feet([box([0, 300, 400], [1000, 100, 1000], { role: 'lid' })]), undefined, 'a part that moves');
  assert.equal(feet([box([0, 300, 400], [1000, 100, 1000], { pitch: 20_000 })]), undefined, 'one that leans');
});

test('a floor turned or stretched is found where it is drawn, and by the way the seat faces', () => {
  const aside = { ...seat, yaw_mdeg: 90_000 };
  assert.equal(feet([box([400, 300, 0], [1000, 100, 1000])], aside), 350);
  assert.equal(feet([box([-600, 300, 0], [1000, 100, 1000])], aside), undefined);
  assert.equal(feet([box([0, 300, 400], [2000, 100, 400], { yaw: 90_000 })]), 350, 'turned, it lies along the legs');
  assert.equal(feet([box([0, 300, 400], [2000, 100, 200], { yaw: 90_000 })]), undefined, 'and is a plank between them');
  assert.equal(feet([{ kind: 'cyl', at: [0, 300, 0], r: 300, h: 100 }]), undefined);
  assert.equal(feet([{ kind: 'cyl', at: [0, 300, 0], r: 300, h: 100, scale: [2000, 1000, 2000] }]), 350);
});

test('a floor cut to an outline is one, and what may not be there or is not whole is none', () => {
  const outline = [[-500, -500], [500, -500], [500, 500], [-500, 500]], cut = { kind: 'extrude', at: [0, 300, 400], polygon: outline, h: 100 };
  assert.equal(feet([cut]), 430, 'it stands on its place, and its rounded edge comes on top');
  assert.equal(feet([{ ...cut, round: 0 }]), 400); assert.equal(feet([{ ...cut, round: 10 }]), 410);
  assert.equal(feet([{ ...cut, polygon: [[-500, -500], [500, -500], [0, 0]] }]), undefined, 'no floor where the outline leaves one foot out');
  assert.equal(feet([{ ...cut, holes: [[[-200, -100], [200, -100], [200, 100], [-200, 100]]] }]), undefined, 'a hole under the feet');
  assert.equal(feet([{ ...cut, polygon: [[0, 0], 7] }]), undefined); assert.equal(feet([{ ...cut, polygon: 'wide' }]), undefined);
  assert.equal(feet([{ ...box([0, 300, 400], [1000, 100, 1000]), kind: 'rbox' }]), 350);
  assert.equal(feet([box([0, 300, 400], [1000, 100, 1000], { when: { lit: true } })]), undefined);
  const drum = { kind: 'cyl', at: [0, 300, 400], r: 500, h: 100 };
  assert.equal(feet([drum]), 350); assert.equal(feet([{ ...drum, arc: 180_000 }]), undefined);
  assert.equal(feet([{ ...drum, r2: 100 }]), undefined, 'narrow at the top'); assert.equal(feet([{ ...drum, r: 100, r2: 500 }]), 350);
});

test('#11662: a round hull is stood on inside, not on its keel nor on its side', () => {
  const hull = { kind: 'lathe', at: [0, 0, 0], profile: [[0, 0], [320, 20], [460, 300], [500, 500], [450, 500], [410, 300], [280, 110], [0, 100]], scale: [2000, 1000, 3000] };
  assert.equal(feet([hull]), 105); assert.equal(feet([{ ...hull, at: [0, 50, 0] }]), 155);
  assert.equal(feet([{ ...hull, scale: [700, 1000, 1400] }]), undefined, 'where its side rises steeply under a foot'); assert.equal(feet([{ ...hull, scale: [500, 1000, 500] }]), undefined, 'nor beside it');
  assert.equal(feet([hull, box([0, 180, 400], [600, 40, 600])]), 200, 'boards laid in it are higher');
  for (const profile of [undefined, 'deep', [[0, 0], 7], [[0, 0], [300, Number.NaN]]]) assert.equal(feet([{ ...hull, profile }]), undefined);
});

test('#11662: a flat hull, a round hull, a chair on a sloping lawn: the feet rest on what is drawn under them, or on nothing of the thing', () => {
  const at = { ...seat, at_mm: [0, 450, 0] }, walls = [box([-560, 250, 0], [80, 500, 2400]), box([560, 250, 0], [80, 500, 2400])];
  const legs = [-200, 200].flatMap((x) => [-200, 200].map((z) => box([x, 215, z], [50, 430, 50]))), chair = [box([0, 440, 0], [460, 20, 460]), box([0, 700, -220], [460, 500, 30]), ...legs];
  const rows: [string, unknown[], number | undefined][] = [
    ['a flat hull', [box([0, 60, 0], [1200, 60, 2400]), ...walls], 90],
    ['a round hull', [{ kind: 'lathe', at: [0, 0, 0], profile: [[0, 0], [500, 300], [500, 500], [450, 500], [280, 110], [0, 100]], scale: [2000, 1000, 3000] }], 105],
    ['a chair', chair, undefined], ['a chair on a lawn that slopes', [...chair, box([0, -20, 0], [4000, 40, 4000], { pitch: 10_000 })], undefined]];
  for (const [what, shapes, floor] of rows) for (const yaw_mdeg of [0, 180_000]) assert.equal(feet(shapes, { ...at, yaw_mdeg } as typeof seat), floor, `${what}, facing ${yaw_mdeg / 1000}`);
});

test('a contact point says it first, and a shape with faults in it is no floor', () => {
  const floor = box([0, 300, 400], [1000, 100, 1000]);
  assert.equal(feet([floor], seat, { rest: { role: 'contact', at_mm: [0, 250, 400] } }), 250);
  for (const bad of [null, 'floor', {}, [null, 7, {}], [{ ...floor, at: [0, 300] }], [{ ...floor, size: [1000, Number.NaN, 1000] }], [{ ...floor, scale: [0, 0, 0] }], [{ ...floor, scale: 'wide' }], [{ kind: 'cyl', at: [0, 300, 0] }]]) assert.equal(feet(bad), undefined, JSON.stringify(bad));
});

const rigs = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
async function template(name: 'casual' | 'woman', height: number) {
  const read = async (file: string) => { const b = await readFile(rigs + '/' + file), l = new GLTFLoader(); l.register(() => ({ name: 'take-floor-material', loadMaterial: async () => new THREE.MeshStandardMaterial() })); return l.parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer, ''); };
  const wire = CHARACTER_WIRE[name], mesh = await read(wire.mesh); mesh.animations = (await read(wire.clips)).animations; mesh.scene.userData.humanoid = { look: { height } };
  return templateFromGltf(name, mesh);
}
/** The figure of somebody who sits at the first place of a thing with `entry`, drawn: every point of it, and its joints. */
async function sitter(entry: unknown, name: 'casual' | 'woman', height: number) {
  const T0 = 1_000_000_000_000, PART = 500_000, kind = 'mine:thing@1', rot = [2 ** 30, 0, 0, 0], node = (id: string, kind: string, parent: string | null, more = {}) => ({ id, kind, parent, slot: null, pos: [0, 0, 0], rot, at: null, ...more });
  const b = new V2Bridge({ rulesVersion: 'take-floor/1' });
  b.receive({ t: 'snapshot', s: { nodes: [node('w.0', 'souls:place@1', null), node('w.k', 'souls:kind', null, { defines: kind, entry: Buffer.from(JSON.stringify(entry)) }), node('w.5', kind, 'w.0'), node('b.7', 'souls:body@1', 'w.5', { soul: 'soul-7', name: 'Ada', at: T0, slot: 1 })], removed: [] } } as never);
  for (let n = 0; n < 6; n++) b.receive({ t: 'part', p: { number: n, from: T0 + n * PART, to: T0 + (n + 1) * PART, removed: [], samples: [], moves: [], runEnds: [], nodes: [] } } as never);
  const at = T0 + 1.5e6, tick = at / TICK_US, chunk = b.view.takes.chunks.find((c) => c.fromTick <= tick && tick < c.toTick)!, people = new TakePeople(chunk.take as unknown as Take);
  const views = (people as unknown as { humans: HumanViews }).humans, setFrame = views.setFrame.bind(views); views.setFrame = (f, ...more) => setFrame(f.map(({ bodyModel: _, ...x }) => x as never), ...more);
  people.setTemplates([await template(name, height)]);
  const id = entityWithLook('v2_b_7', defaultLookOf('b.7')); people.show((tick - chunk.fromTick) * TICK_US / 1e6, 1.5);
  const h = people.bodyObject(id)!; h.updateMatrixWorld(true);
  const points: THREE.Vector3[] = []; h.traverse((o) => { const m = o as THREE.SkinnedMesh; if (m.isSkinnedMesh && !m.userData.bodyDraw) for (let i = 0; i < m.geometry.attributes.position.count; i++) points.push(m.getVertexPosition(i, new THREE.Vector3()).applyMatrix4(m.matrixWorld)); });
  return { low: Math.min(...points.map((p) => p.y)) * 1000, joint: (n: string) => h.getObjectByName(n)!.getWorldPosition(new THREE.Vector3()) };
}
test('drawn, nobody who sits on a deck has a leg through it', async () => {
  for (const [name, height] of [['casual', 1.75], ['casual', 2], ['woman', 1.45]] as const) {
    const s = await sitter(boat, name, height), knees = ['LowerLegL', 'LowerLegR'].map((n) => s.joint(n).y), hips = s.joint('Hips').y;
    assert.ok(s.low > deck - 30, `${name}, ${height} m: ${Math.round(deck - s.low)} mm under the deck`);
    assert.ok(Math.min(...knees) > hips + .2, `${name}, ${height} m: the knees are drawn up`);
  }
});

test('what a sitter plays low before them is no footrest (#12041)', () => {
  const drum = { role: 'contact', at_mm: [0, 200, 400] }, seat: { admits: string; posture: string; at_mm: number[] } = { admits: 'body', posture: 'sit', at_mm: [0, 450, 0] };
  const of = (points: object) => bodySlotsOf({ owner: 'thing', points, slots: { a: seat }, looks: { shape: { shapes: [] } } })[0].feet;
  assert.equal(of({ rest: drum }), 200); assert.equal(of({ drum: { ...drum, plays: 'beat' } }), undefined);
});
