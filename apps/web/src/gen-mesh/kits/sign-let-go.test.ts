// #8120: on a phone in a very large world a board that leaves the picture gives its painted picture back at once; everywhere else nothing changes.
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/gen-mesh/kits/sign-let-go.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { WorldModel, coreLibrary } from '@souls/world-compiler';
import { MaterialLib } from '../materials.ts';
import { meshFor, type MeshCtx } from '../registry.ts';

test('a board that leaves the picture lets its picture go on such a phone only', async () => {
  const globals = globalThis as unknown as { location?: URL; document?: unknown };
  const previousLocation = globals.location, previousDocument = globals.document;
  globals.location = new URL('http://offline.invalid/w/fixture?shot=1');
  const context = { fillRect() {}, measureText: (s: string) => ({ width: s.length * 12 }), fillText() {}, drawImage() {} };
  globals.document = { createElement: () => ({ width: 0, height: 0, getContext: () => context }) };
  try {
    const { keepFewSignPictures, letGoPictures } = await import('./sign.mesh.ts');
    const model = new WorldModel({ constants: { ground: 'land' }, seed: 'offline-let-go' }), def = coreLibrary().get('core-sign@1')!;
    const board = (id: string, text: string) => meshFor(def)!.build({ def, entity: { id, def: def.ref, in: { parent: 'world' }, by: 'god', born: 0, v: 1, state: { text } },
      args: def.make.kind === 'gen' ? def.make.args : null, params: {}, model, materials: new MaterialLib(), tint: (_key: string | undefined, fallback: string) => fallback } as unknown as MeshCtx)!;
    const picture = (root: THREE.Object3D) => { let map: THREE.Texture | null = null; root.traverse((o) => { if (o.name === 'sign-face') map = ((o as THREE.Mesh).material as THREE.MeshStandardMaterial).map; }); return map!; };
    const gone = (map: THREE.Texture) => { const seen = { times: 0 }; map.addEventListener('dispose', () => { seen.times++; }); return seen; };

    const computer = board('e_a', 'BAKERY'), kept = gone(picture(computer));
    letGoPictures(computer);
    assert.equal(kept.times, 0, 'a computer keeps it');

    keepFewSignPictures(true);
    const words = ['ONE', 'TWO', 'THREE', 'FOUR', 'FIVE', 'SIX'], boards = words.map((w, i) => board(`e_${i}`, w)), seen = boards.map((b) => gone(picture(b)));
    assert.deepEqual(seen.map((s) => s.times), words.map(() => 0), 'one that is drawn keeps its picture, also when six are');
    letGoPictures(boards[0]); // long out of the last four kept
    letGoPictures(boards[5]); // still among them
    assert.deepEqual(seen.map((s) => s.times), [1, 0, 0, 0, 0, 1]);
    const again = picture(board('e_7', 'SIX'));
    assert.equal(again, picture(boards[5]), 'one of the last four is the same picture');
    assert.ok(again.image, 'and still has what was painted, so the card gets it again');
    letGoPictures(undefined);
    keepFewSignPictures(false);
  } finally { globals.location = previousLocation; globals.document = previousDocument; }
});
