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

test('a stove that is out, a shut fridge, and a full bowl are shared by all of their kind', () => {
  for (const [name, still, used] of [['stove', { lit: false }, { lit: true }], ['fridge', { open: false }, { open: true }], ['bowl', { food: 4 }, { food: 2 }]] as const) {
    const a = made(name, still), b = made(name, used);
    assert.ok(a.key, `${name} at rest has a key`); assert.ok(a.shared, `${name} at rest can be merged`); assert.equal(a.key, made(name, {}).key, `${name}: its state as it starts is at rest`);
    assert.equal(b.key, null, `${name} in use has a picture of its own`); assert.equal(b.rest, null);
  }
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
  assert.deepEqual(box({ open: false }, false), box({ open: false }, true));
});

test('a table with a move that takes time is left alone, and so is a recoloured thing', () => {
  const def = FAMILY_KITS.find((d) => d.name === 'core-fridge')!, args = structuredClone((def.make as { args: Record<string, unknown> }).args); (args.looks_table as { over_us?: number }[])[0].over_us = 300_000;
  assert.equal(made('fridge', { open: false }, { args }).rest, null);
  assert.equal(made('fridge', { open: false, tint: '#336699' }).rest, null);
});
