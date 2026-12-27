/** #11553: how worn and how overgrown a creator made one thing (`state.weathered`), on whatever body it has: the look is worn.ts's, one for
 *  everything that has stood outside; this file only brings it to the thing. What the look asks of a place is written on the thing's own
 *  vertices, and its materials get a variant that reads it, one for each material and none for its numbers. So worn things merge with
 *  each other (StaticBatchOwner.ts) whatever their numbers, and a thing without wear keeps its material, its pool and its program. */
import * as THREE from 'three';
import { keyValue } from '../rendering/look/first-load.ts';
import { isShadowProxyMaterial } from './shadow-proxy.ts';
import { NO_EDGE, WORN, wornAmount } from './worn.ts';

/** Per vertex: `wornAt`, the place in the thing's own frame at its real size, set off by the thing's own amount, metres; `wornBy`, worn and
 *  overgrown (0 to 1), metres over the thing's lowest point as it stands, and how high it is. */
const VERTEX = 'attribute vec3 wornAt;attribute vec4 wornBy;varying vec3 vWornAt;varying vec4 vWornBy;\n';
const FRAGMENT = `varying vec3 vWornAt;varying vec4 vWornBy;\n${WORN}\n`;
/** After the surface's own colour and patterns, once it is known which way the face looks. */
const LOOK = /* glsl */`
{vec3 wornX=dFdx(vWornAt),wornY=dFdy(vWornAt);
 diffuseColor.rgb=worn(diffuseColor.rgb,inverseTransformDirection(normal,viewMatrix),wornPlace(vWornAt),vWornBy.z,vWornBy.w,${NO_EDGE.toFixed(1)},max(length(wornX),length(wornY)),vWornBy.xy);}
`;
const variants = new WeakMap<THREE.Material, THREE.Material>();

/** What a material is once it stood outside for years; itself where there is nothing to wear: glass, water, what shines by itself. */
function wornVariant(from: THREE.Material): THREE.Material {
  const m = from as THREE.MeshStandardMaterial;
  if (!m.isMeshStandardMaterial || m.transparent || isShadowProxyMaterial(m) || (m.emissiveIntensity > 0 && m.emissive.getHex() !== 0)) return from;
  const known = variants.get(m); if (known) return known;
  const before = m.onBeforeCompile, key = m.customProgramCacheKey, plain = before === THREE.Material.prototype.onBeforeCompile;
  const hook = function (this: THREE.Material, shader: Parameters<typeof before>[0], renderer: THREE.WebGLRenderer) {
    before.call(this, shader, renderer);
    shader.vertexShader = VERTEX + shader.vertexShader.replace('#include <project_vertex>', '#include <project_vertex>\nvWornAt=wornAt;vWornBy=wornBy;');
    shader.fragmentShader = FRAGMENT + shader.fragmentShader.replace('#include <normal_fragment_begin>', '#include <normal_fragment_begin>' + LOOK);
  };
  const keyed = function (this: THREE.Material) { return keyValue(this, before, key) + '|weathered/1'; };
  const dress = (c: THREE.MeshStandardMaterial) => {
    c.onBeforeCompile = hook; c.customProgramCacheKey = keyed;
    // the patch reads vertices alone, so it merges wherever the material beneath it does
    if (plain || m.userData.batchSafeShader === true) c.userData.batchSafePatch = true;
    const { clone } = c; c.clone = function (this: THREE.MeshStandardMaterial) { return dress(clone.call(this) as THREE.MeshStandardMaterial); } as typeof c.clone;   // a copy drops the hooks
    return c;
  };
  const made = dress(m.clone()); made.name = `${m.name || 'material'} weathered`;
  variants.set(m, made); variants.set(made, made); return made;
}

const phone = () => (globalThis as { __soulsQuality?: { tier?: string } }).__soulsQuality?.tier === 'phone';
/** Metres by which this thing's patterns lie elsewhere than another's: two alike never have the same stains. */
function offsetOf(id: string): THREE.Vector3 {
  let h = 2166136261; for (let i = 0; i < id.length; i++) h = Math.imul(h ^ id.charCodeAt(i), 16777619);
  const part = (n: number) => ((h >>> n) & 1023) / 64; return new THREE.Vector3(part(0), part(10), part(20));
}

/** What a thing is worn by: its id, how it lies in its frame, and `state.weathered`, `60 20`. */
export type Weathered = { id: string; r?: number | readonly number[]; state?: { weathered?: unknown } | null };

/** Dresses a thing's body, as it is built or as its model comes in, before it is shown: `at`, the way it faces and its scale in the world.
 *  The shapes it made for that, for whoever takes the body down; null: nothing to do, and the body is as it was. */
export function weather(body: THREE.Object3D, thing: Weathered, at: { yaw: number; s: number }): THREE.BufferGeometry[] | null {
  const [worn, overgrown] = wornAmount(thing.state?.weathered); if ((!worn && !overgrown) || phone()) return null;
  const { r } = thing, turn = new THREE.Euler(Array.isArray(r) ? r[1] : 0, at.yaw, Array.isArray(r) ? r[2] : 0), size = at.s;   // as the layer turns it
  body.updateMatrixWorld(true);
  const back = new THREE.Matrix4().copy(body.matrixWorld).invert(), own = new THREE.Matrix4().makeScale(size, size, size).multiply(back);
  const stands = new THREE.Matrix4().makeRotationFromEuler(turn).multiply(own), v = new THREE.Vector3(), off = offsetOf(thing.id);
  const parts: Float32Array[] = [], made: THREE.BufferGeometry[] = []; let low = Infinity, high = -Infinity;
  body.traverse((o) => {
    const mesh = o as THREE.Mesh;
    if (!mesh.isMesh || (mesh as THREE.InstancedMesh).isInstancedMesh || (mesh as unknown as THREE.SkinnedMesh).isSkinnedMesh || !mesh.geometry.attributes.position) return;
    const many = Array.isArray(mesh.material), was = many ? mesh.material as THREE.Material[] : [mesh.material as THREE.Material], now = was.map(wornVariant);
    if (now.every((m, i) => m === was[i])) return;
    // its geometry can be the kind's, shared with every other thing of it
    const geometry = mesh.geometry.clone(), at = geometry.attributes.position, n = at.count, place = new Float32Array(n * 3), by = new Float32Array(n * 4);
    const toOwn = new THREE.Matrix4().multiplyMatrices(own, mesh.matrixWorld), toStand = new THREE.Matrix4().multiplyMatrices(stands, mesh.matrixWorld);
    for (let i = 0; i < n; i++) {
      v.fromBufferAttribute(at, i).applyMatrix4(toOwn).add(off).toArray(place, i * 3);
      const y = v.fromBufferAttribute(at, i).applyMatrix4(toStand).y; low = Math.min(low, y); high = Math.max(high, y);
      by[i * 4] = worn; by[i * 4 + 1] = overgrown; by[i * 4 + 2] = y;
    }
    geometry.setAttribute('wornAt', new THREE.BufferAttribute(place, 3)); geometry.setAttribute('wornBy', new THREE.BufferAttribute(by, 4));
    mesh.geometry = geometry; mesh.material = many ? now : now[0]; parts.push(by); made.push(geometry);
  });
  if (!parts.length) return null;
  for (const by of parts) for (let i = 0; i < by.length; i += 4) { by[i + 2] -= low; by[i + 3] = high - low; }
  delete body.userData.instanceKey;   // a pool's copies share their vertices; it merges with the worn things round it instead
  return made;
}
