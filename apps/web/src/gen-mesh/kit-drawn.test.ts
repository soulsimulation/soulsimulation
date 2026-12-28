// What a creator's kind may use of the kit is what the page draws of it (#11032): packages/form-rules/shapes.json, which the
// Soul client checks a kind by, against the meshes themselves, drawn as a creator's are (contract 2, full-kit.ts). Each
// field is left out and put in, on each primitive: one the file lists changes the drawing, one it does not list is refused
// or changes nothing.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import * as THREE from 'three';
import { fullKit } from '../v2-engine/full-kit.ts';
import { buildKit } from './kit.mesh.ts';
import { MaterialLib } from './materials.ts';

const page = JSON.parse(readFileSync(new URL('../../../../packages/form-rules/shapes.json', import.meta.url), 'utf8')) as { shapes_most: number; kinds: Record<string, string[]>; fields: Record<string, unknown>; not_drawn: { kinds: string[]; fields: string[] } };
const OUTER = [[0, 0], [1, 0], [1, 1], [0, 0.7]];
/** A value of each geometry field that no primitive has by itself. */
const VALUES: Record<string, unknown> = {
  size: [1, 1.5, 0.8], r: 0.4, r2: 0.15, h: 1.2, round: 0.02, segments: 7, arc: 2,
  profile: [[0.3, 0], [0.4, 0.5], [0.2, 0.9]], polygon: OUTER, top: OUTER.map((p) => p.map((v) => v / 2)), holes: [[[0.2, 0.2], [0.4, 0.2], [0.4, 0.4]]], path: [[0, 0, 0], [0, 1, 0], [0.5, 1.5, 0]],
};
const materials = new MaterialLib();
/** All a page draws of one shape: each mesh's corners, and what it is painted with. */
function drawing(shape: Record<string, unknown>): string {
  const args = fullKit({ shapes: [{ at: [0, 0, 0], color: '#808080', ...shape }] }) as { v?: number }, out: unknown[] = [];
  assert.equal(args.v, 2, `contract 2 refuses ${JSON.stringify(shape)}`);
  buildKit(args, { materials, tint: (_key, fallback) => fallback }).traverse((o) => { if (o instanceof THREE.Mesh) out.push([[...o.geometry.attributes.position.array].map((v) => Math.round(v * 1e5)), (o.material as THREE.Material).uuid]); });
  return JSON.stringify(out);
}

test('a primitive reads the geometry fields the file lists for it, and no other', () => {
  const wrong: string[] = [];
  for (const [kind, reads] of Object.entries(page.kinds)) for (const field of Object.keys(VALUES)) {
    // `polygon` makes an arch a pointed one, which only the kit's own programs write; a loft is its two outlines
    if ((kind === 'arch' && field === 'polygon') || (kind === 'loft' && field !== 'h')) continue;
    // a sweep's section is round (`r`, `segments`) or its `profile`
    const other = (f: string) => kind === 'sweep' && (field === 'profile' ? f === 'r' || f === 'segments' : f === 'profile');
    const { [field]: value, ...rest } = Object.fromEntries(Object.entries(VALUES).filter(([f]) => f === field || (reads.includes(f) && !other(f))));
    const changes = drawing({ kind, ...rest }) !== drawing({ kind, ...rest, [field]: value });
    if (changes !== reads.includes(field)) wrong.push(`${kind}.${field} ${changes ? 'is drawn and not listed' : 'is listed and not drawn'}`);
  }
  assert.deepEqual(wrong, []);
});

test('a pattern and a face on a shape are drawn, and as many shapes as the file says', () => {
  const box = { kind: 'box', size: [1, 1, 1], material: 'stone' };
  for (const more of [{ pattern: 'ashlar' }, { faces: [{ side: 'front', text: 'open' }] }]) {
    assert.ok(Object.keys(more)[0] in page.fields);
    assert.notEqual(drawing({ ...box, ...more }), drawing(box));
  }
  assert.deepEqual(page.not_drawn, { kinds: [], fields: [] });
  const many = (n: number) => (fullKit({ shapes: Array.from({ length: n }, (_, i) => ({ kind: 'cyl', at: [i, 0, 0], r: 0.1, h: 1 })) }) as { v?: number }).v;
  assert.deepEqual([many(page.shapes_most), many(page.shapes_most + 1)], [2, undefined]);
});
