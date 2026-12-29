// A part of a creator's thing moves by a row of its `looks.table` whatever it is called; its name need not be one the kit knows.
import test from 'node:test'; import assert from 'node:assert/strict'; import * as THREE from 'three';
import { kindDef } from './creator-kinds.ts'; import { buildKit } from '../gen-mesh/kit.mesh.ts'; import { MaterialLib } from '../gen-mesh/materials.ts';

const part = (role: string, x: number) => ({ kind: 'box', at: [x, 500, 0], size: [100, 100, 100], role, pivot: [x, 450, 0] });
const kind = (shapes: object[], table: object[], v?: number) => kindDef(`mine:thing@${'b'.repeat(16)}`, new TextEncoder().encode(JSON.stringify({ format: 'souls-entry/1', kind: 'mine:thing', geometry: { bounds_mm: [1000, 1000, 1000] },
  state: { on: { type: 'bool', default: false }, face: { type: 'enum', values: ['sun', 'moon'], default: 'sun' } }, looks: { shape: { ...(v ? { v } : {}), shapes }, table }, text: { card: 'a thing' } })))!;
const names = (d: ReturnType<typeof kind>) => { const out: string[] = []; buildKit((d.def.make as { args: unknown }).args as never, { materials: new MaterialLib(), tint: (_t: unknown, c: string) => c } as never).traverse((o: THREE.Object3D) => { if (o.userData.role) out.push(o.userData.role as string); }); return out.sort(); };

const LONG = 'x'.repeat(65);
test('a part that a row names is a part of its own, by any name; one no row names is fixed, and one whose name is none', () => {
  const table = [{ part: 'hour_hand', field: 'on', do: 'rotate', axis: 'z', at: { true: 90_000, false: 0 } }, { field: 'face', do: 'pick', at: { sun: 'face.sun', moon: 'face.moon' } }, ...['minute hand', LONG].map((part) => ({ part, field: 'on', do: 'show', at: { true: true, false: false } }))];
  const shapes = [part('hour_hand', -400), part('face.sun', -200), part('face.moon', 0), part('nobody_moves_me', 200), part('lid', 400), part('minute hand', 500), part(LONG, 600)];
  for (const v of [undefined, 1]) { const d = kind(shapes, table, v); assert.ok(!d.def.name.endsWith('-box')); assert.deepEqual(names(d), ['face.moon', 'face.sun', 'hour_hand', 'lid']); }
});
