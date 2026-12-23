// #9942: grit, pebbles and small stones near the camera, half sunk in the ground, each with its shade on the sand; and the
// sand that has gathered against walls and trunks as real shape. Where they lie depends on the place alone, so a stone is
// where it was when somebody comes back.
import * as THREE from 'three';
import type { GroundMap } from './map.ts';

export type StoneClass = { /** With a tail of sand in its lee. */ tail: boolean; /** Metres: smallest and largest half length. */ least: number; most: number; /** Drawn within this many metres. */ reach: number; /** A square metre holds this many where they lie thickest. */ dense: number; cell: number; shapes: number; detail: number; shade: boolean };
export const CLASSES: readonly StoneClass[] = [
  { least: 0.005, most: 0.016, reach: 11, dense: 42, cell: 0.5, shapes: 1, detail: 1, shade: false, tail: false },
  { least: 0.015, most: 0.040, reach: 26, dense: 9, cell: 1, shapes: 3, detail: 2, shade: true, tail: false },
  { least: 0.035, most: 0.075, reach: 60, dense: 1.3, cell: 3, shapes: 4, detail: 4, shade: true, tail: true },
];
/** The most a class ever draws. */
export const CAP = 3600;

export function hash(i: number, j: number, s: number): number {
  let h = (Math.imul(i, 374761393) + Math.imul(j, 668265263) + Math.imul(s, 1442695041)) | 0; h = Math.imul(h ^ (h >>> 13), 1274126177); h ^= h >>> 16; h = Math.imul(h, 2246822519); h ^= h >>> 13;
  return (h >>> 0) / 4294967296;
}
const smooth = (a: number, b: number, v: number) => { const t = Math.max(0, Math.min(1, (v - a) / (b - a))); return t * t * (3 - 2 * t); };
function noise(x: number, z: number, s: number) { const i = Math.floor(x), j = Math.floor(z), u = smooth(0, 1, x - i), v = smooth(0, 1, z - j); return (hash(i, j, s) * (1 - u) + hash(i + 1, j, s) * u) * (1 - v) + (hash(i, j + 1, s) * (1 - u) + hash(i + 1, j + 1, s) * u) * v; }
/** How thick stones lie here, 0 to 1: in loose fields with bare places between, and thicker near what stands there. */
export function thickness(x: number, z: number, near: number): number {
  const wide = noise(x / 13, z / 13, 5) * 0.55 + noise(x / 4.1, z / 4.1, 6) * 0.45;
  return Math.min(1, 0.02 + smooth(0.46, 0.74, wide) ** 1.4 + smooth(0.12, 0.6, near) * 0.5);
}

/** A stone: a block broken along a few planes, its edges only a little worn. About one unit in half length, flat side down. */
export function stoneGeometry(seed: number, detail: number): THREE.BufferGeometry {
  const ball = new THREE.IcosahedronGeometry(1, detail), p = ball.attributes.position as THREE.BufferAttribute, d = new THREE.Vector3(), cuts: { n: THREE.Vector3; at: number }[] = [], planes = 8 + Math.floor(hash(seed, 7, 9) * 4);
  for (let k = 0; k < planes; k++) { const y = 1 - 2 * (k + 0.5) / planes, a = k * 2.399963 + (hash(k, seed, 1) - 0.5) * 1.5, r = Math.sqrt(1 - y * y); cuts.push({ n: new THREE.Vector3(Math.cos(a) * r, y + (hash(k, seed, 2) - 0.5) * 0.55, Math.sin(a) * r).normalize(), at: 0.46 + 0.5 * hash(k, seed, 3) }); }
  // the planes meet in edges; a high power of the sum rounds them by a hair
  const reach = (v: THREE.Vector3) => { let sum = 0; for (const { n, at } of cuts) sum += Math.max(0, n.dot(v) / at) ** 34; return (sum + 1) ** (-1 / 34) * (1 + 0.022 * Math.sin(v.x * 7 + seed) * Math.sin(v.y * 8 + seed * 2) + 0.018 * Math.sin(v.z * 13 + seed * 3)); };
  const sx = 1, sy = 0.58 + 0.34 * hash(seed, 1, 4), sz = 0.62 + 0.34 * hash(seed, 2, 4), normals = new Float32Array(p.count * 3), a = new THREE.Vector3(), b = new THREE.Vector3(), o = new THREE.Vector3(), t = new THREE.Vector3(), u = new THREE.Vector3(), w = new THREE.Vector3();
  const place = (v: THREE.Vector3, out: THREE.Vector3) => out.copy(v).multiplyScalar(reach(v)).multiply(t.set(sx, sy, sz));
  for (let i = 0; i < p.count; i++) {
    d.fromBufferAttribute(p, i).normalize(); place(d, o); p.setXYZ(i, o.x, o.y, o.z);
    u.set(Math.abs(d.y) < 0.9 ? 0 : 1, Math.abs(d.y) < 0.9 ? 1 : 0, 0).cross(d).normalize(); w.crossVectors(d, u); // the shape's own normal, so faces are flat and edges turn
    place(a.copy(d).addScaledVector(u, 0.02).normalize(), a); place(b.copy(d).addScaledVector(w, 0.02).normalize(), b); a.sub(o); b.sub(o); a.cross(b).normalize().toArray(normals, i * 3);
  }
  ball.setAttribute('normal', new THREE.BufferAttribute(normals, 3)); ball.deleteAttribute('uv'); ball.computeBoundingSphere(); return ball;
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

function stoneMaterial(reach: number): THREE.MeshStandardMaterial {
  const m = new THREE.MeshStandardMaterial({ roughness: 0.88, metalness: 0 }); m.name = 'look ground stone';
  m.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, shared);
    shader.vertexShader = shader.vertexShader.replace('#include <common>', '#include <common>\nvarying vec3 vStoneOwn; varying vec2 vStoneKind;')
      .replace('#include <begin_vertex>', `#include <begin_vertex>\n{ vec3 o = ( modelMatrix * instanceMatrix * vec4( 0.0, 0.0, 0.0, 1.0 ) ).xyz; float s = 1.0 - smoothstep( ${(reach * 0.72).toFixed(2)}, ${reach.toFixed(2)}, distance( cameraPosition, o ) ); transformed *= s; vStoneOwn = position; vStoneKind = fract( o.xz * 7.31 ); }`);
    shader.fragmentShader = shader.fragmentShader.replace('#include <common>', `#include <common>
varying vec3 vStoneOwn; varying vec2 vStoneKind; uniform vec3 uStoneDust;
float stoneHash( vec3 p ) { p = fract( p * 0.1031 ); p += dot( p, p.zyx + 31.32 ); return fract( ( p.x + p.y ) * p.z ); }
float stoneNoise( vec3 p ) { vec3 i = floor( p ), t = p - i; t = t * t * ( 3.0 - 2.0 * t ); vec2 e = vec2( 0.0, 1.0 );
  return mix( mix( mix( stoneHash( i ), stoneHash( i + e.yxx ), t.x ), mix( stoneHash( i + e.xyx ), stoneHash( i + e.yyx ), t.x ), t.y ), mix( mix( stoneHash( i + e.xxy ), stoneHash( i + e.yxy ), t.x ), mix( stoneHash( i + e.xyy ), stoneHash( i + e.yyy ), t.x ), t.y ), t.z ); }
/** How deep the stone's skin lies here: a grain, and on some stones the bubbles of lava. */
float stoneSkin( vec3 p ) { float pits = vStoneKind.x < 0.38 ? smoothstep( 0.60, 0.80, stoneNoise( p * 9.0 + 5.0 ) ) : 0.0; return 0.55 * stoneNoise( p * 4.0 ) + 0.30 * stoneNoise( p * 11.0 + 3.0 ) - 0.9 * pits; }`)
      .replace('#include <normal_fragment_maps>', `#include <normal_fragment_maps>
{
  vec3 p = vStoneOwn + vStoneKind.xyy * 13.0; float px = length( fwidth( vStoneOwn ) ), near = smoothstep( 0.30, 0.06, px ), skin = stoneSkin( p );
  vec3 sx = dFdx( - vViewPosition ), sy = dFdy( - vViewPosition ), r1 = cross( sy, normal ), r2 = cross( normal, sx ); float det = dot( sx, r1 ), size = length( sx ) / max( 1e-5, length( dFdx( vStoneOwn ) ) );
  vec2 dh = vec2( dFdx( skin ), dFdy( skin ) ) * 0.075 * size * near; vec3 grad = sign( det ) * ( dh.x * r1 + dh.y * r2 );
  normal = normalize( abs( det ) * normal - grad );
  // dark stone with a tone of its own; fine dust lies on what faces up, and rises from the ground
  float up = inverseTransformDirection( normal, viewMatrix ).y, dusty = smoothstep( 0.42, 0.95, up + ( stoneNoise( p * 5.0 ) - 0.5 ) * 0.7 ) * ( 0.35 + 0.6 * vStoneKind.y );
  dusty = max( dusty, 0.55 * smoothstep( 0.10, -0.30, vStoneOwn.y ) );
  diffuseColor.rgb *= mix( 1.0, 0.72 + 0.55 * clamp( skin + 0.1, 0.0, 1.0 ), near ); diffuseColor.rgb = mix( diffuseColor.rgb, uStoneDust, dusty * 0.8 );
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

type Laid = { spec: StoneClass; meshes: THREE.InstancedMesh[]; shade: THREE.InstancedMesh | null; stone: THREE.InstancedBufferAttribute | null; tails: THREE.InstancedMesh | null };
export class GroundStones {
  readonly group = new THREE.Group();
  private readonly laid: Laid[] = [];
  private at = new THREE.Vector2(Infinity, Infinity);
  private made = '';
  /** `sand`: what the ground wears, for the tails. */
  constructor(sand: THREE.Material) {
    this.group.name = 'look ground stones'; this.group.userData.cameraTransparent = true;
    CLASSES.forEach((spec, k) => {
      const wear = stoneMaterial(spec.reach), meshes = Array.from({ length: spec.shapes }, (_, s) => { const m = new THREE.InstancedMesh(stoneGeometry(k * 10 + s + 1, spec.detail), wear, CAP / spec.shapes); m.setColorAt(0, new THREE.Color(1, 1, 1)); m.count = 0; quiet(m, `look ground stones ${k}.${s}`); this.group.add(m); return m; });
      let shade: THREE.InstancedMesh | null = null, stone: THREE.InstancedBufferAttribute | null = null;
      if (spec.shade) { const plane = new THREE.PlaneGeometry(2, 1).rotateX(-Math.PI / 2); plane.attributes.position.needsUpdate = true; stone = new THREE.InstancedBufferAttribute(new Float32Array(CAP * 2), 2); plane.setAttribute('stone', stone); shade = new THREE.InstancedMesh(plane, shadeMaterial(spec.reach), CAP); shade.count = 0; quiet(shade, `look ground shade ${k}`); this.group.add(shade); }
      const tails = spec.tail ? new THREE.InstancedMesh(tailGeometry(), sand, CAP) : null; if (tails) { tails.count = 0; quiet(tails, `look ground tails ${k}`); this.group.add(tails); }
      this.laid.push({ spec, meshes, shade, stone, tails });
    });
  }
  /** `sun`: towards it; `share`: how much of the light on level ground is the sun's, 0 to 1. */
  light(sun: THREE.Vector3, share: number, dust: THREE.Color) { shared.uStoneDust.value.copy(dust); const flat = Math.hypot(sun.x, sun.z) || 1; shared.uStoneSun.value.set(sun.x / flat, sun.z / flat, Math.min(9, flat / Math.max(0.05, sun.y)), share); }
  /** Lay them again when the camera has gone on, or the map or the amount is another one. */
  update(map: GroundMap, eye: THREE.Vector3, amount: number, palette: readonly THREE.Color[], wind: number) {
    if (!map.ready) return;
    const key = `${map.version}|${amount}|${wind}`; if (key === this.made && Math.hypot(eye.x - this.at.x, eye.z - this.at.y) < 1.5) return;
    this.made = key; this.at.set(eye.x, eye.z);
    const m = new THREE.Matrix4(), q = new THREE.Quaternion(), turn = new THREE.Quaternion(), turnTo = new THREE.Quaternion(), up = new THREE.Vector3(0, 1, 0), n = new THREE.Vector3(), p = new THREE.Vector3(), s = new THREE.Vector3(), c = new THREE.Color(), one = new THREE.Vector3(1, 1, 1), axis = new THREE.Vector3(), lee = new THREE.Quaternion().setFromAxisAngle(up, -wind), long = new THREE.Vector3();
    this.laid.forEach(({ spec, meshes, shade, stone, tails }, k) => {
      const counts = meshes.map(() => 0), most = meshes[0].instanceMatrix.count, high = Math.max(0, eye.y - (map.height(eye.x, eye.z) ?? map.region!.base)), flat = Math.sqrt(Math.max(0, spec.reach ** 2 - high * high)); let shades = 0, tailed = 0;
      const each = Math.max(1, Math.round(spec.dense * amount * spec.cell * spec.cell)), i0 = Math.floor((eye.x - flat) / spec.cell), i1 = Math.floor((eye.x + flat) / spec.cell), j0 = Math.floor((eye.z - flat) / spec.cell), j1 = Math.floor((eye.z + flat) / spec.cell);
      if (amount > 0 && flat > 0) for (let j = j0; j <= j1; j++) for (let i = i0; i <= i1; i++) for (let e = 0; e < each; e++) {
        const seed = k * 1000 + e * 11, x = (i + hash(i, j, seed)) * spec.cell, z = (j + hash(i, j, seed + 1)) * spec.cell; if (Math.hypot(x - eye.x, z - eye.z) > flat) continue;
        const contact = map.mark(x, z, 0); if (contact > 0.45) continue;
        if (hash(i, j, seed + 2) > thickness(x, z, map.mark(x, z, 1)) * (1 - 0.5 * map.mark(x, z, 2)) * (1 - 0.88 * map.mark(x, z, 3))) continue;
        const y = map.height(x, z); if (y === null) continue;
        const dx = (map.height(x + 0.4, z) ?? y) - (map.height(x - 0.4, z) ?? y), dz = (map.height(x, z + 0.4) ?? y) - (map.height(x, z - 0.4) ?? y); n.set(-dx, 0.8, -dz).normalize(); if (n.y < 0.75) continue;
        const shape = Math.floor(hash(i, j, seed + 3) * meshes.length), mesh = meshes[shape]; if (counts[shape] >= most) continue;
        const size = spec.least + (spec.most - spec.least) * hash(i, j, seed + 4) ** 3, sunk = 0.06 + 0.4 * hash(i, j, seed + 5);
        q.setFromUnitVectors(up, n); axis.set(hash(i, j, seed + 6) - 0.5, 0, hash(i, j, seed + 7) - 0.5).normalize(); turn.setFromAxisAngle(up, hash(i, j, seed + 8) * 6.2832);
        p.set(x, y, z);
        if (shade && stone && shades < CAP) { m.compose(p, q, one); shade.setMatrixAt(shades, m); stone.setXY(shades++, size * 0.86, size * (0.66 - sunk * 0.7)); }
        if (tails && tailed < CAP) { tails.setMatrixAt(tailed++, m.compose(p, turnTo.copy(q).multiply(lee), long.set(size * (3.2 + 3.5 * hash(i, j, seed + 13)), size * (0.34 - 0.3 * sunk), size * 0.62))); }
        q.multiply(turn).multiply(turn.setFromAxisAngle(axis, (hash(i, j, seed + 9) - 0.5) * 0.7));
        p.addScaledVector(n, size * (0.42 - sunk)); s.setScalar(size); m.compose(p, q, s); mesh.setMatrixAt(counts[shape], m);
        const pick = hash(i, j, seed + 10), v = hash(i, j, seed + 12); // stones broken off the rock around, each a little its own
        if (palette.length) c.copy(palette[Math.min(palette.length - 1, Math.floor(pick ** 1.6 * palette.length))]); else map.tint(x, z, c).multiplyScalar(0.5);
        c.multiplyScalar(0.72 + 0.6 * v);
        mesh.setColorAt(counts[shape]++, c);
      }
      meshes.forEach((mesh, a) => { mesh.count = counts[a]; mesh.visible = counts[a] > 0; mesh.instanceMatrix.needsUpdate = true; if (mesh.instanceColor) mesh.instanceColor.needsUpdate = true; });
      if (tails) { tails.count = tailed; tails.visible = tailed > 0; tails.instanceMatrix.needsUpdate = true; }
      if (shade && stone) { shade.count = shades; shade.visible = shades > 0; shade.instanceMatrix.needsUpdate = stone.needsUpdate = true; }
    });
  }
  get count() { return this.laid.reduce((n, l) => n + l.meshes.reduce((a, m) => a + m.count, 0), 0); }
  dispose() { this.group.removeFromParent(); for (const { meshes, shade, tails } of this.laid) { if (tails) { tails.geometry.dispose(); tails.dispose(); } for (const m of [...meshes, ...(shade ? [shade] : [])]) { m.geometry.dispose(); (m.material as THREE.Material).dispose(); m.dispose(); } } }
}

/** Height of the sand gathered at a place, as a share of the most there is. */
export const gathered = (mark: number) => smooth(0.08, 0.85, mark);
/** The gathered sand as a mesh over the map's own squares, where it is at least a finger high. It sinks into the ground at
 *  its foot, and wears the ground's own look, so no border shows. */
export function driftGeometry(map: GroundMap, most: number): THREE.BufferGeometry | null {
  const r = map.region; if (!r || !map.ready || !(most > 0)) return null;
  const n = map.side, step = r.size / n, least = 0.012, sink = 0.016, ids = new Map<number, number>(), pos: number[] = [], index: number[] = [];
  const x = (i: number) => r.x + ((i + 0.5) / n - 0.5) * r.size, z = (j: number) => r.z + ((j + 0.5) / n - 0.5) * r.size;
  const high = new Float32Array(n * n);
  for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) { const g = map.mark(x(i), z(j), 1); if (g >= 0.08) high[j * n + i] = most * gathered(g) * (0.72 + 0.56 * noise(x(i) / 1.9, z(j) / 1.9, 9)); }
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
