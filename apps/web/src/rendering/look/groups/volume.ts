// #9599, #9600: the light volume. The record's box and lamps (`subjects.box`, `subjects.lamps`) and the page's published
// night lights are added up in a low 3D grid (../light-volume.ts); every lit material reads it once, on full only. Its
// light stays inside the world's shell (../shell-mask.ts). A light the volume shows is left out of the page's painted map;
// on phones there is no volume, and the lamps nobody publishes are painted into that map.
import * as THREE from 'three';
import { insertShaderText } from '../material-hooks.ts';
import { registerLookFrame, registerLookPatch, type LookFrameContext } from '../registry.ts';
import { behindCard, frameShare, shotPage } from '../behind-card.ts';
import { rawOf } from '../ceramic/shapes.ts';
import { fillJob, shellJob, type Job } from '../hall-away.ts';
import type { Filled, HallPart } from '../hall-work.ts';
import { lampClusters, type LampCluster, type VolumeLamp } from '../light-volume.ts';
import { placedFiles, placedOver } from '../placed-files.ts';
import type { ShellMask } from '../shell-mask.ts';
import { arrivalOver } from '../../../arrival-marks.ts';
import { placedVersion } from '../../../gen-mesh/placed-models.ts';
import { lightKey, publishedLights, shareNightLights, type NightShare } from '../../../WorldNightLights.ts';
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
  /** The walls that keep the light in (patterns as in `subjects`); none: it fades out at the sides of the box. */
  shell: [] as string[],
  /** Metres: an opening of the shell narrower than this counts as closed. */
  seal: 10,
  /** Under a lamp the volume does not show (on phones, and outside the shell): how bright its painted pool is, and how
   *  wide (metres). 0: no pools. */
  pool: 0.2,
  poolSize: 5,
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
  // the cell is chosen by the shape's own normal: moved about by a bump, the lookup would ripple wherever the light changes from cell to cell
  vec3 volumeAt = ( vEdenNightWorld + transformNormalByInverseViewMatrix( nonPerturbedNormal, viewMatrix ) * uVolumePush - uVolumeMin ) / uVolumeSize;
  if ( all( equal( volumeAt, clamp( volumeAt, 0.0, 1.0 ) ) ) ) {
    vec4 volumeCell = textureLod( uVolume, volumeAt, 0.0 );
    irradiance += max( 0.0, 0.25 * volumeCell.w + 0.5 * dot( volumeCell.xyz, volumeN ) ) * uVolumeLight;
  }
}
#endif`, 'before'),
});

/** How often the scene is walked for lamps that came, went or moved, at night only. */
const LOOK_AGAIN_MS = 2000;
/** And when another file was placed, for the shell may be in it: so soon after the last time. */
const LOOK_SOON_MS = 250;
/** What a usual frame spends on handing the work to a worker, or on the work itself where there is none (hall-away.ts), so dusk does not hold one.
 *  A `?shot` page does it all at once. */
const FILL_MS = 2;
const FADE_IN_S = 1.5;
let lamps: readonly VolumeLamp[] = [], found = '', lookedAt = -Infinity, filling: { job: Job<Filled>; lamps: VolumeLamp[]; outside: VolumeLamp[] } | null = null, fade = 0, version = 0;
let walls: ShellMask | null = null, building: Job<ShellMask> | null = null, shellFound = '', handed: string | null = null;
let placed = -1, behind: (() => void) | null = null, prepared: LookFrameContext['record'] | null = null;
/** The shell the light stays in, for the light its walls send back (groups/bounce.ts), which needs it by day too: `wanted`. */
export const volumeShell = { wanted: false, get now(): ShellMask | null { return walls; } };
/** For the features that light the same lamps in another way: what the volume shows (on phones: what is painted for
 *  it). `version` goes up with every change of the lamps. */
export const volumeLamps = { get all() { return lamps; }, get version() { return version; }, clusters: (size: number): LampCluster[] => lampClusters(lamps, size) };

const sphere = new THREE.Sphere(), matrix = new THREE.Matrix4(), point = new THREE.Vector3();
/** Every lamp of the record and every published light in the box that keeps still and steady. A thing made of several
 *  matching meshes is one lamp. `shell`, when given, receives the meshes the record names as the shell. */
export function findLamps(scene: THREE.Scene, { subjects, volume: v }: LookFrameContext['record'], shell?: THREE.Mesh[]): VolumeLamp[] {
  const box = subjects.box, out: VolumeLamp[] = [], parts = new Map<unknown, THREE.Sphere>();
  if (!box) return out;
  const add = (key: unknown, at: THREE.Matrix4, geometry: THREE.BufferGeometry) => {
    if (!geometry.boundingSphere) geometry.computeBoundingSphere();
    sphere.copy(geometry.boundingSphere!).applyMatrix4(at);
    if (!(sphere.radius > 0.01)) return; // an instance slot nobody uses
    const known = parts.get(key); if (known) known.union(sphere); else parts.set(key, sphere.clone());
  };
  scene.traverse((o) => {
    if (o.userData.edenLightSources) for (const { x, y, z, live, scale, color } of publishedLights(o)) if (!live) out.push({ x, y, z, weight: Math.max(0.3, Math.min(2, scale)), from: 'published', ...(color && { color }) });
    const mesh = o as THREE.InstancedMesh, material = Array.isArray(mesh.material) ? mesh.material[0] : mesh.material;
    if (!mesh.isMesh) return;
    if (shell && !(mesh as unknown as THREE.BatchedMesh).isBatchedMesh && lookMatches(v.shell, material, mesh)) shell.push(mesh);
    if (!lookMatches(subjects.lamps, material, mesh)) return;
    if (mesh.isInstancedMesh) { for (let i = 0; i < mesh.count; i++) { mesh.getMatrixAt(i, matrix); add(`${mesh.id}:${i}`, matrix.premultiply(mesh.matrixWorld), mesh.geometry); } return; }
    let thing: THREE.Object3D = mesh; for (let p: THREE.Object3D | null = mesh; p; p = p.parent) if (p.userData.entity !== undefined) { thing = p; break; }
    add(thing, mesh.matrixWorld, mesh.geometry);
  });
  const all = [...parts.values()], mean = all.reduce((s, p) => s + p.radius ** 2, 0) / Math.max(1, all.length);
  // a larger body gives more light, by its surface
  for (const { center: c, radius } of all) out.push({ x: c.x, y: c.y, z: c.z, weight: Math.max(0.3, Math.min(3, radius ** 2 / mean)), from: 'subject' });
  return out.filter((l) => l.x >= box[0] && l.x <= box[3] && l.y >= box[1] && l.y <= box[4] && l.z >= box[2] && l.z <= box[5]);
}

/** The triangles of these meshes, each placed copy of one, as they stand now. */
function shellParts(meshes: readonly THREE.Mesh[]): HallPart[] {
  return meshes.flatMap((mesh) => {
    const { position } = mesh.geometry.attributes, { index } = mesh.geometry, copies = (mesh as THREE.InstancedMesh).isInstancedMesh ? (mesh as THREE.InstancedMesh).count : 1;
    if (!position) return [];
    const points: HallPart['points'] = { count: position.count, corners: (index ?? position).count, corner: (i) => index ? index.getX(i) : i, at: (v, out) => { out[0] = position.getX(v); out[1] = position.getY(v); out[2] = position.getZ(v); } }, raw = rawOf(mesh.geometry);
    return Array.from({ length: copies }, (_, n): HallPart => {
      const at = new THREE.Matrix4();
      if ((mesh as THREE.InstancedMesh).isInstancedMesh) (mesh as THREE.InstancedMesh).getMatrixAt(n, at);
      return { points, raw, by: at.premultiply(mesh.matrixWorld).elements };
    });
  });
}
/** Names the shell as it stands, so that another one, or the same one moved, is worked out again; not which level of
 *  detail of a file is drawn. */
export function shellKey(meshes: readonly THREE.Mesh[]): string {
  const files = placedFiles(), where = (o: THREE.Object3D) => o.matrixWorld.elements.map((e) => e.toFixed(2)).join();
  return [...new Set(meshes.map((m) => { const over = placedOver(files, m); return over ? `${files.get(over)!.uuid}:${(Array.isArray(m.material) ? m.material : [m.material]).map((x) => x.name)}:${where(over)}` : `${m.geometry.uuid}:${(m as THREE.InstancedMesh).count ?? 1}:${where(m)}`; }))].sort().join(' ');
}

function show(fill: Filled, box: NonNullable<LookFrameContext['record']['subjects']['box']>, push: number) {
  const { nx, ny, nz, dx, dy, dz } = fill.grid, texture = new THREE.Data3DTexture(fill.half as Uint16Array<ArrayBuffer>, nx, ny, nz);
  texture.format = THREE.RGBAFormat; texture.type = THREE.HalfFloatType; texture.minFilter = texture.magFilter = THREE.LinearFilter; texture.needsUpdate = true;
  uniforms.uVolume.value?.dispose(); uniforms.uVolume.value = texture;
  uniforms.uVolumeMin.value.set(box[0], box[1], box[2]); uniforms.uVolumeSize.value.set(box[3] - box[0], box[4] - box[1], box[5] - box[2]);
  uniforms.uVolumePush.value.set(dx, dy, dz).multiplyScalar(push);
}
/** Tell the painted map which lights the volume shows, and which lamps nobody publishes it has to paint, when that
 *  changed: it is painted again each time. */
function hand(held: readonly VolumeLamp[], painted: readonly VolumeLamp[], v: LookFrameContext['record']['volume']) {
  const names = held.filter((l) => l.from === 'published').map(lightKey), key = `${names.join(' ')}|${lampsKey(painted)}`;
  if (key === handed) return;
  handed = key; shareNightLights({ held: new Set(names), pools: lampPools(painted, v) });
}
/** What is painted for lamps nobody publishes, on phones and outside the shell: a soft pool under each; crowded ones add up, but level off. */
export function lampPools(all: readonly VolumeLamp[], { pool, poolSize, color }: LookFrameContext['record']['volume']): NightShare['pools'] {
  return pool > 0 ? all.filter((l) => l.from === 'subject').map(({ x, y, z, weight }) => ({ x, y, z, radius: poolSize, halo: poolSize * 1.6, intensity: pool * weight, color })) : [];
}
/** To half a metre: a lamp that bobs is not a new one, nor is a pool drawn in another order (InstanceOrder.ts). A published light by its exact name, the one the painted map uses. */
const lampsKey = (of: readonly VolumeLamp[]) => { const half = (m: number) => Math.round(m * 2); return of.map((l) => `${l.from === 'published' ? lightKey(l) : `${half(l.x)},${half(l.y)},${half(l.z)}`},${l.weight.toFixed(1)}`).sort().join(' '); };
function stop() { filling?.job.end(); filling = null; }
function forget() {
  uniforms.uVolume.value?.dispose(); uniforms.uVolume.value = null; uniforms.uVolumeLight.value.setRGB(0, 0, 0);
  if (lamps.length) version++;
  lamps = []; found = shellFound = ''; lookedAt = -Infinity; stop(); building?.end(); walls = building = prepared = null; fade = 0; placed = -1;
  handed = null; shareNightLights(null);
}

registerLookFrame({
  id: 'volume',
  start: () => forget,
  /** Behind the page's cover, once the world stands: the shell and the lamps are there then, and nothing of this needs a frame (#10597). */
  beforeLink({ scene, record, tier }) {
    const { volume: v, subjects: { box } } = record;
    if (behind || tier !== 'full' || !box || !(v.strength > 0) || shotPage()) return;
    prepared = record; let all: VolumeLamp[] = [];
    behind = behindCard('built', (until) => {
      const now = performance.now();
      if (!building && placed !== placedVersion() && now - lookedAt >= LOOK_SOON_MS) {
        placed = placedVersion(); lookedAt = now; scene.updateMatrixWorld(); const shell: THREE.Mesh[] = []; all = findLamps(scene, record, shell); findShell(shell, record, box, false);
        if (!building) refill(all, record, box, false);
      }
      if (takeShell(until - now)) refill(all, record, box, false);
      filling?.job.step(until - performance.now());   // shown by the first frame, if it is one at night
    });
    return () => { behind?.(); behind = null; forget(); };
  },
  frame({ scene, record, tier, night, changed, dt, shot }) {
    const { volume: v, subjects: { box } } = record, light = uniforms.uVolumeLight.value;
    if (changed) { if (record !== prepared) { found = ''; handed = handed && ''; stop(); } prepared = null; lookedAt = -Infinity; }
    if (!box || !(v.strength > 0)) { if (uniforms.uVolume.value || lamps.length || handed !== null) forget(); return; }
    const day = !(night > 0); if (day) { light.setRGB(0, 0, 0); if (changed && filling) { stop(); found = ''; } }
    if (day && !(volumeShell.wanted && v.shell.length && tier === 'full')) return; // by day nothing is walked, filled or looked up, but for the shell
    const now = performance.now(), look = !filling && !building && now - lookedAt >= (placed === placedVersion() ? LOOK_AGAIN_MS : LOOK_SOON_MS);
    if (look) { lookedAt = now; placed = placedVersion(); }
    if (tier !== 'full') {
      if (!look) return;
      const next = findLamps(scene, record), key = lampsKey(next);
      if (key !== found) { found = key; lamps = next; version++; hand([], next, v); }
      return;
    }
    const until = now + (shot ? Infinity : frameShare(FILL_MS, dt));
    if (look) {
      const shell: THREE.Mesh[] = [], all = findLamps(scene, record, shell); findShell(shell, record, box, shot);
      if (!building && !day) refill(all, record, box, shot);
    }
    if (takeShell(until - performance.now()) && !day) refill(findLamps(scene, record), record, box, shot);
    if (day) return;
    if (filling?.job.step(until - performance.now())) {
      show(filling.job.value!, box, v.push); lamps = filling.lamps; version++; hand(lamps, filling.outside, v); filling = null;
    }
    if (!uniforms.uVolume.value) return;
    fade = shot || !arrivalOver() ? 1 : Math.min(1, fade + dt / FADE_IN_S);
    light.set(v.color).multiplyScalar(v.strength * night * fade * Math.PI);
  },
});
type Box = NonNullable<LookFrameContext['record']['subjects']['box']>;
/** Another shell than the one known, or the same one moved: it is worked out, and the old one holds until then. */
function findShell(shell: readonly THREE.Mesh[], { volume: v }: LookFrameContext['record'], box: Box, shot: boolean) {
  const key = shell.length ? `${shellKey(shell)}|${[...box, v.cell, v.seal]}` : ''; if (key === shellFound) return;
  shellFound = key; building?.end(); building = key ? shellJob(box, v.cell, shellParts(shell), v.seal, shot) : null; if (!key) walls = null;
}
function takeShell(ms: number): boolean {
  if (!building?.step(ms)) return false;
  const mask = building.value!; walls = mask.closed ? mask : null; building = null; found = ''; return true;
}
/** Add the lamps up again if they changed. A lamp outside the shell is the painted map's, not the volume's. */
function refill(all: readonly VolumeLamp[], { volume: v }: LookFrameContext['record'], box: Box, shot: boolean) {
  const shell = walls, out = (l: VolumeLamp) => !!shell?.outside(l.x, l.y, l.z), next = all.filter((l) => !out(l)), key = `${lampsKey(all)}|${shell ? shellFound : ''}`;
  if (key === found) return;
  found = key; stop();
  filling = { lamps: next, outside: all.filter(out), job: fillJob(box, next, v, shell, v.seal, THREE.DataUtils.toHalfFloat, shot) };
}
