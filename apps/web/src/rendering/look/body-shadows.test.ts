import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { bakedSunShadowChunk } from '../WorldLook.ts';
import { askMaps, bodyShade, BodyShadows, coarseCopy, giveBack, stepPastBodies } from './body-shadows.ts';
import type { LookRecord } from './record.ts';

const holder = (model: string, triangles: 'few' | 'many') => {
  const h = new THREE.Group(), tilt = new THREE.Group(), m = new THREE.Mesh(triangles === 'many' ? new THREE.SphereGeometry(0.28, 160, 120) : new THREE.SphereGeometry(0.28, 12, 8), new THREE.MeshStandardMaterial());
  h.userData.bodyModel = model; h.position.set(3, 1.2, 4); tilt.add(m); h.add(tilt); return { h, m };
};

test('a coarse copy keeps the outline and drops the triangles', () => {
  const from = new THREE.SphereGeometry(0.28, 160, 120), to = coarseCopy(from), p = new THREE.Vector3(); let least = 1, most = 0;
  for (let i = 0; i < to.attributes.position.count; i++) { const r = p.fromBufferAttribute(to.attributes.position, i).length(); least = Math.min(least, r); most = Math.max(most, r); }
  assert.ok(to.index!.count < from.index!.count / 4, `${to.index!.count / 3} of ${from.index!.count / 3}`);
  assert.ok(least > 0.268 && most < 0.281, `${least} to ${most}`);
});

test('packed positions: no corner of the shape is lost', () => {
  // Whole numbers of 16 bits, as the packed models hold them. Read back, -30001 / 32767 is a little less in 32 bits than in 64.
  const cube = new THREE.BoxGeometry(2, 2, 2, 40, 40, 40), p = new THREE.Vector3(), by = 30001 / 32767; assert.ok(Math.fround(-by) < -by);
  const from = new THREE.BufferGeometry(); from.setAttribute('position', new THREE.BufferAttribute(Int16Array.from(cube.attributes.position.array, (v) => Math.round(v * 30001)), 3, true)); from.setIndex(cube.index);
  const to = coarseCopy(from).attributes.position;
  for (let k = 0; k < 8; k++) {
    const corner = new THREE.Vector3(k & 1 ? by : -by, k & 2 ? by : -by, k & 4 ? by : -by); let near = Infinity; for (let i = 0; i < to.count; i++) near = Math.min(near, p.fromBufferAttribute(to, i).distanceTo(corner));
    assert.ok(near < 0.1, `the copy ends ${near} from corner ${k}`);
  }
});

test('bodies cast while they are named, and are as they were after', () => {
  const scene = new THREE.Scene(), root = new THREE.Group(); root.name = 'floaters'; scene.add(root);
  const few = holder('stand-in', 'few'), many = holder('kalama', 'many'); root.add(few.h, many.h);
  const bodies = new BodyShadows(scene), stands = () => many.m.children.filter((o) => o.userData.shadowProxy);
  bodies.update([]); assert.equal(bodies.count, 0); assert.equal(few.m.castShadow, false);
  bodies.update(['body:*']); assert.equal(bodies.count, 2); bodies.update(['body:*']); assert.equal(bodies.count, 2);
  assert.equal(few.m.castShadow, true); assert.equal(many.m.castShadow, false, 'the scan itself stays out of the maps'); assert.equal(stands().length, 1);
  few.h.userData.bodyModel = 'verdelis'; bodies.update(['body:kalama']); assert.equal(few.m.castShadow, false); assert.equal(stands().length, 1);
  bodies.dispose(); assert.equal(stands().length, 0); assert.equal(many.m.castShadow, false);
});

test('at most one coarse copy is made a frame, and all at once while nobody sees the world', () => {
  const heads = ['ada', 'kweku', 'nyx', 'mycos'].map((n) => holder(n, 'many')), stands = () => heads.filter(({ m }) => m.children.some((o) => o.userData.shadowProxy)).length;
  const scene = new THREE.Scene(), root = new THREE.Group(); root.name = 'floaters'; scene.add(root); root.add(...heads.map((h) => h.h));
  const twin = holder('ada', 'few'); twin.m.geometry = heads[0].m.geometry; root.add(twin.h);
  const bodies = new BodyShadows(scene); for (const n of [1, 2, 3, 4, 4]) { bodies.update(['body:*']); assert.equal(stands(), n); }
  assert.equal(twin.m.children.length, 1, 'a second body of the same shape needs no copy of its own');
  bodies.dispose(); assert.equal(stands(), 0);
  const first = new BodyShadows(scene); first.update(['body:*'], true); assert.equal(stands(), 4); first.dispose();
});

const count = (text: string, what: RegExp) => (text.match(what) ?? []).length;
test('a body asks both of the sun\'s maps and takes the darker, with no texture more: in a doorway neither the space nor what stands outside it is missed, and none counts twice', () => {
  const page = bakedSunShadowChunk(THREE.ShaderChunk.lights_fragment_begin), of = (t: string) => t.replace(/^[ \t]*#include +<([\w./]+)>/gm, (_, n: string) => THREE.ShaderChunk[n as 'common']);
  const fresh = () => ({ vertexShader: THREE.ShaderLib.physical.vertexShader, fragmentShader: THREE.ShaderLib.physical.fragmentShader, uniforms: {} }), samplers = /uniform [^;]*sampler/g, before = count(of(fresh().fragmentShader), samplers);
  // the map of a whole space (#10248) puts a branch of its own before the page's: there, too, a body must ask
  const whole = 'directLight.color *= ( directLight.visible && receiveShadow ) ? LOOK_SUN_SHADE : 1.0;', lights = page.includes('LOOK_SUN_SHADE') ? page : `#ifdef LOOK_SUN_SHADE\n${whole}\n#else\n${page}\n#endif`;
  const shader = fresh(); assert.equal(askMaps(shader as never, lights), true);
  const lines = shader.fragmentShader.split('\n').filter((l) => l.includes('directLight.color *=') && l.includes('bodyLit')); assert.equal(lines.length, 2);
  for (const line of lines) assert.match(line, /\? [^:]* : bodyLit\( max\( dot\( geometryNormal, directLight\.direction \), .*\) \);$/);
  assert.match(shader.fragmentShader, /min\( lit, BODY_SUN\( 0, uBodyDeep, \d+ \) \)/, 'the darker of the two, never one times the other');
  assert.equal(count(of(shader.fragmentShader), samplers), before);
  const plain = fresh(); assert.equal(askMaps(plain as never, THREE.ShaderChunk.lights_fragment_begin), false, 'a page without the second map: left alone'); assert.equal(plain.fragmentShader, fresh().fragmentShader);
  assert.equal(askMaps(fresh() as never, lights.replace(whole, whole.replace('LOOK', '2.0 * LOOK'))), false, 'a branch it does not know: left alone, with a warning');
});

test('it steps past the whole of the largest body, as large as it is in the world', () => {
  const { h, m } = holder('ada', 'many'), scene = new THREE.Scene(), root = new THREE.Group(); root.name = 'floaters'; scene.add(root); root.add(h); h.scale.setScalar(1.5); h.position.set(40, 1, -7); scene.updateMatrixWorld(true);
  const bodies = new BodyShadows(scene); bodies.update(['body:*'], true); const size = new THREE.Box3().setFromObject(m).getSize(new THREE.Vector3());
  assert.ok(bodies.deep >= Math.max(size.x, size.y, size.z) - 1e-6, `${bodies.deep} m past a body of ${size.toArray()}`); assert.ok(bodies.deep < 2 * size.length());
  stepPastBodies(bodies.deep, { near: 1, far: 401 }); assert.ok(Math.abs(bodyShade.uniforms!.uBodyDeep.value * 400 - bodies.deep) < 1e-9);
  bodies.update([]); assert.equal(bodies.deep, 0); bodies.dispose();
});

test('only named bodies, and none on phones', () => {
  const { h, m } = holder('kalama', 'few'), other = new THREE.Mesh(m.geometry, m.material), asks = (o: THREE.Object3D, bodies: string[], tier: 'full' | 'phone' = 'full') => bodyShade.applies(m.material, o, { subjects: { bodies } } as unknown as LookRecord, tier);
  assert.ok(h.children.length); assert.equal(asks(m, ['body:*']), true); assert.equal(asks(m, ['body:ada']), false); assert.equal(asks(m, []), false); assert.equal(asks(other, ['body:*']), false); assert.equal(asks(m, ['body:*'], 'phone'), false);
});

test('what a surface asks nearer to the sun is written down for whoever stands on the ground, and taken back with the look', () => {
  const { shadow } = new THREE.DirectionalLight(); shadow.bias = -0.0002; shadow.camera.near = 1; shadow.camera.far = 400;
  giveBack(shadow); assert.ok(Math.abs(shadow.camera.userData.nearer - 0.0798) < 1e-9); giveBack(shadow, false); assert.equal(shadow.camera.userData.nearer, 0);
});
