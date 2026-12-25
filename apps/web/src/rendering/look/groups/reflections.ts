// #9596: glass mirrors the inside of the space it stands in: one picture of it from one point (../inside-mirror.ts), in
// place of the sky's light those materials read, so no texture lookup is added. `full` only.
import * as THREE from 'three';
import { isFilm, isPane, setFilmReflection } from '../glass-film.ts';
import { InsideMirror } from '../inside-mirror.ts';
import { insertShaderText } from '../material-hooks.ts';
import { placedFiles } from '../placed-files.ts';
import { registerLookFrame, registerLookPatch, type LookFrameContext } from '../registry.ts';
import { arrivalOver } from '../../../arrival-marks.ts';
import type { LookRecord } from '../record.ts';
import { lookMatches } from './subjects.ts';
import { volumeLamps } from './volume.ts';

export const reflections = {
  /** Which bodies mirror the inside of `subjects.box`: round ones, panes. */
  orbs: false,
  glass: false,
  /** Strength of what they mirror; 1 is physical. What stands inside is darker than the sky it hides, so at 1 a body shows less. */
  strength: 1,
  /** Where the picture is taken, world metres; null: the middle of the box, a quarter of the way up. */
  at: null as readonly [number, number, number] | null,
  /** Height of the ground inside, metres; null: the foot of the box. */
  floor: null as number | null,
  /** What is mirrored stands on the round wall that fits the box, and on that ground, and not infinitely far away. */
  near: true,
  /** Pixels along one side of the cube: a power of two. The sky's light has 128, and with that no program is made anew. */
  size: 128,
  /** What would be smaller than this many of those pixels is left out. */
  least: 2,
  /** Taken again when the sun has gone this many degrees, or the light or what stands there has changed; */
  turn: 4,
  /** but not within this many seconds of the last time. */
  every: 10,
};
type Values = LookRecord['reflections'];
type Box = NonNullable<LookRecord['subjects']['box']>;

/** Where the picture was taken and what it shows stands: MEET reads them. */
export const mirrorPlace = {
  uMirrorAt: { value: new THREE.Vector3() },
  /** Middle of the floor; w is 1 while there is a picture and it is to be seen as near. */
  uMirrorMiddle: { value: new THREE.Vector4() },
  uMirrorSpan: { value: new THREE.Vector3(1, 1, 1) },
};
const LOOKUP = 'envMapRotation * reflectVec';
/** Where a mirrored ray meets the wall or the floor, seen from where the picture was taken. A ray that leaves the space
 *  keeps its direction. */
export const MEET = /* glsl */`
uniform vec3 uMirrorAt, uMirrorSpan; uniform vec4 uMirrorMiddle;
vec3 mirrorMeet( vec3 ray ) {
  vec3 p = ( vEdenNightWorld - uMirrorMiddle.xyz ) / uMirrorSpan, d = ray / uMirrorSpan;
  float a = dot( d, d ), b = dot( p, d ), q = b * b - a * ( dot( p, p ) - 1.0 );
  if ( uMirrorMiddle.w < 0.5 || q <= 0.0 ) return ray;
  float t = ( sqrt( q ) - b ) / a, high = vEdenNightWorld.y - uMirrorMiddle.y;
  if ( ray.y < 0.0 && high > 0.0 ) t = min( t, - high / ray.y );
  return t > 0.0 ? vEdenNightWorld + ray * t - uMirrorAt : ray;
}`;
const wanted = (group: 'orbs' | 'glass', { reflections: v, subjects }: LookRecord) => v[group] && !!subjects.box;
registerLookPatch({
  id: 'reflections', order: 210, uniforms: mirrorPlace,
  applies: (material, object, record, tier) => tier === 'full' && (['orbs', 'glass'] as const).some((g) => wanted(g, record) && isFilm(g, material, object, record)) && !isPane(material, object, record), // thick panes have two sides, and look it up themselves (../pane-glass.ts)
  patch: (shader) => {
    const chunk = THREE.ShaderChunk.envmap_physical_pars_fragment, name = '#include <envmap_physical_pars_fragment>';
    // vEdenNightWorld is the world position the page's painted night map reads (WorldNightLights.installNightLighting)
    if (!chunk.includes(LOOKUP) || !THREE.ShaderChunk.common.includes('varying vec3 vEdenNightWorld;') || !insertShaderText(shader, 'fragmentShader', name, MEET, 'before')) return false;
    shader.fragmentShader = shader.fragmentShader.replace(name, () => chunk.replace(LOOKUP, 'envMapRotation * mirrorMeet( reflectVec )'));
    return true;
  },
});

/** Seconds between two looks at what stands there. */
const LOOK_AGAIN = 2, LOOK_BEHIND = 0.4;
const sphere = new THREE.Sphere(), size = new THREE.Vector3(), toSun = new THREE.Vector3(), plain = THREE.Object3D.prototype.onBeforeRender;
/** What of the scene is in the picture. `left` is not drawn; `still` is drawn without its own hook; `key` names the large
 *  things, so that another one is noticed, but not another level of detail of one. */
export function chooseSubjects(scene: THREE.Scene, record: LookRecord, at: THREE.Vector3): { left: THREE.Object3D[]; still: THREE.Object3D[]; key: string } {
  const { reflections: v, subjects } = record, box = subjects.box!, left: THREE.Object3D[] = [], still: THREE.Object3D[] = [], large = new Set<string>(), files = placedFiles();
  const pixels = v.size / 2, step = Math.min(box[3] - box[0], box[4] - box[1], box[5] - box[2]) / 4; // how far away a small thing of many mostly stands
  const visit = (o: THREE.Object3D, sky: boolean, file: THREE.Object3D | null) => {
    if (!o.visible) return;
    file ??= files.get(o) ?? null;
    if (o.userData.lookGround) { o.traverse((c) => { left.push(c); }); return; } // small stones and sand the ground lays round the camera: they come and go
    sky ||= o.name.startsWith('atmosphere'); // the sky's light is what shows where nothing stands
    const mesh = o as THREE.InstancedMesh, any = o as THREE.Object3D & { isPoints?: boolean; isLine?: boolean; isSprite?: boolean; isSkinnedMesh?: boolean };
    if (mesh.isMesh || any.isPoints || any.isLine || any.isSprite) {
      const material = Array.isArray(mesh.material) ? mesh.material[0] : mesh.material, orb = mesh.isMesh && isFilm('orbs', material, o, record);
      const px = mesh.isMesh ? across(mesh, at, step) * pixels : 0;
      // a body that moves would leave its likeness behind; glass that mirrors the picture would hide it
      if (sky || any.isSkinnedMesh || o.userData.shadowProxy || o.userData.undrawn /* another drawing stands in for it */ || px < (orb ? 0.25 : 1) * v.least || (material as THREE.MeshPhysicalMaterial).transmission > 0
        || (!orb && lookMatches(subjects.glass, material, o))) left.push(o);
      else {
        if (o.onBeforeRender !== plain) still.push(o);
        if (px > 8 && !orb) large.add(file ? `${file.id}` : `${o.id}:${mesh.geometry.id}`);
      }
    }
    for (const c of o.children) visit(c, sky, file);
  };
  visit(scene, false, null);
  return { left, still, key: [...large].join(' ') };
}
/** Radius over distance; a thing that stands around the point fills the view, unless it is small: then it only hides it. */
function across(mesh: THREE.InstancedMesh, at: THREE.Vector3, step: number): number {
  if (!mesh.geometry.boundingSphere) mesh.geometry.computeBoundingSphere();
  if (mesh.isInstancedMesh) return mesh.geometry.boundingSphere!.radius * mesh.matrixWorld.getMaxScaleOnAxis() / step;
  const { radius, center } = sphere.copy(mesh.geometry.boundingSphere!).applyMatrix4(mesh.matrixWorld), far = center.distanceTo(at) - radius;
  return far > 0 ? radius / far : radius < 2 ? 0 : Infinity;
}

/** `lamps`: what they gave by night (./volume.ts), 0 by day. */
type Taken = { sun: THREE.Vector3; light: number; night: number; key: string; lamps: number };
let mirror: InsideMirror | null = null, subjects: ReturnType<typeof chooseSubjects> | null = null, taken: Taken | null = null, next: Taken | null = null;
let waitsFrom = -1, lookedAt = -Infinity, takenAt = -Infinity, seenKey = '', settled = 0, anew = false;
function forget() {
  if (!mirror) return;
  setFilmReflection('orbs', null); setFilmReflection('glass', null);
  mirror.dispose(); mirror = subjects = taken = next = null; waitsFrom = -1; lookedAt = takenAt = -Infinity; seenKey = ''; settled = 0; mirrorPlace.uMirrorMiddle.value.w = 0;
}
function place(v: Values, box: Box) {
  const [x0, y0, z0, x1, y1, z1] = box, floor = v.floor ?? y0;
  mirrorPlace.uMirrorMiddle.value.set((x0 + x1) / 2, floor, (z0 + z1) / 2, 0);
  mirrorPlace.uMirrorSpan.value.set(x1 - x0, 2 * (y1 - floor), z1 - z0).multiplyScalar(0.5);
  if (v.at) mirrorPlace.uMirrorAt.value.fromArray(v.at); else mirrorPlace.uMirrorAt.value.set((x0 + x1) / 2, floor + (y1 - floor) / 4, (z0 + z1) / 2);
}
/** The last whole picture of the inside, filtered as three filters an environment; null while there is none. */
export const insidePicture = (): THREE.Texture | null => taken && mirror ? mirror.texture : null;
const lightNow = ({ light, night }: LookFrameContext, key: string): Taken => ({ sun: toSun.copy(light.sun.position).sub(light.sun.target.position).normalize().clone(), light: light.sun.intensity, night, key, lamps: night > 0 ? volumeLamps.given ?? taken?.lamps ?? 0 : 0 }); // while the lamps' light is on its way: as it was
/** Far enough from the light and the things of the last picture to show. */
export const mirrorStale = (was: Taken | null, now: Taken, turn: number) => !was || was.key !== now.key || Math.abs(was.night - now.night) > 0.08
  || Math.abs(was.lamps - now.lamps) > 0.08 * Math.max(was.lamps, now.lamps)
  || Math.abs(was.light - now.light) > 0.08 * Math.max(was.light, now.light, 0.5) || (Math.max(was.light, now.light) > 0.02 && was.sun.angleTo(now.sun) * THREE.MathUtils.RAD2DEG > turn);

registerLookFrame({
  id: 'reflections', order: 50,   // after the features that light what it shows
  start: () => forget,
  frame(ctx) {
    const { scene, renderer, record, tier, changed, seconds, daylight, shot } = ctx, { reflections: v } = record, box = record.subjects.box, sky = scene.environment as (THREE.Texture & { isPMREMTexture?: boolean }) | null;
    if (tier !== 'full' || !box || !sky?.isPMREMTexture || daylight === null || !(wanted('orbs', record) || wanted('glass', record))) { forget(); return; }
    if (changed) { if (mirror && mirror.size !== v.size) forget(); place(v, box); lookedAt = takenAt = -Infinity; settled = 0; anew = true; }
    mirror ??= new InsideMirror(v.size);
    if (!shot && (ctx.early || !mirror.there(renderer))) return show(record); // #10212
    if (!mirror.busy) {
      // a still picture holds the clock: there frames count, and the picture is taken whole, again until the page has settled
      if (shot ? ++settled % (settled > 60 ? 60 : 2) : seconds - lookedAt < (arrivalOver() ? LOOK_AGAIN : LOOK_BEHIND)) return show(record); // behind the page's cover, which waits for it, sooner
      lookedAt = seconds;
      subjects = chooseSubjects(scene, record, mirrorPlace.uMirrorAt.value);
      const still = subjects.key === seenKey; seenKey = subjects.key;
      next = lightNow(ctx, seenKey);
      if (!still || (!shot && seconds - takenAt < v.every) || !mirrorStale(anew ? null : taken, next, v.turn)) return show(record);
      // the first one waits for the lamps: taken before their light is there it would show a dark hall, and be taken twice
      if (!shot && !taken && ctx.night > 0 && record.volume.strength > 0 && volumeLamps.given === null && seconds - (waitsFrom = waitsFrom < 0 ? seconds : waitsFrom) < v.every) return show(record);
      anew = false; mirror.begin(mirrorPlace.uMirrorAt.value);
      if (!shot) return show(record); // looking and drawing are not for one frame
    }
    do if (mirror.step(renderer, scene, sky, daylight, subjects!.left, subjects!.still, record.tone, ctx.whole)) { taken = next; takenAt = seconds; } while (shot && mirror.busy);
    show(record);
  },
  coming: () => !!mirror && !taken,
});
function show(record: LookRecord) {
  mirrorPlace.uMirrorMiddle.value.w = taken && record.reflections.near ? 1 : 0; // until then the sky's light is looked up, and that has no place
  for (const g of ['orbs', 'glass'] as const) { const on = taken && wanted(g, record); setFilmReflection(g, on ? mirror!.texture : null, on ? record.reflections.strength : 1); }
}
