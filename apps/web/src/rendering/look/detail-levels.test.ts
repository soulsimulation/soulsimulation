import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import type { GLTF } from 'three/addons/loaders/GLTFLoader.js';
import { addShadowProxy, trackShadowProxies } from '../../gen-mesh/shadow-proxy.ts';
import { levelSource, placeModel, type PlacedModel } from '../../gen-mesh/placed-models.ts';
import { WorldVisibilityInstances } from '../../WorldVisibilityInstances.ts';
import { detailLevels, distanceTo, measureShape, pickLevel, type AssetLevels } from './detail-levels.ts';
import type { LookFrameContext } from './registry.ts';

const sha = (c: string) => c.repeat(64), rule = { edgePx: 8, hysteresis: 0.25 };
/** A hollow room 200 across, its walls cut into triangles about 10 across. */
const room = () => new THREE.BoxGeometry(200, 60, 200, 20, 6, 20);
const file = (geometry: THREE.BufferGeometry, material: THREE.Material) => { const scene = new THREE.Group(); scene.add(new THREE.Mesh(geometry, material)); return { scene, scenes: [scene], animations: [], userData: {} } as unknown as GLTF; };

void test('the coarsest level with short enough edges, and a camera at the switch does not flip', () => {
  assert.equal(pickLevel([2, 5, 20], 1, rule), 1);
  assert.equal(pickLevel([30, 50, 90], 2, rule), 0, 'the finest there is, when none is enough');
  assert.equal(pickLevel([4, 9, 20], 1, rule), 0, 'finer as soon as its own edges are too long');
  assert.equal(pickLevel([3, 7, 20], 0, rule), 0, 'not back yet'); assert.equal(pickLevel([3, 5.9, 20], 0, rule), 1);
});

void test('near means near a wall, not near the centre', () => {
  const shape = measureShape(new THREE.Mesh(room()));
  assert.equal(shape.triangles, 2 * (2 * 20 * 6 + 2 * 20 * 6 + 2 * 20 * 20)); assert.ok(Math.abs(shape.edge - 10) < 0.01, String(shape.edge));
  assert.ok(distanceTo(shape, { x: 0, y: 0, z: 0 }) > 20, 'the middle of the room is far from every wall');
  assert.equal(distanceTo(shape, { x: 101, y: 0, z: 3 }), 0); assert.ok(Math.abs(distanceTo(shape, { x: 180, y: 0, z: 0 }) - 80) < shape.cell + 0.01);
});

/** One view with one placed thing; `run` draws frames with the camera `x` metres from its middle. */
function view(t: import('node:test').TestContext, gltf: GLTF, { finer = true, levels = [] as readonly AssetLevels[] } = {}) {
  const scene = new THREE.Scene(), thing = new THREE.Group(), object = new THREE.Group(), model = gltf.scene.clone(), camera = new THREE.PerspectiveCamera(45, 1, 0.1, 5000);
  object.add(model); thing.add(object); scene.add(thing); thing.scale.setScalar(2); scene.updateMatrixWorld(true);
  const placed: PlacedModel = { gltf, object, model }; placeModel(placed);
  let fed = 0; const target = { current: null as unknown };
  const renderer = { domElement: { clientHeight: 1000 }, getRenderTarget: () => target.current, setRenderTarget: (x: unknown) => { target.current = x; }, render: () => { fed++; } } as unknown as THREE.WebGLRenderer;
  const feature = detailLevels(), detail = { levels, edgePx: 8, hysteresis: 0.25, ahead: 1.5, finer }, ctx = { renderer, scene, camera, record: { detail }, changed: true } as unknown as LookFrameContext;
  let stop = feature.start!(ctx) as () => void; t.after(() => { stop(); object.removeFromParent(); levelSource.load = null; });
  const run = async (x: number, frames = 80) => { camera.position.set(x, 0, 0); for (let i = 0; i < frames; i++) { feature.frame!(ctx); ctx.changed = false; if (i % 10 === 0) await new Promise((r) => setTimeout(r)); } };
  return { scene, thing, object, model, run, off: () => stop(), on: () => { stop = feature.start!(ctx) as () => void; ctx.changed = true; }, fed: () => fed, drawn: () => object.children[0] };
}

void test('the near level is fetched ahead, drawn near, left when far, and rays meet the placed file', async (t) => {
  const clay = new THREE.MeshStandardMaterial({ name: 'clay', map: new THREE.Texture() }), asked: string[] = [];
  const near = file(new THREE.BoxGeometry(200, 60, 200, 80, 24, 80), new THREE.MeshStandardMaterial({ name: 'clay' }));
  levelSource.load = async (s) => { asked.push(s); return near; };
  const v = view(t, file(room(), clay), { levels: [{ of: 'cl*', levels: [{ file: sha('a'), triangles: 16 * 2 * (4 * 20 * 6 + 2 * 20 * 20) }] }] });
  let told = 0; v.object.addEventListener('childadded', () => told++);
  await v.run(9000); assert.deepEqual(asked, []); assert.equal(v.drawn(), v.model);
  await v.run(4500); assert.deepEqual(asked, [sha('a')]); assert.equal(v.drawn(), v.model, 'fetched ahead, not drawn'); assert.ok(v.fed() > 0); assert.equal(told, 0);
  await v.run(2000, 3); assert.notEqual(v.drawn(), v.model); assert.equal(v.object.children.length, 1); assert.equal(told, 1, 'the thing is told, so its shadow is redrawn');
  const mesh = v.drawn().children[0] as THREE.Mesh; assert.equal(mesh.material, clay, 'a bare level wears the material of its name');
  assert.equal(mesh.geometry.drawRange.count, Infinity); assert.equal(Object.keys(mesh.geometry.attributes).length, 3); assert.ok(mesh.geometry.index);
  const hits = new THREE.Raycaster(new THREE.Vector3(1000, 1, 1), new THREE.Vector3(-1, 0, 0)).intersectObject(v.thing, true);
  assert.ok(hits.length && hits.every((h) => h.object === mesh)); assert.ok(Math.abs(hits[0].point.x - 200) < 1e-3); assert.ok(hits[0].faceIndex! < 2 * (4 * 20 * 6 + 2 * 20 * 20));
  v.off(); assert.equal(v.drawn(), v.model); v.on(); await v.run(2000, 2); assert.notEqual(v.drawn(), v.model, 'switched on again without a load'); assert.equal(asked.length, 1);
  await v.run(9000, 3); assert.equal(v.drawn(), v.model); assert.equal(told, 4);
});

void test('a phone takes coarser levels only; a second copy, a failed load and a missing declaration keep the file', async (t) => {
  const asked: string[] = [], levels: AssetLevels[] = [{ of: 'glaze', levels: [{ file: sha('a'), triangles: 1e6 }, { file: sha('b'), triangles: 100 }] }], glaze = () => new THREE.MeshStandardMaterial({ name: 'glaze' });
  levelSource.load = async (s) => { asked.push(s); return file(new THREE.BoxGeometry(200, 60, 200), new THREE.MeshStandardMaterial()); };
  const phone = view(t, file(room(), glaze()), { finer: false, levels });
  await phone.run(500); assert.deepEqual(asked, []); await phone.run(60000); assert.deepEqual(asked, [sha('b')]); assert.notEqual(phone.drawn(), phone.model);
  const again = new THREE.Group(); again.add(new THREE.Group()); placeModel({ gltf: file(room(), new THREE.MeshStandardMaterial()), object: again, model: again.children[0] }); assert.notEqual(phone.drawn(), phone.model);

  const gltf = file(room(), glaze()), one = view(t, gltf, { levels }); await one.run(500); assert.notEqual(one.drawn(), one.model);
  placeModel({ gltf, object: again, model: again.children[0] }); assert.equal(one.drawn(), one.model, 'the pool of copies is made from the file itself');

  levelSource.load = () => Promise.reject(Error('gone')); const warn = t.mock.method(console, 'warn', () => {});
  const broken = view(t, file(room(), glaze()), { levels });
  await broken.run(500); assert.equal(broken.drawn(), broken.model); assert.equal(warn.mock.callCount(), 1);
  const plain = view(t, file(room(), new THREE.MeshStandardMaterial()), { levels }); await plain.run(500); assert.equal(plain.drawn(), plain.model); assert.equal(warn.mock.callCount(), 1);
});

void test('a file whose casters were merged into one shadow casts it again when it comes back', async (t) => {
  const gltf = file(room(), new THREE.MeshStandardMaterial({ name: 'clay' })); gltf.scene.add(new THREE.Mesh(room(), new THREE.MeshStandardMaterial()));
  gltf.scene.traverse((o) => { o.castShadow = true; }); assert.equal(addShadowProxy(gltf.scene), 2);
  levelSource.load = async () => file(room(), new THREE.MeshStandardMaterial());
  const v = view(t, gltf, { levels: [{ of: 'clay', levels: [{ file: sha('a'), triangles: 1e6 }] }] }); trackShadowProxies(v.object); const proxy = v.model.getObjectByName('shadow-proxy')!, hook = v.scene.getObjectByName('shadow-proxy hook')!;
  const shadow = () => { (hook.onBeforeShadow as () => void)(); const cast = proxy.visible; (hook.onBeforeRender as () => void)(); return cast; };
  assert.ok(shadow()); await v.run(500); assert.notEqual(v.drawn(), v.model); shadow();
  await v.run(90000, 3); assert.equal(v.drawn(), v.model); assert.ok(shadow()); assert.ok(!proxy.visible);
});

void test('the page\'s own rays meet a level by the cells of the placed file: the same hits, for a small share of the triangles (#10655)', async (t) => {
  levelSource.load = async () => file(new THREE.BoxGeometry(200, 60, 200), new THREE.MeshStandardMaterial());
  const v = view(t, file(new THREE.BoxGeometry(200, 60, 200, 100, 30, 100), new THREE.MeshStandardMaterial({ name: 'clay', side: THREE.DoubleSide })), { levels: [{ of: 'clay', levels: [{ file: sha('a'), triangles: 100 }] }] });
  await v.run(60000); assert.notEqual(v.drawn(), v.model); v.thing.position.set(7, 0, 3); v.scene.updateMatrixWorld(true);
  const stock = THREE.Ray.prototype.intersectTriangle, rays = new WorldVisibilityInstances(); let n = 0; t.after(() => { THREE.Ray.prototype.intersectTriangle = stock; });
  THREE.Ray.prototype.intersectTriangle = function (...a) { n++; return stock.apply(this, a); };
  let plainly = 0, cells = 0, met = 0;
  for (let i = 0; i < 40; i++) {
    const a = i * 0.7, from = new THREE.Vector3(Math.cos(a) * 600, (i % 7) * 12 - 20, Math.sin(a) * 600), ray = new THREE.Raycaster(from, new THREE.Vector3(Math.sin(i) * 90, 5, Math.cos(i) * 90).sub(from).normalize(), 0, i % 2 ? 900 : Infinity);
    n = 0; const want = ray.intersectObject(v.scene, true)[0]; plainly += n; n = 0; const got = rays.nearest([v.scene], ray)[0]; cells += n;
    assert.equal(got?.object, want?.object); assert.equal(got?.faceIndex === undefined, want?.faceIndex === undefined); if (want) { met++; assert.ok(Math.abs(got!.distance - want.distance) < 1e-6); }
  }
  t.diagnostic(`triangles tried by 40 rays: ${plainly}, by cells ${cells}`); assert.ok(met > 20); assert.ok(cells < plainly / 20);
});
