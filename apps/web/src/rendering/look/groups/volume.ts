// #9599, #9600: the light volume. The record's box and lamps (`subjects.box`, `subjects.lamps`) and the page's published
// night lights are added up in a low 3D grid (../light-volume.ts); every lit material reads it once, on full only. Its
// light stays inside the world's shell (../shell-mask.ts). A light the volume shows is left out of the page's painted map;
// on phones there is no volume, and the lamps nobody publishes are painted into that map.
import * as THREE from 'three';
import { insertShaderText } from '../material-hooks.ts';
import { registerLookFrame, registerLookPatch, type LookFrameContext } from '../registry.ts';
import { lampClusters, VolumeFill, volumeGrid, type LampCluster, type VolumeLamp } from '../light-volume.ts';
import { panesNow } from '../pane-glass.ts';
import { ShellMask, type ShellPart } from '../shell-mask.ts';
import { WindowLight, type PanePart } from '../window-light.ts';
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
  /** Two lights in one lamp (#10198). `faint`: the share that goes all of `reach`, an even glow on walls, glass and the far
   *  side of the room. `near`: the pool around the lamp, `nearReach` metres wide each way, `nearSoft` blunt at its peak, dark
   *  between one and the next. */
  faint: 1,
  near: 0,
  nearReach: 7,
  nearSoft: 1,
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
  /** Lit windows and open doors light the ground outside the shell, in the colour of their panes (../window-light.ts): how
   *  much of the light behind them comes out (1 is physical; 0: none), and how far it goes, metres. */
  windows: 0,
  windowReach: 14,
  /** The most of it any place gets, so that a door does not outshine the pools behind it; a pool's middle has some 0.15. */
  windowLimit: 0.12,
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
    // inside the shell 1; outside, where a cell holds the light of the windows itself as a colour, -1; in the wall through 0
    float volumeSide = clamp( volumeCell.w / max( length( volumeCell.xyz ), 1e-6 ), - 1.0, 1.0 );
    irradiance += volumeCell.rgb * ( max( 0.0, - volumeSide ) * uVolumeLight );
    // straight from the lamps; and what the lit ground sends back up, in its own warm colour, so a body in front of a lamp is no black hole
    irradiance += ( max( 0.0, 0.25 * volumeCell.w + 0.5 * dot( volumeCell.xyz, volumeN ) ) + volumeCell.w * 0.07 * ( 1.0 - 0.8 * volumeN.y ) * vec3( 1.0, 0.62, 0.42 ) ) * max( 0.0, volumeSide ) * uVolumeLight;
  }
}
#endif`, 'before'),
});

/** How often the scene is walked for lamps that came, went or moved, at night only. */
const LOOK_AGAIN_MS = 2000;
/** What a frame spends on filling, so dusk does not hold one. A `?shot` page fills at once. */
const FILL_MS = 2;
const FADE_IN_S = 1.5;
let lamps: readonly VolumeLamp[] = [], found = '', lookedAt = -Infinity, filling: { fill: VolumeFill; lamps: VolumeLamp[]; outside: VolumeLamp[]; windows?: WindowLight } | null = null, fade = 0, version = 0;
let walls: ShellMask | null = null, building: ShellMask | null = null, shellFound = '', handed: string | null = null;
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
function shellParts(meshes: readonly THREE.Mesh[]): ShellPart[] {
  return meshes.flatMap((mesh) => {
    const { position } = mesh.geometry.attributes, { index } = mesh.geometry, copies = (mesh as THREE.InstancedMesh).isInstancedMesh ? (mesh as THREE.InstancedMesh).count : 1;
    if (!position) return [];
    return Array.from({ length: copies }, (_, n): ShellPart => {
      const at = new THREE.Matrix4();
      if ((mesh as THREE.InstancedMesh).isInstancedMesh) (mesh as THREE.InstancedMesh).getMatrixAt(n, at);
      at.premultiply(mesh.matrixWorld);
      return { triangles: Math.floor((index ?? position).count / 3), corner: (i, out) => { point.fromBufferAttribute(position, index ? index.getX(i) : i).applyMatrix4(at).toArray(out as unknown as number[]); } };
    });
  });
}
/** Names the shell as it stands, so that another one, or the same one moved, is worked out again. */
const shellKey = (meshes: readonly THREE.Mesh[]) => meshes.map((m) => `${m.geometry.uuid}:${(m as THREE.InstancedMesh).count ?? 1}:${m.matrixWorld.elements.map((e) => e.toFixed(2))}`).sort().join(' ');

function show(fill: VolumeFill, box: NonNullable<LookFrameContext['record']['subjects']['box']>, push: number) {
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
function forget() {
  uniforms.uVolume.value?.dispose(); uniforms.uVolume.value = null; uniforms.uVolumeLight.value.setRGB(0, 0, 0);
  if (lamps.length) version++;
  lamps = []; found = shellFound = ''; lookedAt = -Infinity; filling = walls = building = null; fade = 0;
  handed = null; shareNightLights(null);
}

registerLookFrame({
  id: 'volume',
  start: () => forget,
  frame({ scene, record, tier, night, changed, dt, shot }) {
    const { volume: v, subjects: { box } } = record, light = uniforms.uVolumeLight.value;
    if (changed) { found = shellFound = ''; handed = handed && ''; lookedAt = -Infinity; filling = building = null; }
    if (!box || !(v.strength > 0)) { if (uniforms.uVolume.value || lamps.length || handed !== null) forget(); return; }
    const day = !(night > 0); if (day) light.setRGB(0, 0, 0);
    if (day && !(volumeShell.wanted && v.shell.length && tier === 'full')) return; // by day nothing is walked, filled or looked up, but for the shell
    const now = performance.now(), look = !filling && !building && now - lookedAt >= LOOK_AGAIN_MS;
    if (look) lookedAt = now;
    if (tier !== 'full') {
      if (!look) return;
      const next = findLamps(scene, record), key = lampsKey(next);
      if (key !== found) { found = key; lamps = next; version++; hand([], next, v); }
      return;
    }
    const until = now + (shot ? Infinity : FILL_MS);
    if (look) {
      const shell: THREE.Mesh[] | undefined = v.shell.length ? [] : undefined, all = findLamps(scene, record, shell), key = shell?.length ? shellKey(shell) : '';
      if (key !== shellFound || !shell?.length) { shellFound = key; walls = null; if (shell?.length) building = new ShellMask(box, volumeGrid(box, v.cell), shellParts(shell), v.seal); }
      if (!day && !uniforms.uVolume.value) hand(all, [], v); // nobody paints them in the meantime: they come up once, in their own colour
      if (!building && !day) refill(all, record, box);
    }
    if (building?.step(until - performance.now())) { if (building.closed) walls = building; building = null; found = ''; if (!day) refill(findLamps(scene, record), record, box); }
    if (day) return;
    if (filling?.fill.step(until - performance.now()) && lightWindows(filling, record, box)?.step(until - performance.now()) !== false) {
      show(filling.fill, box, v.push); lamps = filling.lamps; version++; hand(lamps, filling.outside, v); filling = null;
    }
    if (!uniforms.uVolume.value) return;
    fade = shot ? 1 : Math.min(1, fade + dt / FADE_IN_S);
    light.set(v.color).multiplyScalar(v.strength * night * fade * Math.PI);
  },
});
/** After the lamps, what comes out through the windows; undefined when there are none. */
function lightWindows(now: NonNullable<typeof filling>, { volume: v, glass }: LookFrameContext['record'], box: NonNullable<LookFrameContext['record']['subjects']['box']>): WindowLight | undefined {
  if (!(v.windows > 0) || !walls) return undefined;
  return now.windows ??= new WindowLight(box, now.fill.grid, now.fill.cells, walls, panesNow.meshes.flatMap((m) => paneParts(m, glass.thickness)), { strength: v.windows, reach: v.windowReach, limit: v.windowLimit }, now.fill.half, THREE.DataUtils.toHalfFloat);
}
/** Deep glass takes nearly all light; the panes' own glow, drawn at their edges, stands for more of it. So much comes through at least. */
const THROUGH = 0.5;
/** A mesh of panes, with what each corner lets through: its colour, as deep as the pane is thick. */
function paneParts(mesh: THREE.Mesh, thickness: number): PanePart[] {
  const { color, _pane: pane } = mesh.geometry.attributes, own = (mesh.material as THREE.MeshStandardMaterial).color, { index } = mesh.geometry;
  if (!color || !own) return [];
  return shellParts([mesh]).map((part) => ({ ...part, through: (i, out) => {
    const at = index ? index.getX(i) : i, way = pane && thickness > 0 ? (pane.getX(at) || thickness) / thickness : 1, one = (c: number) => Math.max(c, 0.002) ** way;
    const r = one(color.getX(at) * own.r), g = one(color.getY(at) * own.g), b = one(color.getZ(at) * own.b), k = Math.max(1, THROUGH / Math.max(1e-6, 0.2126 * r + 0.7152 * g + 0.0722 * b));
    out[0] = r * k; out[1] = g * k; out[2] = b * k;
  } }));
}
/** Add the lamps up again if they changed. A lamp outside the shell is the painted map's, not the volume's. */
function refill(all: readonly VolumeLamp[], { volume: v }: LookFrameContext['record'], box: NonNullable<LookFrameContext['record']['subjects']['box']>) {
  const shell = walls, out = (l: VolumeLamp) => !!shell?.outside(l.x, l.y, l.z), next = all.filter((l) => !out(l)), key = `${lampsKey(all)}|${shell ? shellFound : ''}|${v.windows > 0 ? panesNow.version : ''}`;
  if (key === found) return;
  found = key;
  filling = { lamps: next, outside: all.filter(out), fill: new VolumeFill(box, next, { ...v, ...(shell && { mask: (x: number, y: number, z: number) => shell.share(x, y, z) }) }, THREE.DataUtils.toHalfFloat) };
}
