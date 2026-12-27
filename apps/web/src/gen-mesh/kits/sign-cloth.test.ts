// A banner's words are read from both sides of its cloth; a board's only from its front.
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/gen-mesh/kits/sign-cloth.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { WorldModel, coreLibrary } from '@souls/world-compiler';
import { MaterialLib } from '../materials.ts';
import { meshFor, type MeshCtx } from '../registry.ts';

test('the words of a banner are seen from both sides, those of a board from the front', async () => {
  const globals = globalThis as unknown as { location?: URL; document?: unknown };
  const previousLocation = globals.location, previousDocument = globals.document;
  globals.location = new URL('http://offline.invalid/w/fixture?shot=1');
  const context = { fillRect() {}, measureText: (s: string) => ({ width: s.length * 12 }), fillText() {} };
  globals.document = { createElement: () => ({ width: 0, height: 0, getContext: () => context }) };
  try {
    await import('./sign.mesh.ts');
    const model = new WorldModel({ constants: { ground: 'land' }, seed: 'offline-cloth' });
    /** What somebody 3 m before (1) or behind (-1) the sign sees of its middle first: its words, or not. */
    const reads = (ref: string, side: 1 | -1) => {
      const def = coreLibrary().get(ref)!, args = def.make.kind === 'gen' ? def.make.args as { faces: { at: number[] }[] } : null;
      const root = meshFor(def)!.build({ def, entity: { id: `e_${side}`, def: def.ref, in: { parent: 'world' }, by: 'god', born: 0, v: 1, state: { text: 'STORM NIGHT MARKET' } },
        args, params: {}, model, materials: new MaterialLib(), tint: (_key: string | undefined, fallback: string) => fallback } as unknown as MeshCtx)!;
      root.updateMatrixWorld(true);
      const [x, y] = args!.faces[0].at, hit = new THREE.Raycaster(new THREE.Vector3(x, y, 3 * side), new THREE.Vector3(0, 0, -side)).intersectObject(root, true)[0];
      return hit?.object.name === 'sign-face' ? ((hit.object as THREE.Mesh).material as THREE.MeshStandardMaterial).map : null;
    };
    assert.ok(reads('core-banner@1', 1), 'from the front');
    assert.equal(reads('core-banner@1', -1), reads('core-banner@1', 1), 'and from behind: the same words, one picture for both');
    for (const board of ['core-sign@1', 'core-whiteboard@1']) assert.deepEqual([!!reads(board, 1), reads(board, -1)], [true, null], board);
  } finally { globals.location = previousLocation; globals.document = previousDocument; }
});
