// A bugbot for the page: three levels of one skinned shape, its glaze, and the walk that moves its bones.
import * as THREE from 'three';
import type { Creature, Options } from '../looks.ts';
import { markShadowProxy } from '../../gen-mesh/shadow-proxy.ts';
import { make as makeHere, type Ask, type Made, type Shape } from './made.ts';
import { Contact } from './contact.ts';
import { undo } from './math.ts';
import { COLOURINGS, type Picture } from './paint.ts';
import { RIG, type Level } from './shape.ts';
import { chance, Walk, type Ahead, type State } from './walk.ts';

/** From how many metres each level is drawn. */
const LEVELS: [Level, number][] = [['near', 0], ['middle', 3], ['far', 11]];
const PICTURE = 1024;
/** The size painted first, for all glazes before the first fine one: a sixteenth of the work, and what a page without a worker keeps. */
const SKETCH = PICTURE / 4;
/** Steps between two questions what a body mirrors. */
const ASK = 30;
/** Not "eden-ceramic": the look's glaze for buildings is laid out in the world and would slide over a body that walks. */
export const GLAZE = 'bugbot-glaze';

/** 0.7 to 1 times the largest (400 mm across the feet). */
export const sizeOf = (seed: number) => 0.7 + 0.3 * chance(seed, 101);
/** Every third is amber; the others share the rest. */
export const colouringOf = (seed: number) => { const names = Object.keys(COLOURINGS), u = chance(seed, 102); return u < 1 / 3 ? names[0] : names[1 + Math.floor((u - 1 / 3) * 1.5 * (names.length - 1))]; };

// ---- made once for all, by a worker that ends when nothing is asked of it
let worker: Worker | null = null, asked = 0;
const waiting = new Map<number, { ask: Ask; done(m: Made): void; failed(e: unknown): void }>();
let busy = false, alone = typeof Worker === 'undefined';
/** No worker, or it broke: made on this thread, one thing at a time with a pause for the page between, and painted smaller. */
async function here() {
  alone = true; worker?.terminate(); worker = null; if (busy) return; busy = true;
  for (let next; (next = waiting.entries().next().value);) {
    const [id, { ask, done, failed }] = next; waiting.delete(id);
    try { done(makeHere('paint' in ask ? { ...ask, size: SKETCH } : ask)); } catch (e) { failed(e); }
    await new Promise((r) => setTimeout(r, 30));
  }
  busy = false;
}
function made<T extends Made>(ask: Ask): Promise<T> {
  return new Promise<Made>((done, failed) => {
    const id = ++asked; waiting.set(id, { ask, done, failed });
    if (alone || busy) { void here(); return; }
    try {
      if (!worker) {
        worker = new Worker(new URL('./made.worker.ts', import.meta.url), { type: 'module' });
        worker.onmessage = ({ data }: MessageEvent<{ id: number; made: Made }>) => { const w = waiting.get(data.id); waiting.delete(data.id); w?.done(data.made); if (!waiting.size) { worker?.terminate(); worker = null; } };
        worker.onerror = () => void here();
      }
      worker.postMessage({ id, ask });
    } catch { void here(); }
  }) as Promise<T>;
}

type Coat = { material: THREE.MeshStandardMaterial; ready: Promise<void>; /** The same for bodies that stand in a space with a mirror of its own. */ inside: THREE.MeshStandardMaterial | null };
type Shared = { shapes: Promise<THREE.BufferGeometry[]>; relief: THREE.DataTexture; shine: THREE.DataTexture; glazes: Map<string, Coat>; users: number };
let shared: Shared | null = null;
function picture(data: Uint8Array | null, size: number, colour: boolean) {
  const t = new THREE.DataTexture(data as Uint8Array<ArrayBuffer> | null, size, size, THREE.RGBAFormat);
  t.colorSpace = colour ? THREE.SRGBColorSpace : THREE.NoColorSpace; t.magFilter = THREE.LinearFilter; t.minFilter = THREE.LinearMipmapLinearFilter; t.generateMipmaps = true; t.anisotropy = 8;
  return t;
}
/** Another size needs new room on the card, so the old picture's is given back first. */
const fill = (t: THREE.DataTexture, p: Picture, data: Uint8Array) => { t.dispose(); t.image = { data: data as Uint8Array<ArrayBuffer>, width: p.size, height: p.size }; t.needsUpdate = true; };
function share(): Shared {
  if (shared) return shared;
  const shapes = Promise.all(LEVELS.map(async ([level]) => {
    const s = await made<Shape>({ shape: level }), g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.BufferAttribute(s.position, 3)); g.setAttribute('normal', new THREE.BufferAttribute(s.normal, 3)); g.setAttribute('uv', new THREE.BufferAttribute(s.uv, 2));
    g.setAttribute('skinIndex', new THREE.BufferAttribute(s.joint, 4)); g.setAttribute('skinWeight', new THREE.BufferAttribute(s.weight, 4)); g.setIndex(new THREE.BufferAttribute(s.index, 1));
    g.boundingSphere = ROUND.clone(); g.name = `bugbot-${level}`;
    return g;
  }));
  return shared = { shapes, relief: picture(null, 1, false), shine: picture(null, 1, false), glazes: new Map(), users: 0 };
}
function glaze(all: Shared, name: string) {
  const known = all.glazes.get(name); if (known) return known;
  const first = all.glazes.size === 0, map = picture(null, 1, true);
  const material = new THREE.MeshStandardMaterial({ name: GLAZE, map, normalMap: all.relief, roughnessMap: all.shine, metalnessMap: all.shine, aoMap: all.shine, roughness: 1, metalness: 1 });
  const paint = (size: number) => made<Picture>({ paint: name, size, colourOnly: !first }).then((p) => { fill(map, p, p.colour); if (first) { fill(all.relief, p, p.relief); fill(all.shine, p, p.shine); } });
  const ready = paint(SKETCH);
  // The fine picture is asked for once the coarse one is here, so behind the coarse ones of all other glazes; without it the coarse one stays.
  void ready.then(() => { if (shared === all && !alone) return paint(PICTURE); }).catch(() => {});
  const g: Coat = { material, ready, inside: null }; all.glazes.set(name, g); return g;
}
/** Drawn into the sun's map as much nearer to the sun as surfaces there ask from (`giveBack`, rendering/look/body-shadows.ts),
 *  the legs' shadow reaches the feet. Metres in the world, whatever the body's size; seen from the sun its outline stays. */
const toFeet: THREE.Object3D['onBeforeShadow'] = (_renderer, mesh, _camera, sun) => { mesh.modelViewMatrix.elements[14] += (sun.userData.nearer as number | undefined) ?? 0; };
/** The nearest level lets the middle one cast its shadow: no shadow shows the difference. Drawn into the shadow maps only. */
function caster(shape: THREE.BufferGeometry, skeleton: THREE.Skeleton): THREE.SkinnedMesh {
  unseen ??= new THREE.MeshBasicMaterial({ name: 'shadow-proxy', colorWrite: false, depthWrite: false });
  const m = new THREE.SkinnedMesh(shape, unseen); m.name = 'shadow-proxy'; m.bindMode = THREE.DetachedBindMode; m.bind(skeleton, new THREE.Matrix4()); m.boundingSphere = ROUND.clone();
  m.castShadow = true; m.onBeforeShadow = toFeet; markShadowProxy(m); return m;
}
let unseen: THREE.MeshBasicMaterial | null = null;
/** Everything it can reach in any pose, feelers and lifted feet too. */
const ROUND = new THREE.Sphere(new THREE.Vector3(0, 0.19, 0), 0.34);

export function make(seed: number, options: Options = {}): Creature {
  const size = options.size ?? sizeOf(seed), all = share(), walk = new Walk(RIG, seed, size, options.ground), object = new THREE.LOD(); all.users++;
  object.name = 'bugbot'; object.visible = false; object.scale.setScalar(size);
  // The walk gives every bone's place itself, so the bones are bare matrices and hang in no scene.
  const bones = RIG.map((b) => { const o = new THREE.Bone(); o.name = b.name; o.matrixWorld.fromArray(b.bind); return o; });
  const skeleton = new THREE.Skeleton(bones, RIG.map((b) => new THREE.Matrix4().fromArray(undo(b.bind))));
  const coat = glaze(all, options.colouring && options.colouring in COLOURINGS ? options.colouring : colouringOf(seed));
  const meshes: THREE.SkinnedMesh[] = [], contact = new Contact(2);
  let gone = false, stepped = false, made = false, steps = Math.floor(chance(seed, 103) * ASK);
  const dress = () => {
    const { x, y, z } = walk.place, m = options.mirror?.(x, y + 0.2 * size, z) ?? null; let wear = coat.material;
    if (m) { wear = coat.inside ??= coat.material.clone(); wear.name = GLAZE; if (wear.envMap !== m.map) { wear.envMap = m.map; wear.needsUpdate = true; } wear.envMapIntensity = m.strength; }
    for (const mesh of meshes) mesh.material = wear;
  };
  const ready = Promise.all([all.shapes, coat.ready, all.glazes.values().next().value!.ready]).then(([shapes]) => {
    if (gone) return;
    shapes.forEach((shape, i) => {
      const mesh = new THREE.SkinnedMesh(shape, coat.material); mesh.name = shape.name; mesh.bindMode = THREE.DetachedBindMode; mesh.bind(skeleton, new THREE.Matrix4()); mesh.boundingSphere = ROUND.clone();
      mesh.castShadow = i > 0; mesh.onBeforeShadow = toFeet; mesh.receiveShadow = true; meshes.push(mesh); if (!i) mesh.add(caster(shapes[1], skeleton)); if (contact.meshes[i]) mesh.add(contact.meshes[i]); object.addLevel(mesh, LEVELS[i][1], 0.08);
    });
    made = true; object.visible = stepped; dress();
  });
  return {
    object, size, ready,
    step(state: State, dt: number, at: Ahead) {
      const pose = walk.step(state, dt, at), g = walk.place;
      object.position.set(g.x, g.y, g.z); object.rotation.set(0, g.yaw, 0);
      for (let i = 0; i < bones.length; i++) bones[i].matrixWorld.fromArray(pose[i]);
      const { at: feet, up, ax, az } = walk.soles(); contact.step(feet, up, ax, az);
      stepped = true; object.visible = made; if (made && options.mirror && ++steps % ASK === 0) dress();
    },
    dispose() {
      if (gone) return; gone = true; object.removeFromParent(); skeleton.dispose(); contact.dispose();
      if (--all.users || shared !== all) return;
      shared = null; all.relief.dispose(); all.shine.dispose(); for (const g of all.glazes.values()) { g.material.map?.dispose(); g.material.dispose(); g.inside?.dispose(); }
      void all.shapes.then((s) => s.forEach((g) => g.dispose()));
    },
  };
}
