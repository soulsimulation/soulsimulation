// #8116: which bodies of a crowd are built first.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { CHARACTER_WIRE, CHARACTER_CLIPS } from './character-wire.ts';
import { templateFromGltf } from './people.ts';
import { HumanViews, setHumanGround } from './humans.ts';
import { firstRigs, rigsAPicture } from './rig-order.ts';

const dir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../public/modular/environment/', import.meta.url));
async function template(name:'woman'|'casual'){const loader=new GLTFLoader(),wire=CHARACTER_WIRE[name];const load=async(file:string,hash:string)=>{const b=await readFile(dir+'/'+file);assert.equal(createHash('sha256').update(b).digest('hex'),hash);return loader.parseAsync(b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),'');};const mesh=await load(wire.mesh,wire.meshSHA256);mesh.animations=(await load(wire.clips,CHARACTER_CLIPS[wire.clips].sha256)).animations;return templateFromGltf(name,mesh);}

const camera = new THREE.PerspectiveCamera(50, 1.6, 0.1, 500);
camera.position.set(0, 2, 0); camera.lookAt(0, 1, -10); camera.updateMatrixWorld();
const viewer = { eye: camera.position, frustum: new THREE.Frustum().setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse)) };
const crowd = [{ id: 'behind-near', p: [0, 0, 3] }, { id: 'far', p: [0, 0, -60] }, { id: 'near', p: [1, 0, -8] }, { id: 'behind-far', p: [0, 0, 80] }];

test('the followed body comes first, wherever it is; then those in view, nearest first; then the rest', () => {
  const order = (followed: string | null) => { let left = crowd; const out: string[] = []; while (left.length) { const [id] = firstRigs(left, { ...viewer, followed }, 1); out.push(id); left = left.filter((m) => m.id !== id); } return out; };
  assert.deepEqual(order(null), ['near', 'far', 'behind-near', 'behind-far']);
  assert.deepEqual(order('behind-far'), ['behind-far', 'near', 'far', 'behind-near']);
  assert.deepEqual(order('not here'), ['near', 'far', 'behind-near', 'behind-far']);
});
test('a frame builds no more than it may', () => {
  assert.deepEqual([...firstRigs(crowd, viewer, 0)], []);
  assert.deepEqual([...firstRigs(crowd, viewer, 2)], ['near', 'far']);
  assert.equal(firstRigs(crowd, viewer, 9).size, 4);
});
test('a crowd is built one body a frame: the followed one in the first, everyone in the end', async () => {
  const t = await template('woman'), v = new HumanViews();
  v.setTemplates([t]); setHumanGround(() => 0); v.viewer = { ...viewer, nearM: 30, farM: 60, followed: 'behind-far' };
  try {
    const frame = crowd.map((c) => ({ id: c.id, p: [...c.p] as [number, number, number], yaw: 0, walk: 0, walkDist: 0, activity: 'idle' }));
    const built: string[] = [];
    for (let i = 0; i < crowd.length; i++) {
      v.setFrame(frame, i / 60, {}, { remaining: 1 });
      for (const c of crowd) if (v.bodyObject(c.id) && !built.includes(c.id)) built.push(c.id);
      assert.equal(built.length, i + 1, 'one a frame');
    }
    assert.deepEqual(built, ['behind-far', 'near', 'far', 'behind-near']);
  } finally { v.clear(); setHumanGround(null); }
});

test('one new body a picture while pictures are short, more of them where they are long already', () => {
  assert.deepEqual([0, 1 / 60, 1 / 30, .06, .1, .133, .3, 5].map(rigsAPicture), [1, 1, 1, 1, 2, 3, 6, 6]);
});
