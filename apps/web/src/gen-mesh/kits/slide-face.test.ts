// #5766: only the live world's slide face is registered. God mode's preview ghost builds under the real thing's id; it
// must not replace (and dispose) the live face, and its own canvas goes when the ghost is cleared.
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/gen-mesh/kits/slide-face.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import type * as THREE from 'three';
import { forgetAllText, showWords, textHeld } from './slide.ts';

const shownBy = (face: THREE.Mesh) => (face.material as THREE.MeshStandardMaterial).map!.image as { width: number; height: number };

test('a preview built under the live thing\'s id leaves the live face showing, and a cleared preview frees its canvas', async () => {
  const globals = globalThis as unknown as { document?: unknown };
  const previousDocument = globals.document;
  const canvases: { width: number; height: number }[] = [];
  globals.document = { createElement: () => { const c = { width: 0, height: 0, getContext: () => null }; canvases.push(c); return c; } };
  try {
    const { slidePlane } = await import('./sign.mesh.ts');
    forgetAllText();
    const face = { at: [0, 2.4, -3.175] as [number, number, number], w: 3.12, h: 1.755, lit: true, slide: true, shows: 'slide' };
    const live = slidePlane('e_lectern', face, 0) as THREE.Mesh;
    showWords('e_lectern', 'slide', 'Tides | Twice a day');
    assert.deepEqual(live.userData.slide, { title: 'Tides', lines: ['Twice a day'] });
    const preview = slidePlane('e_lectern', face, 0, false) as THREE.Mesh;
    assert.deepEqual(preview.userData.slide, { title: 'Tides', lines: ['Twice a day'] }, 'the preview draws the words once');
    assert.deepEqual(textHeld(), { words: 1, faces: 1 }, 'the preview is not registered');
    assert.ok(shownBy(live).width > 0, 'the live face keeps its canvas');
    assert.equal(shownBy(preview), shownBy(live), 'the same words are drawn once');
    showWords('e_lectern', 'slide', 'Moons');
    assert.deepEqual(live.userData.slide, { title: 'Moons', lines: [] }, 'the live face still follows the words');
    assert.deepEqual(preview.userData.slide, { title: 'Tides', lines: ['Twice a day'] }, 'the preview does not');
    const its = shownBy(preview); assert.ok(its.width > 0, 'and keeps its picture');
    preview.geometry.dispose();
    assert.deepEqual([its.width, its.height], [0, 0], 'a cleared preview lets go of its canvas');
    assert.ok(shownBy(live).width > 0, 'and the live face keeps its own');
    assert.equal(canvases.filter((c) => c.width).length, 1, 'no other is left');
    forgetAllText();
  } finally { globals.document = previousDocument; }
});

test('thirty things with an empty face make one small picture, and those with the same words share one no larger than their size can show', async () => {
  const globals = globalThis as unknown as { document?: unknown }, previousDocument = globals.document;
  const canvases: { width: number; height: number }[] = [], scaled: number[][] = []; let fills = 0;
  const g = new Proxy({}, { get: (_, k) => (k === 'measureText' ? (t: string) => ({ width: t.length * 10 }) : k === 'scale' ? (x: number, y: number) => scaled.push([x, y]) : k === 'fillRect' ? () => fills++ : () => {}), set: () => true });
  globals.document = { createElement: () => { const c = { width: 0, height: 0, getContext: () => g }; canvases.push(c); return c; } };
  try {
    const { slidePlane } = await import('./sign.mesh.ts');
    forgetAllText();
    const plate = { at: [0, 0.5, 2] as [number, number, number], w: 0.52, h: 0.112, slide: true, shows: 'plate' };
    const things = Array.from({ length: 30 }, (_, i) => { const front = slidePlane(`e_${i}`, plate, 0) as THREE.Mesh; return [front, slidePlane(`e_${i}`, plate, 1, true, front) as THREE.Mesh]; });
    assert.deepEqual([canvases.length, canvases[0].width, canvases[0].height, fills], [1, 4, 4, 1]);
    showWords('e_0', 'plate', 'MARS 27'); showWords('e_1', 'plate', 'MARS 27');
    assert.equal(canvases.length, 2, 'the same words, one picture'); assert.equal(shownBy(things[0][1]), shownBy(things[1][0]));
    assert.ok(canvases[1].width <= 1400 && canvases[1].height <= 300, `${canvases[1].width} x ${canvases[1].height} for half a metre`);
    assert.ok(Math.abs(scaled[0][0] - scaled[0][1]) < 0.01, 'the words keep their shape');
    showWords('e_0', 'plate', 'EDEN'); assert.ok(shownBy(things[1][0]).width > 0, 'the other thing keeps the words'); assert.notEqual(shownBy(things[0][0]), shownBy(things[1][0]));
    slidePlane('e_board', { ...plate, w: 3.12, h: 1.755 }, 0); showWords('e_board', 'plate', 'Tides');
    assert.deepEqual([canvases.at(-1)!.width, canvases.at(-1)!.height], [910, 512], 'a board is as sharp as ever');
    forgetAllText(); assert.ok(canvases.every((c) => c.width === 0), 'nothing outlives its things');
  } finally { globals.document = previousDocument; }
});
