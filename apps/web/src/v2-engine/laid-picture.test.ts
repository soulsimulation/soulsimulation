// #11029: what a creator lays over an area is drawn, also when its library picture is another's it extends; and a part of a
// round in a creator's kit is the part it says.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { coreLibrary } from '@souls/world-compiler';
import { CreatorKinds, kitShape } from './creator-kinds.ts';

const Q = 2 ** 30, root = { id: 'root', kind: 'souls:world', parent: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], slot: null };
const laid = (kind: string) => ({ ...root, id: 'aa11.5', kind, parent: 'root', outline: [[0, 0], [9000, 0], [9000, 6000], [0, 6000]] });

test('a def goes to the layer with those it extends, so that a laid one has its picture in a world that shows no other', () => {
  const inherits = coreLibrary().all().filter((d) => d.extends && d.make.kind === 'none' && d.form === 'area');
  assert.ok(inherits.length > 3);
  for (const def of inherits) {
    const kinds = new CreatorKinds(), layer = { seq: 1, model: { entities: new Map<string, { id: string }>(), defs: new Map<string, unknown>() } };
    kinds.apply([root, laid(`eden:${def.name.replace(/^core-/, '').replace(/-/g, '_')}@1220ab`)] as never, []);
    const sent = kinds.next(layer, 1)!.diff.defs as { ref: string; extends?: string; make: { kind: string } }[];
    let d = sent.find((s) => s.ref.startsWith(`${def.name}@`));
    assert.ok(d, `${def.name} is sent`);
    for (let i = 0; d!.make.kind === 'none' && d!.extends && i < 9; i++) { const base: string = coreLibrary().get(d!.extends)!.ref; d = sent.find((s): boolean => s.ref === base); assert.ok(d, `${def.name}: the ${base} it takes its picture from is sent`); }
    if (!coreLibrary().get(d!.ref)!.extends) assert.notEqual(d!.make.kind, 'none', `${def.name} ends at a picture`);
  }
});

test('a kit\'s arc is an angle, as its turns are', () => {
  assert.ok(Math.abs((kitShape({ kind: 'torus', at: [0, 0, 0], r: 500, r2: 40, arc: 180_000 }) as { arc: number }).arc - Math.PI) < 1e-9);
});
