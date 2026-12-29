// #9588: with the look on, the page's targets keep their number of samples when it lowers its sharpness: with another number the driver
// finishes every program anew, a stop of 2.8 s in the middle of a visit.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import * as THREE from 'three';
import { WorldPost, sceneFinish } from '../WorldLook.ts';
import { AsPage } from './as-page.ts';

/** One renderer, one view and a mirror in it; `at` draws a frame at a sharpness and says what the scene and the mirror were drawn into. */
function visit(look: boolean, renderer = canvas()) {
  const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(), post = new WorldPost(), beside = new AsPage(64), on = () => { sceneFinish.set(scene, { ownContact: false, begin() {}, end() {}, finish: () => true }); };
  if (look) on();
  return { renderer, on, at: (ratio: number) => { renderer.ratio = ratio; renderer.drawn.length = 0; post.render(renderer as unknown as THREE.WebGLRenderer, scene, camera); assert.equal(post.failed, false); return [renderer.drawn.find((d) => d.scene === scene)!.into!.samples, beside.target(renderer as unknown as THREE.WebGLRenderer, scene).samples]; } };
}
function canvas() {
  const drawn: { scene: THREE.Scene; into: THREE.WebGLRenderTarget | null }[] = []; let to: THREE.WebGLRenderTarget | null = null;
  return { ratio: 1, drawn, info: { autoReset: true, reset() {} }, getPixelRatio() { return this.ratio; }, getDrawingBufferSize(v: THREE.Vector2) { return v.set(1000 * this.ratio, 600 * this.ratio); },
    getRenderTarget: () => to, setRenderTarget: (t: THREE.WebGLRenderTarget | null) => { to = t; }, render: (scene: THREE.Scene) => { drawn.push({ scene, into: to }); } };
}

test('with the look a renderer keeps the samples of its first picture, in the page\'s target and in a mirror\'s, whatever its sharpness', () => {
  const dense = visit(true); for (const ratio of [2, 1.7, 1.44, 1.22, 0.75, 2]) assert.deepEqual(dense.at(ratio), [2, 2], `${ratio}`);
  const plain = visit(true); for (const ratio of [1.25, 1, 0.75, 1.25, 2]) assert.deepEqual(plain.at(ratio), [4, 4], `${ratio}`);
  assert.deepEqual(visit(true, dense.renderer).at(1), [2, 2], 'another world on the same canvas'); assert.deepEqual(visit(true).at(1), [4, 4], 'a new canvas chooses for itself');
});
test('without the look the page goes by its sharpness as ever, and leaves nothing for a look that comes later', () => {
  const page = visit(false); for (const [ratio, n] of [[2, 2], [1.7, 2], [1.44, 4], [1, 4], [1.5, 2], [1.44, 4]]) assert.deepEqual(page.at(ratio), [n, n], `${ratio}`);
  page.on(); assert.deepEqual(page.at(2), [2, 2]); assert.deepEqual(page.at(1), [2, 2]);
});
