// packages/form-rules/shapes.json, which the Soul client carries and checks a creator's kind by, is what the kit rules say
// (#11032). A material, a primitive, a field or a limit changed in the rules fails here until the file is written again.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { KIT_PRIMITIVES, KIT_ROLES, KIT_SHAPE_FIELDS, kitArgs } from './kit.ts';
import { materialEnum } from './fields.ts';
import { SHAPES_FILE, shapesList, shapesText } from './shapes-list.ts';

test('shapes.json is what the kit rules say: write it again with `node packages/generators/src/shapes-list.ts`', () => {
  assert.equal(readFileSync(SHAPES_FILE, 'utf8'), shapesText());
});

test('the list has every primitive, field, material and role of the rules, each as drawn or as not', () => {
  const l = shapesList(), rule = l.fields as Record<string, { enum?: string[]; minimum?: number; maximum?: number; maxItems?: number }>;
  assert.deepEqual([...Object.keys(l.kinds), ...l.not_drawn.kinds].sort(), [...KIT_PRIMITIVES].sort());
  assert.deepEqual(['kind', ...Object.keys(l.fields), ...l.not_drawn.fields].sort(), [...KIT_SHAPE_FIELDS].sort());
  assert.deepEqual(rule.material.enum, materialEnum.options);
  const name = new RegExp((rule.role as { pattern: string }).pattern); // a part has any name; those the kit moves by itself are names too
  assert.deepEqual([...KIT_ROLES, 'hour_hand', 'a b', ''].filter((r) => !name.test(r)), ['a b', '']);
  assert.deepEqual([rule.segments.minimum, rule.segments.maximum, rule.polygon.maxItems, l.not_drawn], [3, 32, 64, { kinds: [], fields: [] }]);
});

test('`shapes_most` is the most the page\'s own rules take', () => {
  const { shapes_most } = shapesList(), of = (n: number) => kitArgs.safeParse({ shapes: Array.from({ length: n }, () => ({ kind: 'box', at: [0, 0, 0] })) }).success;
  assert.deepEqual([of(shapes_most), of(shapes_most + 1)], [true, false]);
});

test('`faces_most` is the most faces a kind has on all its shapes together', () => {
  const { faces_most } = shapesList(), face = { text: 'a' };
  const of = (n: number) => kitArgs.safeParse({ v: 2, shapes: Array.from({ length: Math.ceil(n / 4) }, (_, i) => ({ kind: 'box', at: [0, 0, 0], faces: Array.from({ length: Math.min(4, n - i * 4) }, (_, k) => ({ side: ['front', 'back', 'left', 'right'][k], ...face })) })) }).success;
  assert.deepEqual([of(faces_most), of(faces_most + 1)], [true, false]);
});
