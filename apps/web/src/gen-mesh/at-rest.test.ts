// #10998: a thing whose looks table leaves it as built is one picture for all of its kind; one in use has its own.
import test from 'node:test'; import assert from 'node:assert/strict'; import * as THREE from 'three';
import { FAMILY_KITS } from '../../../../packages/world-compiler/src/core-kit/index.ts';
import { instanceable } from '../drawing/EntityInstancer.ts';
import { atRest } from './at-rest.ts';
import './kit.mesh.ts';
import { MaterialLib } from './materials.ts';
import { meshFor, type MeshCtx } from './registry.ts';

const materials = new MaterialLib();
const made = (name: string, state: Record<string, unknown>, more: Record<string, unknown> = {}) => {
  const def = structuredClone(FAMILY_KITS.find((d) => d.name === `core-${name}`)!) as never as { hash: string; params: Record<string, { default?: unknown }>; make: { args: Record<string, unknown> } }; def.hash = name; (def as { components?: object }).components ??= {};
  const params = Object.fromEntries(Object.entries(def.params).map(([k, f]) => [k, f.default]));
  const ctx = { def, params, args: def.make.args, entity: { id: `${name}-1`, state }, baked: { box: [1, 1, 1] }, materials, tint: (k: string, f: string) => (params[k] as string) ?? f, ...more } as unknown as MeshCtx;
  const b = meshFor(def as never)!, obj = b.build(ctx)!;
  let meshes = 0; obj.traverse((o) => { if ((o as THREE.Mesh).isMesh && o.visible && !o.name.includes('shadow')) meshes++; });
  return { seen: seen(obj), key: b.instanceKey!(ctx), shared: instanceable(obj), meshes, rest: atRest(ctx), size: new THREE.Box3().setFromObject(obj).getSize(new THREE.Vector3()) };
};

test('a stove that is out, a shut fridge and a full bowl are shared by all of their kind; in use, by those in the same state', () => {
  for (const [name, still, used] of [['stove', { lit: false }, { lit: true }], ['fridge', { open: false }, { open: true }], ['bowl', { food: 4 }, { food: 2 }]] as const) {
    const a = made(name, still), b = made(name, used);
    assert.ok(a.key, `${name} at rest has a key`); assert.ok(a.shared, `${name} at rest can be merged`); assert.equal(a.key, made(name, {}).key, `${name}: its state as it starts is at rest`);
    assert.equal(b.rest, null, `${name} in use keeps its parts apart`); assert.ok(b.key && b.shared); assert.notEqual(b.key, a.key); assert.equal(b.key, made(name, used).key);
  }
  assert.notEqual(made('bowl', { food: 1 }).key, made('bowl', { food: 2 }).key, 'each spoon less is another picture');
});

test('a part that is only shown or hidden needs no picture of its own: an empty bowl and a running sink are shared too', () => {
  const full = made('bowl', { food: 4 }), empty = made('bowl', { food: 0 });
  assert.ok(empty.key && empty.shared); assert.notEqual(empty.key, full.key);
  const dry = made('sink', { running: false }), runs = made('sink', { running: true });
  assert.ok(dry.key && dry.shared && runs.key && runs.shared); assert.notEqual(dry.key, runs.key);
  assert.equal(empty.rest!.args.shapes instanceof Array && (empty.rest!.args.shapes as unknown[]).length, (full.rest!.args.shapes as unknown[]).length - 1, 'the food is not in it');
});

test('it stands as it did: the same size as the picture with its parts apart', () => {
  const box = (state: Record<string, unknown>, preview: boolean) => made('fridge', state, { preview }).size.toArray().map((x) => x.toFixed(3));
  for (const open of [false, true]) assert.deepEqual(box({ open }, false), box({ open }, true));
  assert.notDeepEqual(box({ open: true }, false), box({ open: false }, false), 'the open door stands out');
});

test('a recoloured thing and one with many states are left alone', () => {
  assert.equal(made('fridge', { open: false, tint: '#336699' }).key, null);
  const wide = structuredClone((FAMILY_KITS.find((d) => d.name === 'core-bowl')!.make as { args: Record<string, unknown> }).args); (wide.looks_table as { range?: number[] }[])[0].range = [0, 400];
  assert.equal(made('bowl', { food: 2 }, { args: wide }).key, null, 'nor is one of hundreds of states');
  for (const [name, state] of [['trough', { water: 200_000 }], ['birdbath', { water: 500 }]] as const) {
    const a = made(name, {}); assert.ok(a.key && a.shared, `${name}: as its kind has it, it is shared`); assert.equal(a.meshes, 2);
    assert.equal(made(name, state).key, null, `${name}: with some water gone it has a picture of its own`);
  }
});

/** What is seen of a thing: each visible mesh's colour, glow and size. */
const seen = (obj: THREE.Object3D) => { const out: string[] = []; obj.updateMatrixWorld(true);
  const walk = (o: THREE.Object3D) => { if (!o.visible) return; const m = o as THREE.Mesh;
    if (m.isMesh && !o.name.includes('shadow') && !m.userData.shadowProxy) for (const x of [m.material].flat() as THREE.MeshStandardMaterial[]) out.push(`${x.color?.getHexString()} ${x.emissive?.getHexString()} ${(x.emissiveIntensity ?? 0).toFixed(2)}`);
    o.children.forEach(walk); }; walk(obj); return [...new Set(out)].sort(); };
const kit = (shapes: unknown[], table: unknown[], state: Record<string, unknown>, now: Record<string, unknown>, preview = false) => {
  const def = { name: 'core-made', hash: 'made', version: 1, tags: [], params: {}, state, components: {}, make: { kind: 'gen', gen: 'kit/2', args: { shapes, looks_table: table } } };
  const ctx = { def, params: {}, args: def.make.args, entity: { id: 'made-1', state: now }, baked: { box: [1, 1, 1] }, materials, tint: (_k: string, f: string) => f, preview } as unknown as MeshCtx;
  const b = meshFor(def as never)!; return { key: b.instanceKey!(ctx), rest: atRest(ctx), seen: seen(b.build(ctx)!) };
};
const box = (x: number, more: object) => ({ kind: 'box', at: [x, 0.5, 0], size: [0.4, 1, 0.4], color: '#808080', ...more });
const door = box(1, { role: 'door' }), turns = [{ part: 'door', field: 'open', do: 'rotate', axis: 'y', at: { true: 90000, false: 0 } }];
const yes = { type: 'bool', default: true }, no = { type: 'bool', default: false };

test('#10998: a made fire that is out does not burn, and a second bulb on a lamp that is off is dark, whatever their shapes are called', () => {
  const hearth = [box(0, {}), box(0, { color: '#ff8020', glow: 1 }), door], lamp = [box(0, { color: '#ffe0a0', glow: 1 }), box(2, { color: '#ffd080', glow: 1 }), door];
  for (const [shapes, field] of [[hearth, 'lit'], [lamp, 'on']] as const) for (const x of [true, false]) {
    const state = { open: no, [field]: yes }, now = { open: false, [field]: x };
    assert.equal(kit(shapes, turns, state, now).rest, null);
    assert.deepEqual(kit(shapes, turns, state, now).seen, kit(shapes, turns, state, now, true).seen, `${field} ${x}: as with its parts apart`);
    assert.notEqual(kit(shapes, turns, state, now).key, kit(shapes, turns, state, { ...now, [field]: !x }).key, 'on and off are two pictures');
  }
});

test('#10998: every part keeps its tone: a tint of its own colour, and a part of which one shape glows', () => {
  for (const [name, state] of [['stove', { lit: false }], ['stove', { lit: true }], ['drinking-fountain', { flowing: true }], ['drinking-fountain', { flowing: false }]] as const) {
    const pic = (preview: boolean) => { const m = made(name, state, { preview }); return m.seen; };
    assert.deepEqual(pic(false), pic(true), `${name} ${JSON.stringify(state)}`);
  }
  const well = [box(0, {}), box(1, { role: 'fill', glow: 0.4 }), box(2, { role: 'fill' })], shows = [{ part: 'fill', field: 'runs', do: 'show', at: { true: 1, false: 0 } }];
  assert.equal(kit(well, shows, { runs: no }, { runs: true }).rest, null);
  assert.deepEqual(kit(well, shows, { runs: no }, { runs: true }).seen, kit(well, shows, { runs: no }, { runs: true }, true).seen);
});

test('#11005: a thing whose move takes time is shared until it moves, and again once it is made anew after the move', async () => {
  const shapes = [box(0, {}), door], table = [{ ...turns[0], over_us: 60_000 }];
  const pic = (id: string, open: boolean) => {
    const def = { name: 'core-made', hash: 'made-slow', version: 1, tags: [], params: {}, state: { open: no }, components: {}, make: { kind: 'gen', gen: 'kit/2', args: { shapes, looks_table: table } } };
    const ctx = { def, params: {}, args: def.make.args, entity: { id, state: { open } }, baked: { box: [1, 1, 1] }, materials, tint: (_k: string, f: string) => f } as unknown as MeshCtx;
    const b = meshFor(def as never)!, key = b.instanceKey!(ctx), obj = b.build(ctx)!; let leaf: THREE.Object3D | undefined; obj.traverse((o) => { if (o.userData.role === 'door') leaf = o; });
    return { key, after: b.instanceKey!(ctx), leaf };
  };
  const a = pic('slow-1', false), b = pic('slow-2', false);
  assert.ok(a.key); assert.equal(a.key, b.key); assert.equal(a.after, a.key); assert.equal(a.leaf, undefined, 'nothing left to move');
  const opens = pic('slow-1', true);
  assert.equal(opens.key, null); assert.equal(opens.after, null, 'the same answer before and after it is built');
  assert.ok(Math.abs(opens.leaf!.rotation.y) < 1, 'it starts from shut, not from open');
  await new Promise((r) => setTimeout(r, 80));
  const open = pic('slow-1', true);
  assert.ok(open.key, 'open and still: shared again'); assert.equal(open.key, pic('slow-3', true).key); assert.notEqual(open.key, a.key);
});

test('a thing with a part that hangs keeps its own picture, also where its table names that part', () => {
  const door = made('fridge', { open: false }); assert.ok(door.rest, 'as it is, a shut fridge is shared');
  const def = FAMILY_KITS.find((d) => d.name === 'core-fridge') as never as { make: { args: { shapes: { role?: string }[]; looks_table: { part?: string }[] } } }, was = structuredClone(def.make.args), role = was.looks_table.find((r) => r.part)!.part;
  try {
    for (const x of def.make.args.shapes) if (x.role === role) x.role = 'hang'; for (const r of def.make.args.looks_table) if (r.part === role) r.part = 'hang';
    const hung = made('fridge', { open: false }); assert.equal(hung.rest, null); assert.equal(hung.key, null, 'and shares with nobody');
  } finally { def.make.args.shapes = was.shapes; def.make.args.looks_table = was.looks_table; }
});
