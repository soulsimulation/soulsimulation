// #11696: every shape and every field of a shape the kit knows, written in a creator's record in both places a shape may
// stand, is drawn as it is written or refused by name by the entry check: never taken without a word and drawn as something
// else, or as a plain box. The lists are the kit's own, so a new shape or field fails here until it has its row.
//
//   SHAPES_TABLE=1 node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/v2-engine/every-shape.test.ts
//   prints the table
import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { KIT_PRIMITIVES } from '@souls/generators';
import { KIT_SHAPE_FIELDS, kitPrimitiveFields } from '../../../../packages/generators/src/kit.ts';
// @ts-expect-error the entry check is plain JS.
import { shapeFindings } from '../../../../tools/entry/shapes.mjs';
import { buildKit } from '../gen-mesh/kit.mesh.ts';
import { MaterialLib } from '../gen-mesh/materials.ts';
import { kindDef } from './creator-kinds.ts';

type Shape = Record<string, unknown>;
const PLACES = ['looks.shape.shapes', 'geometry.parts'] as const, materials = new MaterialLib();
/** A value of each field, as a record has it (mm, millidegrees, permille), that no shape has by itself. */
const VALUES: Record<string, unknown> = {
  size: [1000, 1500, 800], r: 400, r2: 150, h: 1200, round: 20, segments: 7, arc: 115_000,
  profile: [[300, 0], [400, 500], [200, 900]], polygon: [[0, 0], [1000, 0], [1000, 1000], [0, 700]], path: [[0, 0, 0], [0, 1000, 0], [500, 1500, 0]],
  holes: [[[200, 200], [600, 200], [600, 500], [200, 500]]], top: [[200, 200], [800, 200], [800, 800], [200, 500]],
  at: [100, 200, 300], scale: [1000, 500, 2000], yaw: 30_000, pitch: 20_000, roll: 10_000, color: '#ff0000', material: 'glass', tint: 'roof',
  pattern: 'planks', glow: 900, when: '@open', role: 'lid', pivot: [0, 100, 0], collide: false, faces: [{ side: 'top', text: 'open' }],
};
/** A number that says a size one shape has and another has not (a box's `r`): it changes nothing, and nobody is misled. */
const NO_USE = ['size', 'r', 'r2', 'h', 'round', 'segments'];
/** What is taken and does not show, each with why. */
const SAYS_NOTHING: Record<string, string> = {
  collide: 'what is solid is the record\'s own: its bounds, or its solids', pivot: 'the point a role turns about: nothing without a role',
  'geometry.parts role': 'parts stand still; a part that moves is written in looks.shape',
};

const record = (place: string, shape: Shape) => ({ format: 'souls-entry/1', kind: 'test:thing', state: { open: { n: 1, type: 'bool', default: false } },
  geometry: { bounds_mm: [1000, 1000, 1000], palette: { roof: '#00ff00' }, ...(place === 'geometry.parts' ? { parts: [shape] } : {}) },
  ...(place === 'geometry.parts' ? {} : { looks: { shape: { palette: { roof: '#00ff00' }, shapes: [shape] } } }) });
/** Corners, colours, materials and parts of what the page draws of a record; null when it draws the box of its size. */
function drawing(place: string, shape: Shape): string | null {
  const def = kindDef('test:thing@0123456789abcdef', new TextEncoder().encode(JSON.stringify(record(place, shape))))?.def;
  if (!def || def.name.endsWith('-box') || def.make.kind !== 'gen') return null;
  const palette = def.palette as Record<string, string>, out: unknown[] = [];
  buildKit(def.make.args, { materials, tint: (key, fallback) => palette[key ?? ''] ?? fallback, state: { open: false } }).traverse((o) => {
    if (!(o instanceof THREE.Mesh)) return;
    const g = o.geometry.attributes, few = (a: ArrayLike<number>) => [...Array.from(a)].map((v) => Math.round(v * 1e4));
    out.push([o.parent!.name, o.parent!.position.toArray(), few(g.position.array), g.color ? few(g.color.array).slice(0, 3) : null, (o.material as THREE.Material).uuid]);
  });
  return JSON.stringify(out);
}
const reads = (kind: string) => [...kitPrimitiveFields({ kind }), ...(kind === 'sweep' ? ['profile'] : [])];
const whole = (kind: string): Shape => ({ kind, at: [0, 0, 0], color: '#808080', ...Object.fromEntries(reads(kind).map((f) => [f, VALUES[f]])) });

/** What becomes of `field` on a `kind` in `place`. */
function fate(place: string, kind: string, field: string): string {
  const all = whole(kind);
  if (kind === 'sweep' && (field === 'r' || field === 'segments')) delete all.profile; // a sweep is round, by `r`, or has an outline
  const { [field]: _own, ...rest } = all, base = ['at', 'color'].includes(field) || (reads(kind).includes(field) && ['polygon', 'top', 'path', 'profile'].includes(field)) ? all : rest;
  // a field the shape cannot do without is moved, not left out
  const moved = (v: unknown): unknown => (typeof v === 'number' ? Math.round(v * 0.9) : Array.isArray(v) ? v.map(moved) : v);
  const shape = { ...base, [field]: base[field] !== undefined && field !== 'at' && field !== 'color' ? moved(VALUES[field]) : VALUES[field] };
  if (shapeFindings(record(place, shape)).length) return 'refused';
  const now = drawing(place, shape);
  if (now === null) return 'A BOX';
  if (now !== drawing(place, base)) return 'drawn';
  return NO_USE.includes(field) && !reads(kind).includes(field) ? 'no use' : SAYS_NOTHING[field] || SAYS_NOTHING[`${place} ${field}`] ? 'says nothing' : 'TAKEN AND NOT DRAWN';
}

test('every shape is drawn from a record, in both places, and the check takes it', () => {
  for (const place of PLACES) for (const kind of KIT_PRIMITIVES) {
    assert.deepEqual(shapeFindings(record(place, whole(kind))), [], `${place} ${kind}`);
    assert.ok(drawing(place, whole(kind)), `${place}: a ${kind} is drawn as a plain box`);
  }
});

test('every field of every shape is drawn, or refused by name, or is one that has nothing to show', () => {
  assert.deepEqual([...KIT_SHAPE_FIELDS].filter((f) => f !== 'kind' && VALUES[f] === undefined), [], 'a new field needs a value here');
  const wrong: string[] = [], table: Record<string, Record<string, string>> = {}, refused: Record<string, string[]> = {};
  for (const place of PLACES) for (const kind of KIT_PRIMITIVES) for (const field of KIT_SHAPE_FIELDS) {
    if (field === 'kind') continue;
    const is = fate(place, kind, field);
    ((table[`${place} ${kind}`] ??= {})[field] = is);
    if (/^[A-Z ]+$/.test(is)) wrong.push(`${place} ${kind}.${field}: ${is.toLowerCase()}`);
    if (is === 'refused' && place === PLACES[0]) (refused[field] ??= []).push(kind);
  }
  if (process.env.SHAPES_TABLE) console.table(table);
  assert.deepEqual(wrong, []);
  const taken = (field: string) => KIT_PRIMITIVES.filter((k) => !refused[field].includes(k));
  assert.deepEqual(taken('faces'), ['box', 'rbox', 'extrude']);
  assert.deepEqual(taken('arc'), KIT_PRIMITIVES.filter((k) => reads(k).includes('arc')));
});

test('a loft whose outlines do not match is refused by the check, with what is wrong', () => {
  const [f] = shapeFindings(record(PLACES[0], { ...whole('loft'), top: [[0, 0], [500, 0], [500, 500]] }));
  assert.match(`${f.path} ${f.reason}`, /^looks\.shape\.shapes\.0\.top .*matching vertex counts/);
  assert.match(shapeFindings(record(PLACES[0], { ...whole('box'), holes: VALUES.holes }))[0].fix, /an extrude has holes/);
  assert.match(shapeFindings(record(PLACES[0], { kind: 'tube', at: [0, 0, 0] }))[0].reason, /draws no "tube"/);
  assert.equal(shapeFindings(record(PLACES[0], { ...whole('cyl'), segments: 40 })).length, 1, 'said once');
});

test('the check asks what a page asks of the whole kind: how many triangles, and which way it is drawn', () => {
  const at = (n: number) => [0, n, 0], sides = (n: number) => Array.from({ length: n }, (_, i) => [Math.round(100 * Math.cos((i * 2 * Math.PI) / n)), Math.round(100 * Math.sin((i * 2 * Math.PI) / n))]);
  const pipe = { kind: 'sweep', at: [0, 0, 0], profile: sides(40), path: Array.from({ length: 40 }, (_, i) => at(i * 100)) }, many = (shape: Shape, n: number, kind = 'test:thing', look = {}) => ({ ...record(PLACES[0], shape), kind, looks: { shape: { shapes: Array.from({ length: n }, () => shape), ...look } } });
  assert.deepEqual(shapeFindings(many(pipe, 3)), []);
  assert.match(shapeFindings(many(pipe, 40))[0].reason, /triangle estimate \d+ exceeds 80000/, 'each is light enough by itself');
  // heavy, and nothing in it that the older way does not draw: it is drawn that way
  const lathe = { kind: 'lathe', at: [0, 0, 0], segments: 32, profile: Array.from({ length: 60 }, (_, i) => [100 + i, i * 10]) };
  assert.deepEqual(shapeFindings(many(lathe, 90)), []);
  assert.ok(drawing(PLACES[0], lathe));
  // the library's own kinds, and one that asks for it, are drawn the older way
  for (const e of [many(whole('loft'), 1, 'eden:thing'), many(whole('loft'), 1, 'test:thing', { v: 1 })]) assert.match(shapeFindings(e)[0].reason, /drawn the older way, which has no lofts/);
  assert.deepEqual(shapeFindings(many(whole('box'), 1, 'eden:thing')), []);
});
