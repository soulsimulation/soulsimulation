// #11114: what `god find` offers a creator is what the page draws. The client offers a kind when its entry has `looks`; the page
// draws a placed one by that shape, or by its library's picture of the kind's name. This test holds the two together, both ways.
//   node --test apps/web/src/gen-mesh/offered-kinds.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import type * as THREE from 'three';
import { GENERATORS } from '@souls/generators';
import { WorldModel, type Entity, type StoredDef } from '@souls/world-compiler';
import { CreatorKinds } from '../v2-engine/creator-kinds.ts';
import { libraryDef, placedDef } from '../v2-engine/source/stream-scene.ts';
import { MaterialLib } from './materials.ts';
import { meshFor, type MeshCtx } from './registry.ts';

(globalThis as { location?: unknown }).location ??= new URL('https://world.example/w/test/');
for (const f of readdirSync(new URL('./', import.meta.url)).filter((f) => f.endsWith('.mesh.ts'))) await import(`./${f}`);

type Entry = { format?: string; kind: string; owner?: string; looks?: { model?: string; shape?: { shapes?: unknown[] } } };
const at = new URL('../../../../content/kinds/', import.meta.url);
const all = readdirSync(at, { recursive: true, encoding: 'utf8' }).filter((f) => f.endsWith('.json')).map((f) => JSON.parse(readFileSync(new URL(f, at), 'utf8')) as Entry).filter((e) => e.format === 'souls-entry/1' && (e.owner === 'thing' || e.owner === 'place'));
const lib = new MaterialLib(), ROOT = { id: 'root', kind: 'souls:world', parent: null, pos: [0, 0, 0], rot: [2 ** 30, 0, 0, 0], slot: null };

/** How many triangles the page draws of one thing of the kind, put at a point by a creator, with its library's picture alone. */
function drawn(kind: string): number {
  if (!placedDef(kind)) return 0;
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'offered' }), kinds = new CreatorKinds();
  kinds.apply([ROOT, { ...ROOT, id: 'aa.5', kind: `${kind}@1220ab`, parent: 'root', pos: [5000, 0, 5000] }] as never, []);
  const d = kinds.next({ seq: 1, model: w as never }, 1)!.diff, e = (d.upserts as Entity[])[0];
  for (const def of d.defs as never as StoredDef[]) w.defs.set(def.ref, def);
  w.insert(e);
  const def = w.resolvedDef(e.def)!, make = def.make, builder = meshFor(def);
  if (make.kind === 'mesh') return Infinity; // a stored model: its file is fetched, not built
  if (!builder) return 0;
  const params = Object.fromEntries(Object.entries({ ...(make.kind === 'gen' ? (GENERATORS as unknown as Record<string, { params: object }>)[make.gen]?.params : {}), ...def.params }).map(([k, f]) => [k, (f as { default?: unknown }).default]).filter(([, v]) => v !== undefined));
  const o = builder.build({ def, entity: e, params, args: make.kind === 'gen' ? make.args ?? {} : {}, baked: w.bake(def, e.params ?? {}, 0, e.shape), model: w, materials: lib, tint: (_k: unknown, f: string) => f } as unknown as MeshCtx);
  let n = 0; o?.traverse((x) => { const m = x as THREE.InstancedMesh; if (m.isMesh) n += (m.geometry.index?.count ?? m.geometry.getAttribute('position').count) / 3 * (m.isInstancedMesh ? m.count : 1); });
  return n;
}

test('a kind that is offered is drawn: by its own shape, its model, or a picture of the library', () => {
  // these ten come out as a box or as nothing at a point today: #11029 mends them, and takes them off this list
  const LEFT = new Set(['window', 'railing', 'tap', 'saucer', 'lawn', 'shore', 'deck', 'terrace', 'zone', 'sand_patch'].map((k) => `eden:${k}`));
  const byName = all.filter((e) => e.looks && !e.looks.shape?.shapes?.length && !/^upload:/.test(e.looks.model ?? ''));
  assert.ok(byName.length >= 30, `${byName.length} kinds name a picture`);
  assert.deepEqual(byName.filter((e) => !LEFT.has(e.kind) && !(drawn(e.kind) > 0)).map((e) => e.kind), [], 'offered, and nothing or a plain box is drawn');
});

test('a kind the library draws at a point is offered, but for those named here with why', () => {
  const HIDDEN: Record<string, string> = {
    'eden:far_land': 'the land beyond a world\'s edge, not a thing in it',
    'eden:lost_and_found': 'drawn as a shelf 1.7 m high; its entry is a box of 0.6 m, so what is handed in would hang in the air',
  };
  assert.deepEqual(all.filter((e) => !e.looks && !HIDDEN[e.kind] && drawn(e.kind) > 0).map((e) => e.kind), [], 'drawn, and `find` hides it: give its entry `looks`');
  for (const k of Object.keys(HIDDEN)) assert.ok(all.some((e) => e.kind === k && !e.looks) && libraryDef(k), `${k} is off this list by now`);
});
