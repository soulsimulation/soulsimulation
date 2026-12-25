import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { adoptInstance } from './glb-instances.ts';

test('#10596: copies of a model that stand still are not sent to the card again; one that moves is, and so is one that is hidden', async () => {
  const scene = new THREE.Scene(), root = new THREE.Group(), geometry = new THREE.BoxGeometry(), material = new THREE.MeshBasicMaterial();
  scene.add(root);
  const holders = [0, 1, 2].map((i) => {
    const holder = new THREE.Group(), copy = new THREE.Mesh(geometry, material);
    holder.position.set(0.1 + i * 1.7, 0.3, -2.3); holder.rotation.y = 0.7 + i; // none of these is exact in single precision
    root.add(holder); holder.add(copy); adoptInstance('chair', holder, copy);
    return holder;
  });
  await new Promise((r) => setTimeout(r, 0));
  let frame = 0;
  const draw = () => { frame++; scene.updateMatrixWorld(); scene.onBeforeRender({ info: { render: { frame } } } as never, scene, new THREE.PerspectiveCamera(), null as never, null as never, null as never); };
  const pool = () => root.getObjectByProperty('isInstancedMesh', true) as THREE.InstancedMesh;
  const place = (i: number) => { const m = new THREE.Matrix4(); pool().getMatrixAt(i, m); return m; };
  draw();
  assert.equal(pool().count, 3, 'the three copies are drawn as one group');
  const sent = pool().instanceMatrix.version;
  draw(); draw(); draw();
  assert.equal(pool().instanceMatrix.version, sent, 'nothing moved: nothing is sent');
  holders[1].position.x += 1e-4; draw();
  assert.equal(pool().instanceMatrix.version, sent + 1, 'a tenth of a millimetre is a move');
  assert.ok(Math.abs(place(1).elements[12] - (0.1 + 1.7 + 1e-4)) < 1e-6);
  holders[2].visible = false; draw(); draw();
  assert.equal(pool().instanceMatrix.version, sent + 2, 'hidden once');
  assert.equal(place(2).elements[0], 0);
  holders[2].visible = true; draw(); draw();
  assert.equal(pool().instanceMatrix.version, sent + 3, 'shown once');
  assert.ok(Math.abs(place(2).elements[12] - 3.5) < 1e-6);
});
