// #9599, #9600: the light volume. The record's box and lamps (`subjects.box`, `subjects.lamps`) and the page's published
// night lights are added up in a low 3D grid (../light-volume.ts); every lit material reads it once, on full only. Its
// light stays inside the world's shell (../shell-mask.ts). A light the volume shows is left out of the page's painted map;
// on phones there is no volume, and the lamps nobody publishes are painted into that map.
import * as THREE from 'three';
import { insertShaderText } from '../material-hooks.ts';
import { registerLookFrame, registerLookPatch, type LookFrameContext } from '../registry.ts';
import { behindCard, frameShare, LookAgain, shotPage } from '../behind-card.ts';
import { rawOf } from '../ceramic/shapes.ts';
import { fillJob, shellJob, type Job } from '../hall-away.ts';
import type { Filled, HallPart } from '../hall-work.ts';
import { lampClusters, type House, type LampCluster, type VolumeLamp } from '../light-volume.ts';
import { placedFiles, placedOver } from '../placed-files.ts';
import type { ShellMask } from '../shell-mask.ts';
import { arrivalOver } from '../../../arrival-marks.ts';
import { VolumeFade } from '../volume-fade.ts';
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
/** What a usual frame spends on handing the work to a worker, or on the work itself where there is none (hall-away.ts), so dusk does not hold one.
 *  A `?shot` page does it all at once. */
const FILL_MS = 2;
const FADE_IN_S = 1.5;
/** Seconds, at least: from the light of the lamps as they were to that of the lamps as they are. */
const GOES_OVER_S = 2;
let lamps: readonly VolumeLamp[] = [], found = '', filling: { job: Job<Filled>; lamps: VolumeLamp[]; outside: VolumeLamp[] } | null = null, fade = 0, version = 0;
let walls: ShellMask | null = null, building: Job<ShellMask> | null = null, shellFound = '', handed: string | null = null;
const again = new LookAgain(LOOK_AGAIN_MS); let behind: (() => void) | null = null, prepared: LookFrameContext['record'] | null = null;
let over: VolumeFade | null = null, atOnce = true;
/** The shell the light stays in, for the light its walls send back (groups/bounce.ts), which needs it by day too: `wanted`. */
export const volumeShell = { wanted: false, get now(): ShellMask | null { return walls; } };
/** For the features that light the same lamps in another way: what the volume shows (on phones: what is painted for
 *  it). `version` goes up with every change of the lamps. */
export const volumeLamps = { get all() { return lamps; }, get version() { return version; },
  /** What all of them give together, by night, as it is drawn; null while that is still being added up or coming up. */
  get given(): number | null { return filling || building || over || !(uniforms.uVolume.value && fade === 1) ? null : lamps.reduce((sum, l) => sum + l.weight, 0); },
  clusters: (size: number): LampCluster[] => lampClusters(lamps, size) };

const sphere = new THREE.Sphere(), matrix = new THREE.Matrix4(), point = new THREE.Vector3();
/** The space inside a house that publishes it (`userData.innerBox`, in that group's own measure), as it stands in the world. */
export function houseOf(o: THREE.Object3D): House | null {
  const b = o.userData.innerBox as readonly number[] | undefined; if (!b) return null;
  const e = o.matrixWorld.elements, sx = Math.hypot(e[0], e[2]), sz = Math.hypot(e[8], e[10]); if (!(sx > 0 && sz > 0)) return null;
  point.set((b[0] + b[3]) / 2, b[1], (b[2] + b[5]) / 2).applyMatrix4(o.matrixWorld);
  return { x: point.x, z: point.z, halfX: (b[3] - b[0]) / 2 * sx, halfZ: (b[5] - b[2]) / 2 * sz, cos: e[0] / sx, sin: -e[2] / sx, low: point.y, high: point.y + (b[4] - b[1]) * e[5] };
}
const housesKey = (of: readonly House[]) => of.map((h) => Object.values(h).map((v) => v.toFixed(2)).join()).sort().join(' ');
/** Every lamp of the record and every published light in the box that keeps still and steady. A thing made of several
 *  matching meshes is one lamp; one that bobs (gen-mesh/motion.ts) counts at the middle of its way. `shell`, when given, receives the meshes the record names as the shell, `houses` the houses. */
export function findLamps(scene: THREE.Scene, { subjects, volume: v }: LookFrameContext['record'], shell?: THREE.Mesh[], houses?: House[]): VolumeLamp[] {
  const box = subjects.box, out: VolumeLamp[] = [], parts = new Map<unknown, THREE.Sphere>();
  if (!box) return out;
  const add = (key: unknown, at: THREE.Matrix4, geometry: THREE.BufferGeometry, up = 0) => {
    if (!geometry.boundingSphere) geometry.computeBoundingSphere();
    sphere.copy(geometry.boundingSphere!).applyMatrix4(at); sphere.center.y -= up;
    if (!(sphere.radius > 0.01)) return; // an instance slot nobody uses
    const known = parts.get(key); if (known) known.union(sphere); else parts.set(key, sphere.clone());
  };
  scene.traverse((o) => {
    const house = houses && houseOf(o); if (house) houses.push(house);
    if (o.userData.edenLightSources) for (const { x, y, z, live, scale, color } of publishedLights(o)) if (!live) out.push({ x, y, z, weight: Math.max(0.3, Math.min(2, scale)), from: 'published', ...(color && { color }) });
    const mesh = o as THREE.InstancedMesh, material = Array.isArray(mesh.material) ? mesh.material[0] : mesh.material;
    if (!mesh.isMesh) return;
    if (shell && !(mesh as unknown as THREE.BatchedMesh).isBatchedMesh && lookMatches(v.shell, material, mesh)) shell.push(mesh);
    if (!lookMatches(subjects.lamps, material, mesh)) return;
    if (mesh.isInstancedMesh) { for (let i = 0; i < mesh.count; i++) { mesh.getMatrixAt(i, matrix); add(`${mesh.id}:${i}`, matrix.premultiply(mesh.matrixWorld), mesh.geometry); } return; }
    let thing: THREE.Object3D = mesh; for (let p: THREE.Object3D | null = mesh; p; p = p.parent) if (p.userData.entity !== undefined) { thing = p; break; }
    // how far it is from its middle in the pose it was drawn in: out of view the layer lets it rest between two moves
    let up = 0; for (let p: THREE.Object3D | null = mesh; p; p = p.parent) if (p.userData.hoverMiddle !== undefined) up += (p.matrix.elements[13] - p.userData.hoverMiddle) * (p.parent?.matrixWorld.elements[5] ?? 1);
    add(thing, mesh.matrixWorld, mesh.geometry, up);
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

type Box = NonNullable<LookFrameContext['record']['subjects']['box']>;
function show(fill: Filled, box: Box, push: number, now: boolean) {
  const { nx, ny, nz, dx, dy, dz } = fill.grid, half = fill.half as Uint16Array<ArrayBuffer>, was = uniforms.uVolume.value?.image, min = uniforms.uVolumeMin.value, size = uniforms.uVolumeSize.value;
  over = null;
  if (!now && was?.width === nx && was.height === ny && was.depth === nz && min.equals(corner.set(box[0], box[1], box[2])) && size.equals(corner.set(box[3], box[4], box[5]).sub(min))) {
    over = new VolumeFade(fill.grid, was.data as unknown as Uint16Array, fill.cells, half, GOES_OVER_S, THREE.DataUtils.toHalfFloat, THREE.DataUtils.fromHalfFloat); return;
  }
  uniforms.uVolume.value?.dispose(); uniforms.uVolume.value = gridTexture(half, nx, ny, nz); uniforms.uVolume.value.needsUpdate = true;
  min.set(box[0], box[1], box[2]); size.set(box[3], box[4], box[5]).sub(min); uniforms.uVolumePush.value.set(dx, dy, dz).multiplyScalar(push);
}
const corner = new THREE.Vector3(), cells = new THREE.Box3();
function gridTexture(half: Uint16Array<ArrayBuffer>, nx: number, ny: number, nz: number) {
  const texture = new THREE.Data3DTexture(half, nx, ny, nz);
  texture.format = THREE.RGBAFormat; texture.type = THREE.HalfFloatType; texture.minFilter = texture.magFilter = THREE.LinearFilter; return texture;
}
/** A picture further from the lamps that were to those that are. three sends part of a texture from another one that the card has never
 *  seen: here one over the same numbers. */
function goOver(renderer: THREE.WebGLRenderer, dt: number) {
  const texture = uniforms.uVolume.value!, { width, height, depth } = texture.image, from = gridTexture(texture.image.data as unknown as Uint16Array<ArrayBuffer>, width, height, depth);
  over!.step(dt, FILL_MS, ({ x, y, z, nx, ny }) => { cells.min.set(x, y, z); cells.max.set(x + nx, y + ny, z + 1); renderer.copyTextureToTexture(from, texture, cells, cells.min); });
  if (over!.done) over = null;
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
/** Metres. */
const STILL = 0.15;
/** Each lamp where it was `counted`, for as long as it is that near: one that bobs or sways is not added up again and again. The
 *  order may differ (InstanceOrder.ts). A published light goes by its exact place, the one the painted map knows it by. */
export function atRest(all: readonly VolumeLamp[], counted: readonly VolumeLamp[]): VolumeLamp[] {
  const left: (VolumeLamp | null)[] = [...counted], near = (a: VolumeLamp, b: VolumeLamp | null | undefined) => !!b && a.from === 'subject' && b.from === 'subject' && Math.abs(a.weight - b.weight) <= 0.005 && Math.hypot(a.x - b.x, a.y - b.y, a.z - b.z) <= STILL;
  const take = (i: number) => { const l = left[i]!; left[i] = null; return l; }, lost: number[] = [], out = all.map((l, i) => near(l, left[i]) ? take(i) : (lost.push(i), l));
  if (!lost.length) return out;
  // the others are looked up by their place, in squares as wide as that: hundreds against hundreds would hold a picture up
  const places = new Map<number, number[]>(), square = (v: number) => Math.floor(v / STILL), key = (x: number, z: number) => x * 73856093 + z * 19349663;
  left.forEach((l, i) => { if (l?.from !== 'subject') return; const k = key(square(l.x), square(l.z)), here = places.get(k); if (here) here.push(i); else places.set(k, [i]); });
  for (const i of lost) if (all[i].from === 'subject') {
    const l = all[i], x = square(l.x), z = square(l.z); let k: number | undefined;
    for (let dx = -1; dx <= 1 && k === undefined; dx++) for (let dz = -1; dz <= 1 && k === undefined; dz++) k = places.get(key(x + dx, z + dz))?.find((c) => near(l, left[c]));
    if (k !== undefined) out[i] = take(k);
  }
  return out;
}
let counted: VolumeLamp[] = [];
const standing = (all: readonly VolumeLamp[]) => (counted = atRest(all, counted));
const lampsKey = (of: readonly VolumeLamp[]) => of.map((l) => `${lightKey(l)},${l.weight.toFixed(2)}`).sort().join(' ');
function stop() { filling?.job.end(); filling = null; }
function forget() {
  uniforms.uVolume.value?.dispose(); uniforms.uVolume.value = null; uniforms.uVolumeLight.value.setRGB(0, 0, 0);
  if (lamps.length) version++;
  lamps = []; counted = []; found = shellFound = ''; again.forget(); stop(); building?.end(); walls = building = prepared = over = null; fade = 0; atOnce = true;
  handed = null; shareNightLights(null);
}

registerLookFrame({
  id: 'volume',
  start: () => forget,
  /** Behind the page's cover, as soon as the shell's file is placed: nothing of this needs a frame, and the first one comes half a second after
   *  the world stands, which is too short for it (#10597). A part that comes later is another shell, and that one is worked out. */
  beforeLink({ scene, record, tier }) {
    const { volume: v, subjects: { box } } = record;
    if (behind || tier !== 'full' || !box || !(v.strength > 0) || shotPage()) return;
    prepared = record; let all: VolumeLamp[] = [], houses: House[] = [];
    behind = behindCard('start', (until) => {
      const now = performance.now();
      if (again.dueForFile(now)) {
        scene.updateMatrixWorld(); const shell: THREE.Mesh[] = []; houses = []; all = standing(findLamps(scene, record, shell, houses)); findShell(shell, record, box, false);
        if (!building) refill(all, houses, record, box, false);
      }
      if (takeShell(until - now)) refill(all, houses, record, box, false);
      filling?.job.step(until - performance.now());   // shown by the first frame, if it is one at night
    });
    return () => { behind?.(); behind = null; forget(); };
  },
  frame({ renderer, scene, record, tier, night, changed, dt, shot }) {
    const { volume: v, subjects: { box } } = record, light = uniforms.uVolumeLight.value;
    if (changed) { atOnce = true; if (record !== prepared) { counted = []; found = ''; handed = handed && ''; stop(); over = null; } prepared = null; again.forget(); }
    if (!box || !(v.strength > 0)) { if (uniforms.uVolume.value || lamps.length || handed !== null) forget(); return; }
    const day = !(night > 0); if (day) { light.setRGB(0, 0, 0); if (changed && filling) { stop(); found = ''; } }
    if (day && !(volumeShell.wanted && v.shell.length && tier === 'full')) return; // by day nothing is walked, filled or looked up, but for the shell
    const now = performance.now(), look = (changed || !filling && !building && !over) && (tier === 'full' ? again.due(now) : again.dueByClock(now)); // the first frame also when something is worked out: a lamp that came since then would come up slowly
    if (tier !== 'full') {
      if (!look) return;
      const next = standing(findLamps(scene, record)), key = lampsKey(next);
      if (key !== found) { found = key; lamps = next; version++; hand([], next, v); }
      return;
    }
    const until = now + (shot ? Infinity : frameShare(FILL_MS, dt, tier));
    if (look) {
      const shell: THREE.Mesh[] = [], houses: House[] = [], all = standing(findLamps(scene, record, shell, houses)); findShell(shell, record, box, shot);
      if (!building && !day) refill(all, houses, record, box, shot);
    }
    if (takeShell(until - performance.now()) && !day) { const houses: House[] = []; refill(standing(findLamps(scene, record, undefined, houses)), houses, record, box, shot); }
    if (day) return;
    if (filling?.job.step(until - performance.now())) {
      show(filling.job.value!, box, v.push, atOnce || shot); atOnce = false; lamps = filling.lamps; version++; hand(lamps, filling.outside, v); filling = null;
    }
    if (!uniforms.uVolume.value) return;
    if (over) goOver(renderer, dt);
    fade = shot || !arrivalOver() ? 1 : Math.min(1, fade + dt / FADE_IN_S);
    light.set(v.color).multiplyScalar(v.strength * night * fade * Math.PI);
  },
});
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
function refill(all: readonly VolumeLamp[], houses: readonly House[], { volume: v }: LookFrameContext['record'], box: Box, shot: boolean) {
  const shell = walls, out = (l: VolumeLamp) => !!shell?.outside(l.x, l.y, l.z), next = all.filter((l) => !out(l)), key = `${lampsKey(all)}|${shell ? shellFound : ''}|${housesKey(houses)}`;
  if (key === found) return;
  found = key; stop();
  filling = { lamps: next, outside: all.filter(out), job: fillJob(box, next, { ...v, houses }, shell, v.seal, THREE.DataUtils.toHalfFloat, shot) };
}
