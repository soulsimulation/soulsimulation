// #9942: grit, pebbles and small stones near the camera, half sunk in the ground, each with its shade on the sand; and the
// sand that has gathered against walls and trunks as real shape. Where they lie depends on the place alone, so a stone is
// where it was when somebody comes back.
import * as THREE from 'three';
import type { GroundMap } from './map.ts';

export type StoneClass = { /** With a tail of sand in its lee. */ tail: boolean; /** Metres: smallest and largest half length. */ least: number; most: number; /** Drawn within this many metres. */ reach: number; /** A square metre holds this many where they lie thickest. */ dense: number; cell: number; shapes: number; /** Chips broken off a shape's corners. */ detail: number; shade: boolean };
export const CLASSES: readonly StoneClass[] = [
  { least: 0.005, most: 0.016, reach: 8, dense: 42, cell: 0.5, shapes: 1, detail: 0, shade: false, tail: false },
  { least: 0.015, most: 0.040, reach: 18, dense: 12, cell: 1, shapes: 3, detail: 2, shade: true, tail: false },
  { least: 0.035, most: 0.075, reach: 38, dense: 3.8, cell: 3, shapes: 5, detail: 4, shade: true, tail: false },
  // as large as a foot steps over: what is larger is the world's to place, or a body would walk through it
  { least: 0.075, most: 0.15, reach: 78, dense: 0.80, cell: 5, shapes: 6, detail: 7, shade: true, tail: true },
];
/** The highest a stone stands out of the ground, metres. */
export const STEP = 0.15;
/** The most a class ever draws; and beyond how many times its size a stone's worn edges are left out. */
export const CAP = 6000;
const PLAIN = 80;

export function hash(i: number, j: number, s: number): number {
  let h = (Math.imul(i, 374761393) + Math.imul(j, 668265263) + Math.imul(s, 1442695041)) | 0; h = Math.imul(h ^ (h >>> 13), 1274126177); h ^= h >>> 16; h = Math.imul(h, 2246822519); h ^= h >>> 13;
  return (h >>> 0) / 4294967296;
}
const smooth = (a: number, b: number, v: number) => { const t = Math.max(0, Math.min(1, (v - a) / (b - a))); return t * t * (3 - 2 * t); };
function noise(x: number, z: number, s: number) { const i = Math.floor(x), j = Math.floor(z), u = smooth(0, 1, x - i), v = smooth(0, 1, z - j); return (hash(i, j, s) * (1 - u) + hash(i + 1, j, s) * u) * (1 - v) + (hash(i, j + 1, s) * (1 - u) + hash(i + 1, j + 1, s) * u) * v; }
/** How thick stones lie here, 0 to 1: in loose fields with bare places between, and thicker near what stands there. */
export function thickness(x: number, z: number, near: number): number {
  const wide = noise(x / 23, z / 23, 5) * 0.55 + noise(x / 5.1, z / 5.1, 6) * 0.45;
  return Math.min(1, 0.05 + smooth(0.46, 0.74, wide) ** 1.4 + smooth(0.12, 0.6, near) * 0.5);
}

/** A stone: a block broken along flat planes, its edges a little worn. About one unit in half length. Its faces are few and
 *  really flat; between two of them runs a narrow strip whose light turns from the one to the other.
 *  `plain`: without the worn edges, for where they cannot be seen.
 *  `chips`: small breaks at its corners. `flat`: a slab, split along its bed: level top and bottom, broken sides. */
export function stoneGeometry(seed: number, chips: number, flat = false, plain = false): THREE.BufferGeometry {
  const cuts: { n: THREE.Vector3; at: number }[] = [], r = (k: number, s: number) => hash(k, seed, s), add = (x: number, y: number, z: number, at: number) => cuts.push({ n: new THREE.Vector3(x, y, z).normalize(), at });
  if (flat) { add((r(1, 1) - 0.5) * 0.14, 1, (r(1, 2) - 0.5) * 0.14, 0.42 + 0.1 * r(1, 3)); add(0, -1, 0, 0.5); const sides = 7 + Math.floor(r(1, 4) * 4); for (let k = 0; k < sides; k++) { const a = (k + 0.75 * r(k, 5)) / sides * Math.PI * 2; add(Math.cos(a), 0.10 + 0.34 * (r(k, 6) - 0.4), Math.sin(a), 0.70 + 0.26 * r(k, 7)); } }
  else { const planes = 9 + Math.floor(r(1, 4) * 4); for (let k = 0; k < planes; k++) { const y = 1 - 2 * (k + 0.5) / planes, a = k * 2.399963 + (r(k, 5) - 0.5) * 1.6, w = Math.sqrt(1 - y * y); add(Math.cos(a) * w, y + (r(k, 6) - 0.5) * 0.6, Math.sin(a) * w, 0.50 + 0.42 * r(k, 7)); } }
  const v = new THREE.Vector3(), broken = cuts.length;
  for (let k = 0; k < chips; k++) { const a = r(k, 11) * Math.PI * 2, y = r(k, 12) * 1.5 - 0.45; v.set(Math.cos(a), y, Math.sin(a)).normalize(); let reach = 9; for (let c = 0; c < broken; c++) { const d = cuts[c].n.dot(v); if (d > 1e-3) reach = Math.min(reach, cuts[c].at / d); } cuts.push({ n: v.clone(), at: Math.min(1.2, reach) * (0.86 + 0.10 * r(k, 13)) }); }
  // each plane's face: a large square on it, cut down by all the others
  const faces = cuts.map(({ n, at }, k) => {
    const u = new THREE.Vector3(Math.abs(n.y) < 0.9 ? 0 : 1, Math.abs(n.y) < 0.9 ? 1 : 0, 0).cross(n).normalize(), w = new THREE.Vector3().crossVectors(n, u);
    let ring = [[-3, -3], [3, -3], [3, 3], [-3, 3]].map(([a, b]) => new THREE.Vector3().copy(n).multiplyScalar(at).addScaledVector(u, a).addScaledVector(w, b));
    cuts.forEach((c, j) => { if (j === k) return; const next: THREE.Vector3[] = []; ring.forEach((p, i) => { const q = ring[(i + 1) % ring.length], dp = c.n.dot(p) - c.at, dq = c.n.dot(q) - c.at; if (dp <= 1e-6) next.push(p); if ((dp <= 1e-6) !== (dq <= 1e-6)) next.push(new THREE.Vector3().lerpVectors(p, q, dp / (dp - dq))); }); ring = next; });
    return ring.filter((p, i) => p.distanceTo(ring[(i + 1) % ring.length]) > 1e-3);
  });
  const corners: { p: THREE.Vector3; at: { x: THREE.Vector3; n: THREE.Vector3 }[] }[] = [], pos: number[] = [], normal: number[] = [], point = (p: THREE.Vector3, n: THREE.Vector3) => { pos.push(p.x, p.y, p.z); normal.push(n.x, n.y, n.z); };
  const side = new THREE.Vector3(), e1 = new THREE.Vector3(), tri = (a: [THREE.Vector3, THREE.Vector3], b: [THREE.Vector3, THREE.Vector3], c: [THREE.Vector3, THREE.Vector3]) => { side.subVectors(b[0], a[0]).cross(e1.subVectors(c[0], a[0])); if (side.lengthSq() < 1e-12) return; const out = side.dot(e1.copy(a[1]).add(b[1]).add(c[1])) > 0; point(...a); point(...(out ? b : c)); point(...(out ? c : b)); };
  const edges = new Map<string, [THREE.Vector3, THREE.Vector3, THREE.Vector3][]>(), cornerOf = (p: THREE.Vector3) => { let i = corners.findIndex((c) => c.p.distanceTo(p) < 4e-3); if (i < 0) i = corners.push({ p, at: [] }) - 1; return i; };
  faces.forEach((ring, k) => {
    if (ring.length < 3) return; const n = cuts[k].n, mid = new THREE.Vector3(); for (const p of ring) mid.addScaledVector(p, 1 / ring.length);
    const inner = ring.map((p) => new THREE.Vector3().lerpVectors(p, mid, plain ? 0 : Math.min(0.3, 0.05 / Math.max(0.05, p.distanceTo(mid))))), ids = ring.map(cornerOf);
    for (let i = 1; i + 1 < inner.length; i++) tri([inner[0], n], [inner[i], n], [inner[i + 1], n]);
    ids.forEach((id, i) => { corners[id].at.push({ x: inner[i], n }); const j = (i + 1) % ids.length, key = id < ids[j] ? `${id},${ids[j]}` : `${ids[j]},${id}`; const own: [THREE.Vector3, THREE.Vector3, THREE.Vector3] = id < ids[j] ? [inner[i], inner[j], n] : [inner[j], inner[i], n]; const l = edges.get(key); if (l) l.push(own); else edges.set(key, [own]); });
  });
  if (!plain) for (const l of edges.values()) if (l.length > 1) { const [a, b] = l; tri([a[0], a[2]], [a[1], a[2]], [b[1], b[2]]); tri([a[0], a[2]], [b[1], b[2]], [b[0], b[2]]); }
  if (!plain) for (const { p, at } of corners) { // the corner itself: its faces' ends in order round it
    if (at.length < 3) continue; const n = new THREE.Vector3(); for (const a of at) n.add(a.n); n.normalize(); const u = new THREE.Vector3(Math.abs(n.y) < 0.9 ? 0 : 1, Math.abs(n.y) < 0.9 ? 1 : 0, 0).cross(n).normalize(), w = new THREE.Vector3().crossVectors(n, u), turn = (x: THREE.Vector3) => Math.atan2(e1.subVectors(x, p).dot(w), e1.dot(u));
    at.sort((a, b) => turn(a.x) - turn(b.x)); for (let i = 1; i + 1 < at.length; i++) tri([at[0].x, at[0].n], [at[i].x, at[i].n], [at[i + 1].x, at[i + 1].n]);
  }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); g.setAttribute('normal', new THREE.Float32BufferAttribute(normal, 3)); g.computeBoundingBox();
  const size = g.boundingBox!.getSize(new THREE.Vector3()), mid = g.boundingBox!.getCenter(new THREE.Vector3()), by = 2 / Math.max(size.x, size.z), high = flat ? 1 : (1.25 + 0.55 * r(1, 9)) / (size.y * by);
  g.translate(-mid.x, -mid.y, -mid.z); g.scale(by, by * high, by); g.normalizeNormals(); g.computeBoundingBox(); g.computeBoundingSphere(); return g;
}
/** The sand a stone keeps in its lee: a low ridge from the stone (x = 0) to its end (x = 1), one unit wide and high. */
export function tailGeometry(): THREE.BufferGeometry {
  const LONG = 7, WIDE = 6, pos: number[] = [], index: number[] = [];
  for (let i = 0; i <= LONG; i++) for (let j = 0; j <= WIDE; j++) { const x = i / LONG, side = j / WIDE * 2 - 1, half = (1 - x) ** 0.7 * (0.75 + 0.25 * Math.sin(x * 3.1)) + 0.02; pos.push(x, (1 - x) ** 1.4 * (1 - side * side) ** 1.5 - 0.06, side * half); }
  for (let i = 0; i < LONG; i++) for (let j = 0; j < WIDE; j++) { const a = i * (WIDE + 1) + j, b = a + WIDE + 1; index.push(a, a + 1, b, a + 1, b + 1, b); }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); g.setIndex(index); g.computeVertexNormals(); return g;
}

const quiet = (mesh: THREE.Mesh, name: string) => { mesh.name = name; mesh.frustumCulled = false; mesh.castShadow = false; mesh.receiveShadow = true; mesh.raycast = () => {}; mesh.userData.cameraTransparent = true; mesh.userData.lookGround = true; };
const shared = { uStoneSun: { value: new THREE.Vector4(1, 0, 1, 1) }, uStoneDust: { value: new THREE.Color(1, 1, 1) } };

/** Rock: a skin, dust on what faces up. `reach`: gone at this many metres; 0: a shape that brings its own `stoneOwn` and `stoneKind`. */
export function stoneMaterial(reach: number): THREE.MeshStandardMaterial {
  const m = new THREE.MeshStandardMaterial({ roughness: 0.88, metalness: 0 }); m.name = 'look ground stone';
  m.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, shared);
    shader.vertexShader = shader.vertexShader.replace('#include <common>', `#include <common>\nvarying vec3 vStoneOwn; varying vec2 vStoneKind;${reach ? '' : ' attribute vec3 stoneOwn; attribute vec2 stoneKind;'}`);
    if (!reach) shader.vertexShader = shader.vertexShader.replace('#include <begin_vertex>', `#include <begin_vertex>
vStoneOwn = stoneOwn; vStoneKind = stoneKind;
#ifdef USE_INSTANCING
vStoneKind = fract( vStoneKind + instanceMatrix[ 3 ].xz * 7.31 );
#endif`)
      .replace('#include <color_vertex>', '#include <color_vertex>\nvColor.rgb = color.rgb;'); // of this stone, not of the drawing it stands for
    else shader.vertexShader = shader.vertexShader.replace('#include <begin_vertex>', `#include <begin_vertex>\n{ vec3 o = ( modelMatrix * instanceMatrix * vec4( 0.0, 0.0, 0.0, 1.0 ) ).xyz; float s = 1.0 - smoothstep( ${(reach * 0.72).toFixed(2)}, ${reach.toFixed(2)}, distance( cameraPosition, o ) ); transformed *= s; vStoneOwn = position; vStoneKind = fract( o.xz * 7.31 ); }`);
    shader.fragmentShader = shader.fragmentShader.replace('#include <common>', `#include <common>
varying vec3 vStoneOwn; varying vec2 vStoneKind; uniform vec3 uStoneDust;
float stoneHash( vec3 p ) { p = fract( p * 0.1031 ); p += dot( p, p.zyx + 31.32 ); return fract( ( p.x + p.y ) * p.z ); }
float stoneNoise( vec3 p ) { vec3 i = floor( p ), t = p - i; t = t * t * ( 3.0 - 2.0 * t ); vec2 e = vec2( 0.0, 1.0 );
  return mix( mix( mix( stoneHash( i ), stoneHash( i + e.yxx ), t.x ), mix( stoneHash( i + e.xyx ), stoneHash( i + e.yyx ), t.x ), t.y ), mix( mix( stoneHash( i + e.xxy ), stoneHash( i + e.yxy ), t.x ), mix( stoneHash( i + e.xyy ), stoneHash( i + e.yyy ), t.x ), t.y ), t.z ); }
/** How deep the stone's skin lies here: a grain, and on a few stones the bubbles of lava. Each goes before it is smaller than two
 *  points of the screen. */
float stoneSkin( vec3 p, float px ) { float fine = smoothstep( 0.050, 0.018, px ), pits = vStoneKind.x < 0.22 ? smoothstep( 0.62, 0.92, stoneNoise( p * 9.0 + 5.0 ) ) : 0.0; return 0.55 * stoneNoise( p * 4.0 ) + fine * ( 0.22 * stoneNoise( p * 11.0 + 3.0 ) - 0.45 * pits ); }`)
      .replace('#include <normal_fragment_maps>', `#include <normal_fragment_maps>
{
  vec3 p = vStoneOwn + vStoneKind.xyy * 13.0; float px = length( fwidth( vStoneOwn ) ), near = smoothstep( 0.13, 0.05, px ), skin = stoneSkin( p, px ), face = inverseTransformDirection( normal, viewMatrix ).y;
  vec3 sx = dFdx( - vViewPosition ), sy = dFdy( - vViewPosition ), r1 = cross( sy, normal ), r2 = cross( normal, sx ); float det = dot( sx, r1 ), size = length( sx ) / max( 1e-5, length( dFdx( vStoneOwn ) ) );
  vec2 dh = vec2( dFdx( skin ), dFdy( skin ) ) * 0.075 * size * near; vec3 grad = sign( det ) * ( dh.x * r1 + dh.y * r2 );
  normal = normalize( abs( det ) * normal - grad );
  // dark stone with a tone of its own; fine dust lies on what faces up, and rises from the ground
  float up = mix( face, inverseTransformDirection( normal, viewMatrix ).y, 0.3 ), dusty = smoothstep( 0.35, 0.90, up + ( stoneNoise( p * 5.0 ) - 0.5 ) * 0.8 ) * ( 0.62 + 0.38 * vStoneKind.y );
  dusty = max( dusty, 0.55 * smoothstep( 0.10, -0.30, vStoneOwn.y ) );
  diffuseColor.rgb *= mix( 1.0, 0.78 + 0.55 * clamp( skin + 0.1, 0.0, 1.0 ), near ); diffuseColor.rgb = mix( diffuseColor.rgb, uStoneDust, dusty * 0.8 );
}`);
  };
  m.customProgramCacheKey = () => `look-ground-stone:${reach}`; return m;
}
/** The shade a stone throws: dark where it touches, then a streak away from the sun that softens with its length. */
function shadeMaterial(reach: number): THREE.ShadowMaterial {
  const m = new THREE.ShadowMaterial({ color: 0x000000, transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2 }); m.name = 'look ground shade';
  m.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, shared);
    shader.vertexShader = shader.vertexShader.replace('#include <common>', '#include <common>\nattribute vec2 stone; uniform vec4 uStoneSun; varying vec3 vShade;')
      .replace('#include <begin_vertex>', `#include <begin_vertex>
{ // the plane's x is across, z along the streak; the length is what this height throws at this sun
  vec3 o = ( modelMatrix * instanceMatrix * vec4( 0.0, 0.0, 0.0, 1.0 ) ).xyz; float s = 1.0 - smoothstep( ${(reach * 0.72).toFixed(2)}, ${reach.toFixed(2)}, distance( cameraPosition, o ) );
  float wide = stone.x * 1.35, far = min( stone.y * uStoneSun.z, stone.x * 9.0 ); vec2 away = - uStoneSun.xy, side = vec2( away.y, - away.x );
  vec2 q = side * position.x * wide + away * mix( - wide, far + stone.x, position.z + 0.5 ); transformed = vec3( q.x, 0.004, q.y ) * s; vShade = vec3( position.x, mix( - wide, far + stone.x, position.z + 0.5 ) / stone.x, far / stone.x );
}`);
    shader.fragmentShader = shader.fragmentShader.replace('#include <common>', '#include <common>\nuniform vec4 uStoneSun; varying vec3 vShade;')
      .replace('gl_FragColor = vec4( color, opacity * ( 1.0 - getShadowMask() ) );', `float across = abs( vShade.x ) * 1.35, along = vShade.y;
  float touch = smoothstep( 1.35, 0.55, length( vec2( across, along ) ) );
  float run = clamp( along / max( 0.2, vShade.z ), 0.0, 1.0 ), soft = 0.10 + 0.42 * run, body = along < 0.0 ? length( vec2( across, along ) ) : along > vShade.z ? length( vec2( across, along - vShade.z ) ) : across;
  float streak = ( 1.0 - smoothstep( 0.86 - soft, 0.86 + soft * 0.6, body * ( 1.0 + 0.30 * run ) ) ) * ( 1.0 - 0.45 * run );
  gl_FragColor = vec4( color, 1.0 - ( 1.0 - 0.36 * touch ) * ( 1.0 - uStoneSun.w * 0.82 * streak * getShadowMask() ) );`);
  };
  m.customProgramCacheKey = () => `look-ground-shade:${reach}`; return m;
}

type Laid = { spec: StoneClass; meshes: THREE.InstancedMesh[]; shade: THREE.InstancedMesh | null; stone: THREE.InstancedBufferAttribute | null; tails: THREE.InstancedMesh | null; /** Where the camera was when they were laid, and for which map. */ at: THREE.Vector2; made: string };
export class GroundStones {
  readonly group = new THREE.Group();
  private readonly laid: Laid[] = [];
  /** `sand`: what the ground wears, for the tails. */
  constructor(sand: THREE.Material) {
    this.group.name = 'look ground stones'; this.group.userData.cameraTransparent = true;
    CLASSES.forEach((spec, k) => {
      const wear = stoneMaterial(spec.reach), meshes = Array.from({ length: spec.shapes * 2 }, (_, s) => { const m = new THREE.InstancedMesh(stoneGeometry(k * 10 + s % spec.shapes + 1, spec.detail, false, s >= spec.shapes), wear, Math.ceil(CAP / spec.shapes)); m.setColorAt(0, new THREE.Color(1, 1, 1)); m.count = 0; quiet(m, `look ground stones ${k}.${s}`); this.group.add(m); return m; });
      let shade: THREE.InstancedMesh | null = null, stone: THREE.InstancedBufferAttribute | null = null;
      if (spec.shade) { const plane = new THREE.PlaneGeometry(2, 1).rotateX(-Math.PI / 2); plane.attributes.position.needsUpdate = true; stone = new THREE.InstancedBufferAttribute(new Float32Array(CAP * 2), 2); plane.setAttribute('stone', stone); shade = new THREE.InstancedMesh(plane, shadeMaterial(spec.reach), CAP); shade.count = 0; quiet(shade, `look ground shade ${k}`); this.group.add(shade); }
      const tails = spec.tail ? new THREE.InstancedMesh(tailGeometry(), sand, CAP) : null; if (tails) { tails.count = 0; quiet(tails, `look ground tails ${k}`); this.group.add(tails); }
      this.laid.push({ spec, meshes, shade, stone, tails, at: new THREE.Vector2(Infinity, Infinity), made: '' });
    });
  }
  /** `sun`: towards it; `share`: how much of the light on level ground is the sun's, 0 to 1. */
  light(sun: THREE.Vector3, share: number, dust: THREE.Color) { shared.uStoneDust.value.copy(dust); const flat = Math.hypot(sun.x, sun.z) || 1; shared.uStoneSun.value.set(sun.x / flat, sun.z / flat, Math.min(9, flat / Math.max(0.05, sun.y)), share); }
  /** Lay them again when the camera has gone on by a part of a class's reach, or the map or the amount is another one: one
   *  class a frame, so that no frame waits for all. */
  update(map: GroundMap, eye: THREE.Vector3, amount: number, palette: readonly THREE.Color[], wind: number) {
    if (!map.ready) return;
    const key = `${map.version}|${amount}|${wind}`, k = this.laid.findIndex((l) => l.made !== key || Math.hypot(eye.x - l.at.x, eye.z - l.at.y) > l.spec.reach * 0.1); if (k < 0) return;
    const due = this.laid[k]; due.made = key; due.at.set(eye.x, eye.z);
    const m = new THREE.Matrix4(), q = new THREE.Quaternion(), turn = new THREE.Quaternion(), turnTo = new THREE.Quaternion(), up = new THREE.Vector3(0, 1, 0), n = new THREE.Vector3(), p = new THREE.Vector3(), s = new THREE.Vector3(), c = new THREE.Color(), one = new THREE.Vector3(1, 1, 1), axis = new THREE.Vector3(), lee = new THREE.Quaternion().setFromAxisAngle(up, -wind), long = new THREE.Vector3();
    {
      const { spec, meshes, shade, stone, tails } = due, counts = meshes.map(() => 0), most = meshes[0].instanceMatrix.count, high = Math.max(0, eye.y - (map.height(eye.x, eye.z) ?? map.region!.base)), flat = Math.sqrt(Math.max(0, spec.reach ** 2 - high * high)); let shades = 0, tailed = 0;
      const each = Math.max(1, Math.round(spec.dense * amount * spec.cell * spec.cell)), i0 = Math.floor((eye.x - flat) / spec.cell), i1 = Math.floor((eye.x + flat) / spec.cell), j0 = Math.floor((eye.z - flat) / spec.cell), j1 = Math.floor((eye.z + flat) / spec.cell);
      const lie: number[] = []; // place, cell and number of each
      if (amount > 0 && flat > 0) for (let j = j0; j <= j1; j++) for (let i = i0; i <= i1; i++) for (let e = 0; e < each; e++) {
        const seed = k * 1000 + e * 11, x = (i + hash(i, j, seed)) * spec.cell, z = (j + hash(i, j, seed + 1)) * spec.cell; if (Math.hypot(x - eye.x, z - eye.z) > flat) continue;
        const contact = map.mark(x, z, 0); if (contact > 0.45) continue;
        if (hash(i, j, seed + 2) > thickness(x, z, map.mark(x, z, 1)) * (1 - 0.5 * map.mark(x, z, 2)) * (1 - 0.8 * map.mark(x, z, 3))) continue;
        lie.push(x, z, i, j, e);
      }
      const room = 0.8 * CAP * 5 / Math.max(1, lie.length); // too many: fewer everywhere, not none on one side
      for (let a = 0; a < lie.length; a += 5) {
        const [x, z, i, j, e] = lie.slice(a, a + 5), seed = k * 1000 + e * 11; if (room < 1 && hash(i, j, seed + 14) > room) continue;
        const y = map.height(x, z); if (y === null) continue;
        const dx = (map.height(x + 0.4, z) ?? y) - (map.height(x - 0.4, z) ?? y), dz = (map.height(x, z + 0.4) ?? y) - (map.height(x, z - 0.4) ?? y); n.set(-dx, 0.8, -dz).normalize(); if (n.y < 0.75) continue;
        const shape = Math.floor(hash(i, j, seed + 3) * spec.shapes) + (Math.hypot(x - eye.x, y - eye.y, z - eye.z) > PLAIN * spec.most ? spec.shapes : 0), mesh = meshes[shape]; if (counts[shape] >= most) continue;
        const size = spec.least + (spec.most - spec.least) * hash(i, j, seed + 4) ** 3, sunk = Math.max(0.06 + 0.4 * hash(i, j, seed + 5), 1.3 - STEP / size);
        q.setFromUnitVectors(up, n); axis.set(hash(i, j, seed + 6) - 0.5, 0, hash(i, j, seed + 7) - 0.5).normalize(); turn.setFromAxisAngle(up, hash(i, j, seed + 8) * 6.2832);
        p.set(x, y, z);
        if (shade && stone && shades < CAP) { m.compose(p, q, one); shade.setMatrixAt(shades, m); stone.setXY(shades++, size * 0.86, size * (0.66 - sunk * 0.7)); }
        if (tails && tailed < CAP) { tails.setMatrixAt(tailed++, m.compose(p, turnTo.copy(q).multiply(lee), long.set(size * (1.7 + 1.5 * hash(i, j, seed + 13)), size * (0.22 - 0.2 * sunk), size * 0.8))); }
        q.multiply(turn).multiply(turn.setFromAxisAngle(axis, (hash(i, j, seed + 9) - 0.5) * 0.7));
        p.addScaledVector(n, size * (0.42 - sunk)); s.setScalar(size); m.compose(p, q, s); mesh.setMatrixAt(counts[shape], m);
        const pick = hash(i, j, seed + 10), v = hash(i, j, seed + 12); // stones broken off the rock around, each a little its own
        if (palette.length) c.copy(palette[Math.min(palette.length - 1, Math.floor(pick ** 1.6 * palette.length))]); else map.tint(x, z, c).multiplyScalar(0.5);
        c.multiplyScalar(0.8 + 0.7 * v);
        mesh.setColorAt(counts[shape]++, c);
      }
      meshes.forEach((mesh, a) => { mesh.count = counts[a]; mesh.visible = counts[a] > 0; mesh.instanceMatrix.needsUpdate = true; if (mesh.instanceColor) mesh.instanceColor.needsUpdate = true; });
      if (tails) { tails.count = tailed; tails.visible = tailed > 0; tails.instanceMatrix.needsUpdate = true; }
      if (shade && stone) { shade.count = shades; shade.visible = shades > 0; shade.instanceMatrix.needsUpdate = stone.needsUpdate = true; }
    }
  }
  get count() { return this.laid.reduce((n, l) => n + l.meshes.reduce((a, m) => a + m.count, 0), 0); }
  dispose() { this.group.removeFromParent(); for (const { meshes, shade, tails } of this.laid) { if (tails) { tails.geometry.dispose(); tails.dispose(); } for (const m of [...meshes, ...(shade ? [shade] : [])]) { m.geometry.dispose(); (m.material as THREE.Material).dispose(); m.dispose(); } } }
}

/** Height of the sand gathered at a place, as a share of the most there is. */
export const gathered = (mark: number) => smooth(0.08, 0.85, mark);
/** Metres: sand lies this high at a wall's face and slopes as loose sand does; where a body can stand it hides no foot. */
export const AT_WALL = 0.2, UNDERFOOT = 0.05;
/** Metres to either side within which two things make a doorway: the way through stays swept. */
const PASSAGE = 1.8, WAYS = [[1, 0], [0, 1], [1, 1], [1, -1]] as const;
/** The gathered sand as a mesh over the map's own squares, where it is at least a finger high. It sinks into the ground at
 *  its foot, and wears the ground's own look, so no border shows. */
export function driftGeometry(map: GroundMap, most: number): THREE.BufferGeometry | null {
  const r = map.region; if (!r || !map.ready || !(most > 0)) return null;
  const n = map.side, step = r.size / n, least = 0.012, sink = 0.016, ids = new Map<number, number>(), pos: number[] = [], index: number[] = [];
  const x = (i: number) => r.x + ((i + 0.5) / n - 0.5) * r.size, z = (j: number) => r.z + ((j + 0.5) / n - 0.5) * r.size;
  const high = new Float32Array(n * n), stands = (i: number, j: number) => map.stands(i, j);
  // is something within two metres this way? and is this a way through: something on both sides, and nothing ahead or behind
  const near = (i: number, j: number, a: number, b: number) => { for (let k = 1; k <= Math.round(PASSAGE / step / Math.hypot(a, b)); k++) if (stands(i + a * k, j + b * k)) return true; return false; };
  const passage = (i: number, j: number) => WAYS.some(([a, b]) => near(i, j, a, b) && near(i, j, -a, -b) && !near(i, j, b, -a) && !near(i, j, -b, a));
  for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) {
    const g = map.mark(x(i), z(j), 1); if (g < 0.08) continue;
    const full = most * gathered(g) * (0.72 + 0.56 * noise(x(i) / 1.9, z(j) / 1.9, 9));
    high[j * n + i] = stands(i, j) ? Math.min(full, AT_WALL) : full <= least || passage(i, j) ? 0 : UNDERFOOT * (1 - Math.exp(-full / UNDERFOOT));
  }
  const rise = (i: number, j: number) => high[j * n + i];
  const id = (i: number, j: number): number => { const k = j * n + i; let v = ids.get(k); if (v === undefined) { const y = map.height(x(i), z(j)); v = y === null ? -1 : pos.push(x(i), y + rise(i, j) - sink, z(j)) / 3 - 1; ids.set(k, v); } return v; };
  for (let j = 1; j < n - 2; j++) for (let i = 1; i < n - 2; i++) {
    if (Math.max(rise(i, j), rise(i + 1, j), rise(i, j + 1), rise(i + 1, j + 1)) < least) continue;
    const a = id(i, j), b = id(i + 1, j), c = id(i, j + 1), d = id(i + 1, j + 1); if (a < 0 || b < 0 || c < 0 || d < 0) continue;
    index.push(a, c, b, b, c, d);
  }
  if (!index.length) return null;
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); g.setIndex(index); g.computeVertexNormals(); g.computeBoundingSphere(); return g;
}
export function driftMesh(geometry: THREE.BufferGeometry, material: THREE.Material): THREE.Mesh { const m = new THREE.Mesh(geometry, material); quiet(m, 'look ground drift'); m.frustumCulled = true; return m; }
