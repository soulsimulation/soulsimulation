// packages/form-rules/shapes.json, which the Soul client carries and checks a creator's kind by, is what the kit rules say
// (#11032). A material, a primitive, a field or a limit changed in the rules fails here until the file is written again.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { KIT_PATTERNS, KIT_PRIMITIVES, KIT_ROLES, KIT_SHAPE_FIELDS, kitArgs } from './kit.ts';
import { materialEnum } from './fields.ts';
import { SHAPES_FILE, shapesList, shapesText } from './shapes-list.ts';

test('shapes.json is what the kit rules say: write it again with `node packages/generators/src/shapes-list.ts`', () => {
  assert.equal(readFileSync(SHAPES_FILE, 'utf8'), shapesText());
});

test('the list has every primitive, field, material, pattern and role of the rules, each as drawn or as refused', () => {
  const l = shapesList(), rule = l.fields as Record<string, { enum?: string[]; minimum?: number; maximum?: number; maxItems?: number }>;
  assert.deepEqual([...Object.keys(l.kinds), ...l.refused.kinds].sort(), [...KIT_PRIMITIVES].sort());
  assert.deepEqual(['kind', ...Object.keys(l.fields), ...l.refused.fields].sort(), [...KIT_SHAPE_FIELDS].sort());
  assert.deepEqual([rule.material.enum, rule.pattern.enum, rule.role.enum], [materialEnum.options, [...KIT_PATTERNS], [...KIT_ROLES]]);
  assert.deepEqual([rule.segments.minimum, rule.segments.maximum, rule.polygon.maxItems, l.refused], [3, 32, 64, { kinds: ['loft'], fields: ['holes', 'top'] }]);
});

test('`shapes_most` is the most the page\'s own rules take', () => {
  const { shapes_most } = shapesList(), of = (n: number) => kitArgs.safeParse({ shapes: Array.from({ length: n }, () => ({ kind: 'box', at: [0, 0, 0] })) }).success;
  assert.deepEqual([of(shapes_most), of(shapes_most + 1)], [true, false]);
});
