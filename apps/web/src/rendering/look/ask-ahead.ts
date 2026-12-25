// #10212: the programs of the first picture, asked for before there is one, behind the page's cover.
//
// A world is built thing after thing, then the page waits for its first data and models, and only the first picture asked for its programs:
// on a first visit to Eden 45 in one go, and the cover stayed for as long as the driver took. What stands already and will be seen can be asked for at
// once. Nobody writes down what a world needs: three keeps a program under a key of all that goes into it, so the first picture finds each
// early one that is still right. Where a thing has changed meanwhile (its picture came, it was merged, there is a light more) the early one
// was made in vain and the draw asks for its own, as ever. Too much or too little, never wrong.
import * as THREE from 'three';
import { kindOf } from './first-picture.ts';

type Program = { isReady?(): boolean };
/** So many programs at most are with the driver at a time: the world's own pictures and shapes still go through the same hands. And once it stands. */
const AT_ONCE = 6, STANDS_AT_ONCE = 16;
/** So long a turn may ask, and so long it then leaves the page to the building of the world. Once that stands the page mostly waits, and the pools
 *  of its plants and small things have only just come: they are most of what a first picture needs. */
const TURN_MS = 4, STANDS_TURN_MS = 16, EVERY_MS = 50;
/** So many corners of a shape say roughly how large it is; and a thing so far beside the picture still counts as in it. */
const CORNERS = 64, MARGIN_M = 2;

export type Ahead = { renderer: THREE.WebGLRenderer; scene: THREE.Scene;
  /** Where the first picture will be seen from; null: nobody knows yet, and nothing is asked for. */
  view: () => THREE.Camera | null;
  dress: (m: THREE.Material, o: THREE.Object3D) => void;
  /** What the look will put on this thing in place of its own material with the first frame; null: nothing. */
  instead?: (m: THREE.Material, o: THREE.Object3D) => THREE.Material | null;
  /** Another number: the world has come to stand, and what was out of the picture before is looked at once more. */
  round?: () => number;
  /** The world is built; its first data and pictures may still be on their way. */
  built?: () => boolean;
  notes?: AheadNotes;
  /** False once the first frame begins: from then on the frames ask for themselves. */
  going: () => boolean };

/** What it came to (`__lookAhead` in the page): turns, and those that found the driver full; requests, the new programs among them, and what the
 *  last turn left; ms spent looking through the scene and asking; how often the lights had changed and all was asked for again. */
const none = () => ({ turns: 0, full: 0, asked: 0, made: 0, left: 0, looking: 0, asking: 0, again: 0 });
export const aheadNotes = () => ({ building: none(), stands: none() });
export type AheadNotes = ReturnType<typeof aheadNotes>;

export async function askAhead({ renderer, scene, view, dress, going, instead = () => null, round = () => 0, built = () => false, notes = aheadNotes() }: Ahead): Promise<void> {
  const programs = renderer.info.programs as unknown as Program[] | null; if (!programs) return;
  let asked = new WeakMap<THREE.Material, { version: number; kinds: Set<string> }>(), known = new WeakMap<THREE.Object3D, Known>(), under = '', making: Program[] = [], stood = round();
  for (;;) {
    await new Promise((r) => { setTimeout(r, EVERY_MS); }); if (!going()) return;
    const stands = built(), most = stands ? STANDS_AT_ONCE : AT_ONCE, note = stands ? notes.stands : notes.building; note.turns++;
    making = making.filter((p) => programs.includes(p) && p.isReady?.() === false); if (making.length >= most) { note.full++; continue; }
    const from = view(); if (!from) continue;
    if (stood !== round()) { stood = round(); known = new WeakMap(); }
    const seen = picture(from), todo: { material: THREE.Material; object: THREE.Object3D; kind: string; away: number }[] = [], pools = new Map<THREE.BufferGeometry, THREE.InstancedMesh[]>(), left: { mesh: THREE.Mesh; away: number }[] = [], lights: THREE.Object3D[] = [], began = performance.now();
    let now = `${renderer.toneMapping} ${renderer.shadowMap.enabled} ${renderer.shadowMap.type} ${!!scene.fog} ${scene.environment?.id} `;
    const want = (object: THREE.Object3D, material: THREE.Material | THREE.Material[], kind: string, away: number) => { for (const m of Array.isArray(material) ? material : [material]) { const had = asked.get(m); if (had?.version !== m.version || !had.kinds.has(kind)) todo.push({ material: m, object, kind, away }); } };
    const look = (object: THREE.Object3D) => {
      if (!object.visible) return;
      if ((object as THREE.Light).isLight) { now += object.type + (object.castShadow ? '! ' : ' '); lights.push(object); }
      const { material, count = 0, instanceMatrix } = object as THREE.InstancedMesh, { version = 0 } = instanceMatrix ?? {};
      if (material && !object.userData.shadowProxy) {
        let k = known.get(object); if (!k || k.material !== material || k.count !== count || k.away === null && k.version !== version) known.set(object, k = { material, count, version, kind: kindOf(object), away: awayFrom(object, seen) });
        if (instanceMatrix) { const { geometry } = object as THREE.InstancedMesh, same = pools.get(geometry); if (same) same.push(object as THREE.InstancedMesh); else pools.set(geometry, [object as THREE.InstancedMesh]); }
        if (k.away !== null) { if (neverDrawn(object)) left.push({ mesh: object as THREE.Mesh, away: k.away }); else want(object, material, k.kind, k.away); }
      }
      for (const c of object.children) look(c);
    };
    look(scene);
    // what moves is drawn by a pool (../../MotionInstancer.ts) whose places are filled in by the first frame: until then its originals say where it is
    for (const { mesh, away } of left) { const pool = pools.get(mesh.geometry)?.find((p) => p.material === mesh.material && p.receiveShadow === mesh.receiveShadow); if (pool) want(pool, pool.material, known.get(pool)!.kind, away); }
    // the lights and the rest of the scene go into every program: only when they were the same twice running is anything asked for
    const looked = performance.now(); note.looking += looked - began;
    if (now !== under) { under = now; asked = new WeakMap(); note.again++; continue; }
    todo.sort((a, b) => a.away - b.away); const until = looked + (stands ? STANDS_TURN_MS : TURN_MS); note.left = todo.length;
    for (const { material, object, kind } of todo) {
      if (making.length >= most || performance.now() >= until) break;
      note.left--;
      let had = asked.get(material); if (had?.version === material.version && had.kinds.has(kind)) continue; // by the thing before it
      const { length } = programs, worn = instead(material, object) ?? material; dress(worn, object);
      compile(renderer, Object.create(object, { children: { value: [] }, material: { value: worn } }) as THREE.Object3D, from, scene, lights);
      if (had?.version !== material.version) asked.set(material, had = { version: 0, kinds: new Set() });
      had.kinds.add(kind); had.version = material.version; // dressing it and three itself count it up
      making.push(...programs.slice(length)); note.asked++; note.made += programs.length - length;
    }
    note.asking += performance.now() - looked;
  }
}
/** three looks for lights in the whole scene each time, for one program as for all of them. They are known here: for this one call the scene names them. */
function compile(renderer: THREE.WebGLRenderer, thing: THREE.Object3D, from: THREE.Camera, scene: THREE.Scene, lights: readonly THREE.Object3D[]) {
  Object.defineProperty(scene, 'traverseVisible', { configurable: true, value: (each: (o: THREE.Object3D) => void) => { for (const l of lights) each(l); } });
  try { renderer.compile(thing, from, scene); } catch { /* the draw asks */ } finally { delete (scene as Partial<THREE.Scene>).traverseVisible; }
}

/** three goes by a thing's own size before its shape's: marked like this (NEVER_DRAWN in MotionInstancer.ts) it is only here to be found and touched. */
const neverDrawn = (o: THREE.Object3D) => (o as THREE.InstancedMesh).boundingSphere?.radius === -Infinity;
/** A thing as it was looked at; and how far from the eye, null: not in the picture. A pool of equal things is there before their places are. */
type Known = { material: THREE.Material | THREE.Material[]; count: number; version: number; kind: string; away: number | null };
type Picture = { sides: THREE.Plane[]; eye: THREE.Vector3 };
function picture(camera: THREE.Camera): Picture {
  const f = new THREE.Frustum().setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse), camera.coordinateSystem);
  return { sides: f.planes.slice(0, 4), eye: new THREE.Vector3().setFromMatrixPosition(camera.matrixWorld) };
}

const ball = new THREE.Sphere(), at = new THREE.Vector3(), one = new THREE.Matrix4();
/** Read only. three's own way to ask for a thing's size keeps the answer for good, and this one is still being built: it would be left out of a
 *  picture later. And what three last worked out for the place of a thing that was moved while frozen is out of date. */
function awayFrom(object: THREE.Object3D, { sides, eye }: Picture): number | null {
  const { isInstancedMesh, count, instanceMatrix, geometry, frustumCulled } = object as THREE.InstancedMesh, size = geometry && sizeOf(geometry); if (!size) return null;
  const place = placeOf(object), here = () => {
    if (!(ball.radius > 0) || !sides.every((p) => p.distanceToPoint(ball.center) >= -ball.radius - MARGIN_M)) return null;
    return Math.max(0, ball.center.distanceTo(eye) - ball.radius);
  };
  if (!isInstancedMesh) { ball.copy(size).applyMatrix4(place); return frustumCulled ? here() : 0; }
  for (let i = 0; i < count; i++) { ball.copy(size).applyMatrix4(one.fromArray(instanceMatrix.array, i * 16).premultiply(place)); const away = here(); if (away !== null) return away; }
  return null;
}
function placeOf(object: THREE.Object3D): THREE.Matrix4 {
  const m = new THREE.Matrix4(); for (let o: THREE.Object3D | null = object; o; o = o.parent) m.premultiply(o.matrixAutoUpdate ? one.compose(o.position, o.quaternion, o.scale) : o.matrix); return m;
}
const sizes = new WeakMap<THREE.BufferGeometry, THREE.Sphere>();
function sizeOf(geometry: THREE.BufferGeometry): THREE.Sphere | null {
  const had = geometry.boundingSphere ?? sizes.get(geometry); if (had) return had;
  const p = geometry.attributes?.position; if (!p?.count) return null;
  const box = new THREE.Box3(), step = Math.max(1, Math.floor(p.count / CORNERS)); for (let i = 0; i < p.count; i += step) box.expandByPoint(at.fromBufferAttribute(p, i));
  const size = box.getBoundingSphere(new THREE.Sphere()); size.radius = Math.max(0.01, size.radius); sizes.set(geometry, size); return size;
}
