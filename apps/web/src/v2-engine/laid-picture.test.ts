// #11029: what a creator lays over an area is drawn, also when its library picture is another's it extends; and a part of a
// round in a creator's kit is the part it says.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { coreLibrary } from '@souls/world-compiler';
import { CreatorKinds, kitShape, wayOver } from './creator-kinds.ts';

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

test('a way laid over an area runs through its middle, end to end and as wide: one bridge of that length', () => {
  const over = (outline: number[][], kind = 'eden:bridge@1220ab') => { const { line, lineWidth } = wayOver({ kind, outline } as Parameters<typeof wayOver>[0]); return { line, lineWidth }; };
  assert.deepEqual(over([[0, 0], [24000, 0], [24000, 4000], [0, 4000]]), { line: [[0, 2000], [24000, 2000]], lineWidth: 4000 });
  assert.deepEqual(over([[0, 0], [4000, 0], [4000, 24000], [0, 24000]]), { line: [[2000, 24000], [2000, 0]], lineWidth: 4000 });
  assert.equal(over([[0, 0], [8000, 6000], [6200, 8400], [-1800, 2400]]).lineWidth, 3000, 'one that lies askew keeps its own width');
  // a line given stays, and so does a kind drawn over an area, one the library has no picture of, and water, whose picture is its banks alone
  const line = { kind: 'eden:bridge@1220ab', line: [[0, 0], [9, 9]], outline: [[0, 0], [9, 0], [9, 9]] }; assert.equal(wayOver(line), line);
  for (const kind of ['eden:orchard', 'eden:bench', 'eden:nothing_like_it', 'eden:channel', 'eden:river']) assert.equal(over([[0, 0], [9000, 0], [9000, 6000], [0, 6000]], `${kind}@1220ab`).line, undefined, kind);
  const kinds = new CreatorKinds(), layer = { seq: 1, model: { entities: new Map<string, { id: string }>(), defs: new Map<string, unknown>() } };
  kinds.apply([root, laid('eden:bridge@1220ab')] as never, []);
  const up = kinds.next(layer, 1)!.diff.upserts as { def: string; shape?: object }[];
  assert.match(up[0].def, /^core-bridge@/); assert.deepEqual(up[0].shape, { path: [[0, 3], [9, 3]], width: 6 });
});
