// What a creator's kind may use of the kit is what the page draws of it (#11032): packages/form-rules/shapes.json, which the
// Soul client checks a kind by, against the meshes themselves. Each field is left out and put in, on each primitive: one the
// file lists changes the drawing, one it does not list changes nothing.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import * as THREE from 'three';
import { buildKit } from './kit.mesh.ts';
import { MaterialLib } from './materials.ts';

const page = JSON.parse(readFileSync(new URL('../../../../packages/form-rules/shapes.json', import.meta.url), 'utf8')) as { kinds: Record<string, string[]>; not_drawn: { fields: string[] } };
/** A value of each geometry field that no primitive has by itself. */
const VALUES: Record<string, unknown> = {
  size: [1, 1.5, 0.8], r: 0.4, r2: 0.15, h: 1.2, round: 0.02, segments: 7, arc: 2,
  profile: [[0.3, 0], [0.4, 0.5], [0.2, 0.9]], polygon: [[0, 0], [1, 0], [1, 1], [0, 0.7]], path: [[0, 0, 0], [0, 1, 0], [0.5, 1.5, 0]],
};
const materials = new MaterialLib();
/** All a page draws of one shape: each mesh's corners, and what it is painted with. */
function drawing(shape: Record<string, unknown>): string {
  const root = buildKit({ shapes: [{ at: [0, 0, 0], color: '#808080', ...shape }] }, { materials, tint: (_key, fallback) => fallback }), out: unknown[] = [];
  root.traverse((o) => { if (o instanceof THREE.Mesh) out.push([[...o.geometry.attributes.position.array].map((v) => Math.round(v * 1e5)), (o.material as THREE.Material).uuid]); });
  return JSON.stringify(out);
}

test('a primitive reads the geometry fields the file lists for it, and no other', () => {
  const wrong: string[] = [];
  for (const [kind, reads] of Object.entries(page.kinds)) for (const field of Object.keys(VALUES)) {
    // `polygon` makes an arch a pointed one, which only the kit's own programs write; a sweep's `profile` is refused
    if ((kind === 'arch' && field === 'polygon') || (kind === 'sweep' && field === 'profile')) continue;
    const { [field]: value, ...rest } = Object.fromEntries(Object.entries(VALUES).filter(([f]) => f === field || reads.includes(f)));
    const changes = drawing({ kind, ...rest }) !== drawing({ kind, ...rest, [field]: value });
    if (changes !== reads.includes(field)) wrong.push(`${kind}.${field} ${changes ? 'is drawn and not listed' : 'is listed and not drawn'}`);
  }
  assert.deepEqual(wrong, []);
});

test('a pattern and a face on a shape are not drawn', () => {
  const box = { kind: 'box', size: [1, 1, 1], material: 'stone' };
  for (const more of [{ pattern: 'ashlar' }, { faces: [{ side: 'front', text: 'open' }] }]) {
    assert.ok(page.not_drawn.fields.includes(Object.keys(more)[0]));
    assert.equal(drawing({ ...box, ...more }), drawing(box));
  }
});
