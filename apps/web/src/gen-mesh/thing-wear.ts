/** #11553: how worn and how overgrown a creator made one thing (`state.weathered`), on whatever body it has: the look is worn.ts's, one for
 *  everything that has stood outside; this file only brings it to the thing. Where the look is on the thing is written on its body's
 *  vertices, and how much there is of it in three numbers: a copy's own in a pool (EntityInstancer.ts `own`), on the vertices too of a body
 *  that stands alone. Its materials get a variant that reads them, one for each material and none for its numbers. So worn things of one
 *  kind share a pool as the others do, the rest merge with each other (StaticBatchOwner.ts), and a thing without wear keeps its material,
 *  its pool and its program. */
import * as THREE from 'three';
import { compileUnderLook, keyUnderLook, keyValue } from '../rendering/look/first-names.ts';
import { isShadowProxyMaterial } from './shadow-proxy.ts';
import { NO_EDGE, WORN, wornAmount } from './worn.ts';

/** `wornAt`: the place in the thing's own frame as its kind draws it, metres, its y over the lowest point, and how high the whole is.
 *  `wornOf`, or a copy's own colour, which such a material reads as this alone: worn + 101 overgrown, in percent; which stains (0 to 1); its size. */
const VERTEX = 'attribute vec4 wornAt;attribute vec3 wornOf;varying vec3 vWornAt;varying vec4 vWornBy;\n';
const PLACE = /* glsl */`#include <color_vertex>
{vec3 wornN=wornOf;
#ifdef USE_INSTANCING_COLOR
 wornN=instanceColor.xyz;vColor.xyz=vec3(1.);
#if defined(USE_COLOR)||defined(USE_COLOR_ALPHA)
 vColor.xyz=color.xyz;
#endif
#endif
 float wornO=floor(wornN.x/101.+.001);
 vWornAt=wornAt.xyz*wornN.z+fract(wornN.y*vec3(1.,32.,1024.))*16.;vWornBy=vec4((wornN.x-101.*wornO)/100.,wornO/100.,wornAt.y*wornN.z,wornAt.w*wornN.z);}`;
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
  // beneath the look, which on an open page has already written over the lines this one is put beside; it dresses the variant itself
  const before = compileUnderLook(m), key = keyUnderLook(m), plain = before === THREE.Material.prototype.onBeforeCompile;
  const hook = function (this: THREE.Material, shader: Parameters<typeof before>[0], renderer: THREE.WebGLRenderer) {
    before.call(this, shader, renderer);
    shader.vertexShader = VERTEX + shader.vertexShader.replace('#include <color_vertex>', PLACE);
    shader.fragmentShader = FRAGMENT + shader.fragmentShader.replace('#include <normal_fragment_begin>', '#include <normal_fragment_begin>' + LOOK);
  };
  const keyed = function (this: THREE.Material) { return keyValue(this, before, key) + '|weathered/2'; };
  const dress = (c: THREE.MeshStandardMaterial) => {
    c.userData.readsCopy = true;   // a pool gives its copies their numbers (EntityInstancer.ts)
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
/** Which stains a thing has, 0 to 1: two alike never have the same. */
function stainsOf(id: string): number {
  let h = 2166136261; for (let i = 0; i < id.length; i++) h = Math.imul(h ^ id.charCodeAt(i), 16777619);
  return ((h ^ (h >>> 15)) & 32767) / 32768;
}

/** What a thing is worn by: its id and `state.weathered`, `60 20`. */
export type Weathered = { id: string; state?: { weathered?: unknown } | null };
/** The pool its body would go into, and whether that one is there already: then nothing has to be dressed for it. */
export type Pooled = { has(key: string): boolean };

/** Dresses a thing's body, as it is built or as its model comes in, before it is shown; `size`: its scale in the world. For a body that goes
 *  into a pool the numbers are left in its `userData.ofCopy`, for the pool to give to this copy. The shapes it made, for whoever takes the
 *  body down; null: nothing to do, and the body is as it was. */
export function weather(body: THREE.Object3D, thing: Weathered, size: number, pool: Pooled | null = null): THREE.BufferGeometry[] | null {
  const [worn, overgrown] = wornAmount(thing.state?.weathered); if ((!worn && !overgrown) || phone()) return null;
  const of = [Math.round(worn * 100) + 101 * Math.round(overgrown * 100), stainsOf(thing.id), size];
  const key = pool && `${body.userData.instanceKey}|weathered`;
  body.updateMatrixWorld(true);
  const back = new THREE.Matrix4().copy(body.matrixWorld).invert(), own = new THREE.Matrix4(), v = new THREE.Vector3();
  const parts: Float32Array[] = [], made: THREE.BufferGeometry[] = []; let low = Infinity, high = -Infinity, wears = false;
  body.traverse((o) => {
    const mesh = o as THREE.Mesh;
    if (!mesh.isMesh || (mesh as THREE.InstancedMesh).isInstancedMesh || (mesh as unknown as THREE.SkinnedMesh).isSkinnedMesh || !mesh.geometry.attributes.position) return;
    const many = Array.isArray(mesh.material), was = many ? mesh.material as THREE.Material[] : [mesh.material as THREE.Material], now = was.map(wornVariant);
    if (now.every((m, i) => m === was[i])) return;
    wears = true; if (key && pool.has(key)) return;
    // its geometry can be the kind's, shared with every other thing of it
    const geometry = mesh.geometry.clone(), p = geometry.attributes.position, n = p.count, place = new Float32Array(n * 4);
    own.multiplyMatrices(back, mesh.matrixWorld);
    for (let i = 0; i < n; i++) { v.fromBufferAttribute(p, i).applyMatrix4(own).toArray(place, i * 4); low = Math.min(low, v.y); high = Math.max(high, v.y); }
    geometry.setAttribute('wornAt', new THREE.BufferAttribute(place, 4));
    if (!key) { const all = new Float32Array(n * 3); for (let i = 0; i < all.length; i++) all[i] = of[i % 3]; geometry.setAttribute('wornOf', new THREE.BufferAttribute(all, 3)); }
    mesh.geometry = geometry; mesh.material = many ? now : now[0]; parts.push(place); made.push(geometry);
  });
  if (!wears) return null;
  for (const place of parts) for (let i = 0; i < place.length; i += 4) { place[i + 1] -= low; place[i + 3] = high - low; }
  if (key) { body.userData.instanceKey = key; body.userData.ofCopy = of; } else delete body.userData.instanceKey;
  return made;
}
