// #9599, #9600: the light volume. The record's box and lamps (`subjects.box`, `subjects.lamps`) and the page's published
// night lights are added up in a low 3D grid (../light-volume.ts); every lit material reads it once, on full only.
import * as THREE from 'three';
import { insertShaderText } from '../material-hooks.ts';
import { registerLookFrame, registerLookPatch, type LookFrameContext } from '../registry.ts';
import { lampClusters, VolumeFill, type LampCluster, type VolumeLamp } from '../light-volume.ts';
import { publishedLights } from '../../../WorldNightLights.ts';
import { lookMatches } from './subjects.ts';

export const volume = {
  /** Brightness at full night, times the page's night-light strength; 0: no volume, no sampler. */
  strength: 0,
  /** One colour for every lamp. Near white: a strong orange on red ground burns to neon. */
  color: '#fff1de',
  /** Metres. */
  reach: 28,
  soft: 2,
  /** Where crowded lamps level off (1/m²). */
  limit: 0.3,
  /** Metres per cell. */
  cell: 2.2,
  /** Cells to push a sample out along the surface's normal, so a wall does not read what is behind it. */
  push: 0.5,
};

const uniforms = {
  uVolume: { value: null as THREE.Data3DTexture | null },
  uVolumeMin: { value: new THREE.Vector3() },
  uVolumeSize: { value: new THREE.Vector3(1, 1, 1) },
  uVolumePush: { value: new THREE.Vector3() },
  /** Colour times strength; all 0 by day, and then nothing is looked up. */
  uVolumeLight: { value: new THREE.Color(0, 0, 0) },
};
type Lit = THREE.Material & { isMeshStandardMaterial?: boolean; isMeshLambertMaterial?: boolean; isMeshPhongMaterial?: boolean; isMeshToonMaterial?: boolean };
registerLookPatch({
  id: 'volume', order: 150, uniforms,
  applies: (m: Lit, _object, { subjects, volume: v }, tier) => tier === 'full' && !!subjects.box && v.strength > 0
    && !!(m.isMeshStandardMaterial || m.isMeshLambertMaterial || m.isMeshPhongMaterial || m.isMeshToonMaterial),
  // vEdenNightWorld is the world position the page's painted night map reads (WorldNightLights.installNightLighting)
  patch: (shader) => THREE.ShaderChunk.common.includes('varying vec3 vEdenNightWorld;')
    && insertShaderText(shader, 'fragmentShader', '#include <common>', 'uniform sampler3D uVolume;\nuniform vec3 uVolumeMin, uVolumeSize, uVolumePush, uVolumeLight;')
    && insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_end>', `#if defined( RE_IndirectDiffuse )
if ( uVolumeLight.r + uVolumeLight.g + uVolumeLight.b > 0.0 ) {
  vec3 volumeN = transformNormalByInverseViewMatrix( normal, viewMatrix );
  vec3 volumeAt = ( vEdenNightWorld + volumeN * uVolumePush - uVolumeMin ) / uVolumeSize;
  if ( all( equal( volumeAt, clamp( volumeAt, 0.0, 1.0 ) ) ) ) {
    vec4 volumeCell = textureLod( uVolume, volumeAt, 0.0 );
    irradiance += max( 0.0, 0.25 * volumeCell.w + 0.5 * dot( volumeCell.xyz, volumeN ) ) * uVolumeLight;
  }
}
#endif`, 'before'),
});

/** How often the scene is walked for lamps that came, went or moved, at night only. */
const LOOK_AGAIN_MS = 2000;
/** What a frame spends on filling, so dusk does not hold one. A `?shot` page fills at once. */
const FILL_MS = 2;
const FADE_IN_S = 1.5;
let lamps: readonly VolumeLamp[] = [], found = '', lookedAt = -Infinity, filling: VolumeFill | null = null, fade = 0, version = 0;
/** For the features that light the same lamps in another way: what the volume was last filled with. `version` goes up with
 *  every change of the lamps. */
export const volumeLamps = { get all() { return lamps; }, get version() { return version; }, clusters: (size: number): LampCluster[] => lampClusters(lamps, size) };

const sphere = new THREE.Sphere(), matrix = new THREE.Matrix4();
/** Every lamp of the record and every published light in the box. A thing made of several matching meshes is one lamp. */
export function findLamps(scene: THREE.Scene, { subjects }: LookFrameContext['record']): VolumeLamp[] {
  const box = subjects.box, out: VolumeLamp[] = [], parts = new Map<unknown, THREE.Sphere>();
  if (!box) return out;
  const add = (key: unknown, at: THREE.Matrix4, geometry: THREE.BufferGeometry) => {
    if (!geometry.boundingSphere) geometry.computeBoundingSphere();
    sphere.copy(geometry.boundingSphere!).applyMatrix4(at);
    if (!(sphere.radius > 0.01)) return; // an instance slot nobody uses
    const known = parts.get(key); if (known) known.union(sphere); else parts.set(key, sphere.clone());
  };
  scene.traverse((o) => {
    for (const { x, y, z, kind, scale, color } of publishedLights(o)) if (kind !== 'portable') out.push({ x, y, z, weight: Math.max(0.3, Math.min(2, scale)), from: 'published', ...(color && { color }) });
    const mesh = o as THREE.InstancedMesh, material = Array.isArray(mesh.material) ? mesh.material[0] : mesh.material;
    if (!subjects.lamps.length || !mesh.isMesh || !lookMatches(subjects.lamps, material, mesh)) return;
    if (mesh.isInstancedMesh) { for (let i = 0; i < mesh.count; i++) { mesh.getMatrixAt(i, matrix); add(`${mesh.id}:${i}`, matrix.premultiply(mesh.matrixWorld), mesh.geometry); } return; }
    let thing: THREE.Object3D = mesh; for (let p: THREE.Object3D | null = mesh; p; p = p.parent) if (p.userData.entity !== undefined) { thing = p; break; }
    add(thing, mesh.matrixWorld, mesh.geometry);
  });
  const all = [...parts.values()], mean = all.reduce((s, p) => s + p.radius ** 2, 0) / Math.max(1, all.length);
  // a larger body gives more light, by its surface
  for (const { center: c, radius } of all) out.push({ x: c.x, y: c.y, z: c.z, weight: Math.max(0.3, Math.min(3, radius ** 2 / mean)), from: 'subject' });
  return out.filter((l) => l.x >= box[0] && l.x <= box[3] && l.y >= box[1] && l.y <= box[4] && l.z >= box[2] && l.z <= box[5]);
}

function show(fill: VolumeFill, box: NonNullable<LookFrameContext['record']['subjects']['box']>, push: number) {
  const { nx, ny, nz, dx, dy, dz } = fill.grid, texture = new THREE.Data3DTexture(fill.half as Uint16Array<ArrayBuffer>, nx, ny, nz);
  texture.format = THREE.RGBAFormat; texture.type = THREE.HalfFloatType; texture.minFilter = texture.magFilter = THREE.LinearFilter; texture.needsUpdate = true;
  uniforms.uVolume.value?.dispose(); uniforms.uVolume.value = texture;
  uniforms.uVolumeMin.value.set(box[0], box[1], box[2]); uniforms.uVolumeSize.value.set(box[3] - box[0], box[4] - box[1], box[5] - box[2]);
  uniforms.uVolumePush.value.set(dx, dy, dz).multiplyScalar(push);
}
function forget() {
  uniforms.uVolume.value?.dispose(); uniforms.uVolume.value = null; uniforms.uVolumeLight.value.setRGB(0, 0, 0);
  if (lamps.length) version++;
  lamps = []; found = ''; lookedAt = -Infinity; filling = null; fade = 0;
}

registerLookFrame({
  id: 'volume',
  start: () => forget,
  frame({ scene, record, tier, night, changed, dt, shot }) {
    const { volume: v, subjects: { box } } = record, light = uniforms.uVolumeLight.value;
    if (changed) { found = ''; lookedAt = -Infinity; filling = null; }
    if (tier !== 'full' || !box || !(v.strength > 0)) { if (uniforms.uVolume.value || lamps.length) forget(); return; }
    if (!(night > 0)) { light.setRGB(0, 0, 0); return; } // by day nothing is walked, filled or looked up
    const now = performance.now();
    if (!filling && now - lookedAt >= LOOK_AGAIN_MS) {
      lookedAt = now;
      const next = findLamps(scene, record), half = (m: number) => Math.round(m * 2), key = next.map((l) => `${half(l.x)},${half(l.y)},${half(l.z)},${l.weight.toFixed(1)}`).join(' '); // to half a metre: a lamp that bobs is not a new one
      if (key !== found) { found = key; lamps = next; version++; filling = new VolumeFill(box, next, v, THREE.DataUtils.toHalfFloat); }
    }
    if (filling?.step(shot ? Infinity : FILL_MS)) { show(filling, box, v.push); filling = null; }
    if (!uniforms.uVolume.value) return;
    fade = shot ? 1 : Math.min(1, fade + dt / FADE_IN_S);
    light.set(v.color).multiplyScalar(v.strength * night * fade * Math.PI);
  },
});
