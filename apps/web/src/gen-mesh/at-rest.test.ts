// #10998: a thing whose looks table leaves it as built is one picture for all of its kind; one in use has its own.
import test from 'node:test'; import assert from 'node:assert/strict'; import * as THREE from 'three';
import { FAMILY_KITS } from '../../../../packages/world-compiler/src/core-kit/index.ts';
import { instanceable } from '../EntityInstancer.ts';
import { atRest } from './at-rest.ts';
import './kit.mesh.ts';
import { MaterialLib } from './materials.ts';
import { meshFor, type MeshCtx } from './registry.ts';

const materials = new MaterialLib();
const made = (name: string, state: Record<string, unknown>, more: Record<string, unknown> = {}) => {
  const def = structuredClone(FAMILY_KITS.find((d) => d.name === `core-${name}`)!) as never as { hash: string; params: Record<string, { default?: unknown }>; make: { args: Record<string, unknown> } }; def.hash = name;
  const params = Object.fromEntries(Object.entries(def.params).map(([k, f]) => [k, f.default]));
  const ctx = { def, params, args: def.make.args, entity: { id: `${name}-1`, state }, baked: { box: [1, 1, 1] }, materials, tint: (k: string, f: string) => (params[k] as string) ?? f, ...more } as unknown as MeshCtx;
  const b = meshFor(def as never)!, obj = b.build(ctx)!;
  let meshes = 0; obj.traverse((o) => { if ((o as THREE.Mesh).isMesh && o.visible && !o.name.includes('shadow')) meshes++; });
  return { key: b.instanceKey!(ctx), shared: instanceable(obj), meshes, rest: atRest(ctx), size: new THREE.Box3().setFromObject(obj).getSize(new THREE.Vector3()) };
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

test('a table with a move that takes time, a recoloured thing and one with many states are left alone', () => {
  const def = FAMILY_KITS.find((d) => d.name === 'core-fridge')!, args = structuredClone((def.make as { args: Record<string, unknown> }).args); (args.looks_table as { over_us?: number }[])[0].over_us = 300_000;
  assert.equal(made('fridge', { open: false }, { args }).key, null);
  assert.equal(made('fridge', { open: false, tint: '#336699' }).key, null);
  const wide = structuredClone((FAMILY_KITS.find((d) => d.name === 'core-bowl')!.make as { args: Record<string, unknown> }).args); (wide.looks_table as { range?: number[] }[])[0].range = [0, 400];
  assert.equal(made('bowl', { food: 2 }, { args: wide }).key, null, 'nor is one of hundreds of states');
});
