// #9942: grit, pebbles and small stones near the camera, half sunk in the ground, each with its shade on the sand; and the
// sand that has gathered against walls and trunks as real shape. Where they lie depends on the place alone, so a stone is
// where it was when somebody comes back.
import * as THREE from 'three';
import type { GroundMap } from './map.ts';
import { lumpGeometry } from './rock.ts';
import { GROUND_TINT, groundUniforms } from './surface.ts';

export type StoneClass = { /** With a tail of sand in its lee. */ tail: boolean; /** Metres: smallest and largest half length. */ least: number; most: number; /** Drawn within this many metres. */ reach: number; /** A square metre holds this many where they lie thickest. */ dense: number; cell: number; shapes: number; /** Chips broken off a shape's corners. */ detail: number; /** Near ones are drawn as a rock is, with worn edges and a broken skin. */ worn?: true; shade: boolean };
export const CLASSES: readonly StoneClass[] = [
  { least: 0.005, most: 0.016, reach: 8, dense: 42, cell: 0.5, shapes: 1, detail: 0, shade: false, tail: false },
  { least: 0.015, most: 0.040, reach: 18, dense: 12, cell: 1, shapes: 3, detail: 2, shade: true, tail: false },
  { least: 0.035, most: 0.075, reach: 38, dense: 3.8, cell: 3, shapes: 5, detail: 4, worn: true, shade: true, tail: false },
  // as large as a foot steps over: what is larger is the world's to place, or a body would walk through it
  { least: 0.075, most: 0.15, reach: 78, dense: 0.80, cell: 5, shapes: 6, detail: 7, worn: true, shade: true, tail: true },
];
/** The highest a stone stands out of the ground, metres. */
export const STEP = 0.15;
/** The most a class ever draws; and beyond how many times its size a stone's worn edges are left out. */
export const CAP = 6000;
const PLAIN = 80;
/** The same for those drawn as rocks, and the share of a class's reach after which it is laid again. */
const WORN = 45, AGAIN = 0.1;
/** Beyond how many metres a stone of a class is drawn in its plainer shape. */
export const plainBeyond = (c: StoneClass) => c.worn ? WORN * c.most + AGAIN * c.reach : PLAIN * c.most;
const shapeOf = (c: StoneClass, seed: number, plain: boolean) => c.worn ? lumpGeometry(seed, plain ? 4 : 12, plain) : stoneGeometry(seed, c.detail, false, plain);

export function hash(i: number, j: number, s: number): number {
  let h = (Math.imul(i, 374761393) + Math.imul(j, 668265263) + Math.imul(s, 1442695041)) | 0; h = Math.imul(h ^ (h >>> 13), 1274126177); h ^= h >>> 16; h = Math.imul(h, 2246822519); h ^= h >>> 13;
  return (h >>> 0) / 4294967296;
}
export const smooth = (a: number, b: number, v: number) => { const t = Math.max(0, Math.min(1, (v - a) / (b - a))); return t * t * (3 - 2 * t); };
export function noise(x: number, z: number, s: number) { const i = Math.floor(x), j = Math.floor(z), u = smooth(0, 1, x - i), v = smooth(0, 1, z - j); return (hash(i, j, s) * (1 - u) + hash(i + 1, j, s) * u) * (1 - v) + (hash(i, j + 1, s) * (1 - u) + hash(i + 1, j + 1, s) * u) * v; }
/** How thick stones lie here, 0 to 1: in loose fields with bare places between, and thicker near what stands there. */
export function thickness(x: number, z: number, near: number, gather = 0.5): number {
  const wide = noise(x / 23, z / 23, 5) * 0.55 + noise(x / 5.1, z / 5.1, 6) * 0.45;
  return Math.min(1, 0.05 + smooth(0.46, 0.74, wide) ** 1.4 + smooth(0.12, 0.6, near) * gather);
}

/** A stone: a block broken along flat planes, its edges a little worn. About one unit in half length. Its faces are few and
 *  really flat; between two of them runs a narrow strip whose light turns from the one to the other.
 *  `plain`: without the worn edges, for where they cannot be seen.
 *  `chips`: small breaks at its corners. `flat`: a slab, split along its bed: level top and bottom, broken sides. */
export function stoneGeometry(seed: number, chips: number, flat = false, plain = false): THREE.BufferGeometry {
  const cuts: { n: THREE.Vector3; at: number }[] = [], r = (k: number, s: number) => hash(k, seed, s), add = (x: number, y: number, z: number, at: number) => cuts.push({ n: new THREE.Vector3(x, y, z).normalize(), at });
  if (flat) { add((r(1, 1) - 0.5) * 0.22, 1, (r(1, 2) - 0.5) * 0.22, 0.42 + 0.1 * r(1, 3)); add(0, -1, 0, 0.5); const sides = 7 + Math.floor(r(1, 4) * 4); for (let k = 0; k < sides; k++) { const a = (k + 0.95 * r(k, 5)) / sides * Math.PI * 2; add(Math.cos(a), 0.05 + 0.6 * (r(k, 6) - 0.4), Math.sin(a), 0.52 + 0.46 * r(k, 7)); } }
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

export const quiet = (mesh: THREE.Mesh, name: string) => { mesh.name = name; mesh.frustumCulled = false; mesh.castShadow = false; mesh.receiveShadow = true; mesh.raycast = () => {}; mesh.userData.cameraTransparent = true; mesh.userData.lookGround = true; };
/** The heights in uGroundColour are over this. */
export const landBase = { value: 0 };
const shared = { uStoneSun: { value: new THREE.Vector4(1, 0, 1, 1) }, uStoneDust: { value: new THREE.Color(1, 1, 1) } };

/** The first field of a class comes up out of the ground from the eye outwards, each stone at a moment of its own and all of them equally
 *  long: a front goes on by the same share of its way in every moment, and a stone grows while it passes. Metres it begins at, seconds
 *  in which it gets 2.7 times as far, how many times a stone's own distance it is on when that stone is whole; and a frame counts for no more than so long. */
const FRONT = 1.5, OVER = 0.33, WIDE = 2.2, STEADY = 0.1, ALL = 1e6;
/** Metres the tails of sand lie below their place at first, and seconds until they are up. */
const SUNK = 0.05, UP = 1.2;
/** How far the front is after so many seconds; ALL: past every stone of such a reach. */
export const front = (seconds: number, reach: number) => { const at = FRONT * Math.exp(seconds / OVER); return at > reach * 1.3 * WIDE ? ALL : at; };
const COME = `uniform float uStoneCome;
float stoneCome( vec3 o ) { float d = max( 0.5, distance( cameraPosition, o ) ) * ( 0.7 + 0.6 * fract( sin( dot( floor( o.xz * 50.0 ), vec2( 12.9898, 78.233 ) ) ) * 43758.5453 ) ); return smoothstep( d, d * ${WIDE.toFixed(1)}, uStoneCome ); }`;
function growing<M extends THREE.Material>(m: M, come: THREE.IUniform<number>): M {
  const own = m.onBeforeCompile;
  m.onBeforeCompile = (shader, renderer) => { own.call(m, shader, renderer); shader.uniforms.uStoneCome = come; shader.vertexShader = shader.vertexShader.replace('#include <common>', `#include <common>\n${COME}`).replace(/(\* s|transformed \*= s);/, '$1 * stoneCome( o );'); };
  return m;
}

/** Rock: a skin, dust on what faces up. `reach`: gone at this many metres; 0: a shape that brings its own `stoneOwn` and `stoneKind`.
 *  `near`: copies within `eye.w` metres of `eye` are drawn by the finer of two such materials, the others by the coarser. */
export function stoneMaterial(reach: number, near?: { eye: { value: THREE.Vector4 }; fine: boolean }): THREE.MeshStandardMaterial {
  const m = new THREE.MeshStandardMaterial({ roughness: 0.88, metalness: 0 }); m.name = 'look ground stone';
  m.onBeforeCompile = (shader) => {
    const { uGroundColour, uGroundField, uGroundRegion, uGroundOwn } = groundUniforms; Object.assign(shader.uniforms, shared, { uGroundColour, uGroundField, uGroundRegion, uGroundOwn, uGroundBase: landBase }, near ? { uStoneNear: near.eye } : {});
    shader.vertexShader = shader.vertexShader.replace('#include <common>', `#include <common>\n${near ? 'uniform vec4 uStoneNear;' : ''}varying vec3 vStoneOwn; varying vec2 vStoneKind, vStoneAt;${reach ? '' : ' varying vec3 vStoneHigh; attribute vec3 stoneOwn; attribute vec4 stoneKind;'}`);
    if (!reach) shader.vertexShader = shader.vertexShader.replace('#include <begin_vertex>', `#include <begin_vertex>
vStoneOwn = stoneOwn; vStoneKind = stoneKind.xy; vStoneHigh = vec3( stoneKind.zw, 0.0 );
#ifdef USE_INSTANCING
vStoneHigh.z = 1.0; // one of a field of them: it lies in the open
vStoneAt = ( modelMatrix * instanceMatrix * vec4( position, 1.0 ) ).xz;
vStoneKind = fract( vStoneKind + instanceMatrix[ 3 ].xz * 7.31 );
${near ? `if ( distance( uStoneNear.xyz, ( modelMatrix * vec4( instanceMatrix[ 3 ].xyz, 1.0 ) ).xyz ) ${near.fine ? '>=' : '<'} uStoneNear.w ) transformed *= 0.0;` : ''}
#else
vStoneAt = ( modelMatrix * vec4( position, 1.0 ) ).xz;
#endif`)
      .replace('#include <color_vertex>', '#include <color_vertex>\nvColor.rgb = color.rgb;'); // of this stone, not of the drawing it stands for
    else shader.vertexShader = shader.vertexShader.replace('#include <begin_vertex>', `#include <begin_vertex>\n{ vec3 o = ( modelMatrix * instanceMatrix * vec4( 0.0, 0.0, 0.0, 1.0 ) ).xyz; float s = 1.0 - smoothstep( ${(reach * 0.72).toFixed(2)}, ${reach.toFixed(2)}, distance( cameraPosition, o ) ); transformed *= s; vStoneAt = o.xz; vStoneOwn = position; vStoneKind = fract( o.xz * 7.31 ); }`);
    shader.fragmentShader = shader.fragmentShader.replace('#include <common>', `#include <common>
varying vec3 vStoneOwn; varying vec2 vStoneKind, vStoneAt;${reach ? '' : ' varying vec3 vStoneHigh;'} uniform vec3 uStoneDust;
uniform sampler2D uGroundColour, uGroundField; uniform vec4 uGroundRegion, uGroundOwn; uniform float uGroundBase;
${GROUND_TINT}
/** The dust here is that of the ground here: red on what lies in red soil, tan out in the open; and how high the ground lies. */
float stoneLand = -30000.0, stoneCrack = 0.0; // the land's height here; how deep in a crack
vec3 stoneDust() {
  vec2 at = ( vStoneAt - uGroundRegion.xy ) * uGroundRegion.z + 0.5; vec4 own = texture2D( uGroundColour, at ); float tended = texture2D( uGroundField, at ).a;
  if ( uGroundRegion.w <= 0.0 || max( abs( at.x - 0.5 ), abs( at.y - 0.5 ) ) > 0.5 || own.a < -20000.0 ) return uStoneDust; stoneLand = own.a + uGroundBase;
  return mix( uStoneDust, groundTint( uStoneDust, own.rgb, mix( uGroundOwn.x, uGroundOwn.y, tended ) ), uGroundRegion.w ); // it comes in with the ground
}
// noise on a turned lattice: its squares lie with no edge of the stone and no line of the screen
const mat3 STONE_TURN = mat3( 0.36, 0.48, -0.80, -0.80, 0.60, 0.00, 0.48, 0.64, 0.60 );
float stoneHash( vec3 p ) { p = fract( p * 0.1031 ); p += dot( p, p.zyx + 31.32 ); return fract( ( p.x + p.y ) * p.z ); }
/** Noise, and how it rises along x, y and z. Differences between neighbouring points of the screen come in blocks of 2 by 2, which show as squares. */
vec4 stoneNoise( vec3 p ) { vec3 i = floor( p ), t = p - i, d = 6.0 * t * ( 1.0 - t ); t = t * t * ( 3.0 - 2.0 * t ); vec2 e = vec2( 0.0, 1.0 );
  float a = stoneHash( i ), b = stoneHash( i + e.yxx ), c = stoneHash( i + e.xyx ), f = stoneHash( i + e.yyx ), g = stoneHash( i + e.xxy ), h = stoneHash( i + e.yxy ), k = stoneHash( i + e.xyy ), l = stoneHash( i + e.yyy );
  float x0 = mix( a, b, t.x ), x1 = mix( c, f, t.x ), x2 = mix( g, h, t.x ), x3 = mix( k, l, t.x ), y0 = mix( x0, x1, t.y ), y1 = mix( x2, x3, t.y );
  return vec4( mix( y0, y1, t.z ), d * vec3( mix( mix( b - a, f - c, t.y ), mix( h - g, l - k, t.y ), t.z ), mix( x1 - x0, x3 - x2, t.z ), y1 - y0 ) ); }
vec4 stoneAt( vec3 p, vec3 by, float off ) { vec4 n = stoneNoise( STONE_TURN * ( p * by ) + off ); n.yzw = ( n.yzw * STONE_TURN ) * by; return n; }
/** How deep the stone's skin lies here, and its slope: a grain of a centimetre at most, on a few stones the bubbles of lava, and on
 *  what lies as rock the hollows and beds of its break. Each goes before it is smaller than two points of the screen. */
vec4 stoneSkin( vec3 p, float px ) {${reach ? `
  vec4 skin = 0.55 * stoneAt( p, vec3( 4.0 ), 0.0 ) + 0.22 * smoothstep( 0.050, 0.018, px ) * stoneAt( p, vec3( 11.0 ), 3.0 );
  if ( vStoneKind.x < 0.22 ) { vec4 n = stoneAt( p, vec3( 9.0 ), 5.0 ); float t = clamp( ( n.x - 0.62 ) / 0.30, 0.0, 1.0 ); skin -= 0.45 * smoothstep( 0.050, 0.018, px ) * vec4( t * t * ( 3.0 - 2.0 * t ), 6.0 * t * ( 1.0 - t ) / 0.30 * n.yzw ); }` : `
  // the skin of a break: lumps some 8 cm apart, coarse grain, two cracks, then grit; each ends where the
  // picture could no longer show it
  vec4 skin = vec4( 0.30, 0.0, 0.0, 0.0 ); float torn = 0.35 + 0.65 * smoothstep( 0.35, 0.65, stoneNoise( STONE_TURN * p * 0.45 + 17.0 ).x );
  float show = smoothstep( 0.45, 0.20, px * 2.1 ); vec3 bent = p; if ( show > 0.0 ) { vec4 n = stoneAt( p, vec3( 2.1 ), 0.0 ); bent += 0.02 * n.yzw; skin += 0.46 * show * torn * ( n - vec4( 0.5, 0.0, 0.0, 0.0 ) ); }
  show = smoothstep( 0.45, 0.20, px * 5.3 ); float rough = smoothstep( 0.40, 0.62, stoneNoise( STONE_TURN * p * 0.7 + 61.0 ).x ); if ( show > 0.0 ) skin += 0.34 * show * rough * ( stoneAt( bent, vec3( 5.3 ), 11.0 ) - vec4( 0.5, 0.0, 0.0, 0.0 ) ); // coarse in patches, fine between them
  // two cracks, each on a bent sheet through the stone, open here and closed there
  show = smoothstep( 0.16, 0.05, px ); if ( show > 0.0 ) for ( float k = 0.0; k < 2.0; k += 1.0 ) {
    float turn = 6.283 * vStoneKind.x + 1.9 * k; vec3 way = normalize( vec3( cos( turn ), 0.7 * k - 0.25, sin( turn ) ) ); vec4 n = stoneAt( p, vec3( 0.55 ), 41.0 + 9.0 * k ), f = stoneAt( p, vec3( 2.6 ), 45.0 );
    float off = dot( vStoneOwn, way ) + 1.7 * ( n.x - 0.5 ) + 0.22 * ( f.x - 0.5 ) - ( 1.2 * vStoneKind.y - 0.6 ), wide = 0.05 + 0.8 * px, c = max( 0.0, 1.0 - abs( off ) / wide ) * show * smoothstep( 0.42, 0.60, stoneNoise( p * 0.37 + 53.0 + 7.0 * k ).x );
    stoneCrack = max( stoneCrack, c ); skin.x -= 0.55 * c; skin.yzw += 0.45 * step( 0.001, c ) * sign( off ) * c / wide * 0.12 * ( way + 1.7 * n.yzw + 0.22 * f.yzw );
  }
  show = smoothstep( 0.45, 0.20, px * 11.0 ); if ( show > 0.0 ) skin += ( 0.17 - 0.09 * rough ) * show * ( stoneAt( p, vec3( 11.0 ), 3.0 ) - vec4( 0.5, 0.0, 0.0, 0.0 ) );
  if ( vStoneHigh.z > 0.5 ) skin += 0.35 * ( stoneAt( p, vec3( 4.0 ), 0.0 ) - vec4( 0.5, 0.0, 0.0, 0.0 ) ) + 0.9 * ( stoneAt( p, vec3( 0.75 ), 9.0 ) - vec4( 0.5, 0.0, 0.0, 0.0 ) ) + 0.8 * smoothstep( 0.16, 0.05, px ) * ( stoneAt( bent, vec3( 0.9, 5.0, 0.9 ), 7.0 ) - vec4( 0.5, 0.0, 0.0, 0.0 ) ); // in the open its beds are weathered out
  show = smoothstep( 0.45, 0.20, px * 24.0 ); if ( show > 0.0 ) skin += 0.09 * show * ( stoneAt( p, vec3( 24.0 ), 7.0 ) - vec4( 0.5, 0.0, 0.0, 0.0 ) );`}
  return skin; }`)
      .replace('#include <normal_fragment_maps>', `#include <normal_fragment_maps>
{
  vec3 p = vStoneOwn + vStoneKind.xyy * 13.0; float px = length( fwidth( vStoneOwn ) ), near = ${reach ? 'smoothstep( 0.13, 0.05, px )' : '1.0'}, face = inverseTransformDirection( normal, viewMatrix ).y; vec4 rise = stoneSkin( p, px ); float skin = rise.x;
  vec3 sx = dFdx( - vViewPosition ), sy = dFdy( - vViewPosition ), r1 = cross( sy, normal ), r2 = cross( normal, sx ); float det = dot( sx, r1 ), size = length( sx ) / max( 1e-5, length( dFdx( vStoneOwn ) ) );
  vec2 dh = vec2( dot( rise.yzw, dFdx( vStoneOwn ) ), dot( rise.yzw, dFdy( vStoneOwn ) ) ) * 0.075 * size * near; vec3 grad = sign( det ) * ( dh.x * r1 + dh.y * r2 );
  normal = normalize( abs( det ) * normal - grad );
  // dark stone with a tone of its own; fine dust lies on what faces up, and rises from the ground
  float up = mix( face, inverseTransformDirection( normal, viewMatrix ).y, ${reach ? '0.3' : '0.15'} );${reach ? `
  float dusty = smoothstep( 0.35, 0.90, up + ( stoneNoise( p * 2.3 ).x - 0.5 ) * 0.35 + ( stoneNoise( p * 9.0 ).x - 0.5 ) * 0.25 * near + 0.45 * ( 0.35 - skin ) ) * ( 0.62 + 0.38 * vStoneKind.y );
  dusty = max( dusty, 0.55 * smoothstep( 0.10, -0.30, vStoneOwn.y ) );` : `
  vec3 dust = stoneDust(); float high = stoneLand < -20000.0 ? vStoneHigh.x : mix( vStoneHigh.x, cameraPosition.y - ( vec4( vViewPosition, 0.0 ) * viewMatrix ).y - stoneLand, uGroundRegion.w ); // over the ground that lies here
  // dust lies where it can: on what faces up, in the cracks and creases, and blown against the foot. Its edge is ragged, as fine as the picture shows it
  float broad = stoneAt( p, vec3( 0.40 ), 21.0 ).x - 0.5, less = stoneAt( p, vec3( 1.3 ), 23.0 ).x - 0.5, low = 0.30 - skin;
  float torn = 0.5 * ( stoneNoise( p * 4.3 ).x - 0.5 ) * smoothstep( 0.45, 0.20, px * 4.3 ) + 0.5 * ( stoneNoise( p * 13.0 ).x - 0.5 ) * smoothstep( 0.45, 0.20, px * 13.0 ), much = 0.62 + 0.38 * vStoneKind.y, dusty;
  if ( vStoneHigh.z > 0.5 ) { // one of a field of them, out in the open: in soft passages too, and between its grains
    dusty = 0.6 * smoothstep( 0.18, 0.90, 0.9 * up + 0.60 * broad + ( 0.25 + 0.45 * smoothstep( 0.1, 0.6, up ) ) * less + 0.90 * low + 1.10 * vStoneHigh.y );
    dusty = much * max( dusty, smoothstep( 0.35, 0.90, up + ( stoneNoise( p * 5.0 ).x - 0.5 ) * 0.8 ) );
  } else {
    dusty = smoothstep( 0.58, 0.80, up + 0.20 * less + 0.3 * low + 0.7 * torn );
    dusty = max( dusty, 0.7 * smoothstep( 0.35, 0.80, stoneCrack + torn ) );
    dusty = much * max( dusty, 0.6 * smoothstep( 0.45, 0.80, vStoneHigh.y + torn ) * smoothstep( -0.35, 0.10, up ) );
  }
  float foot = 0.95 * ( 1.0 - smoothstep( 0.04, 0.40, high + 0.46 * broad + 0.26 * less - 0.16 * low + ( vStoneHigh.z > 0.5 ? 0.0 : 0.30 * torn ) ) ); // sand blown against it, thinning upwards, in tongues
  float field = vStoneHigh.z > 0.5 ? 1.0 : 0.4; // no stone has one colour; one seen from near is all but of one
  diffuseColor.rgb *= ( 1.0 + 0.45 * field * broad ) * mix( vec3( 1.0 ), vec3( 1.10, 0.97, 0.86 ), field * smoothstep( -0.1, 0.2, less + 0.6 * broad ) );
  diffuseColor.rgb *= clamp( 1.0 - 0.25 * max( 0.0, vStoneHigh.y ) - 0.40 * smoothstep( 0.55, 1.0, - vStoneHigh.y ) * ( 0.8 + 1.2 * less ), 0.5, 1.0 ); // worn edges are bare and dark`}
  diffuseColor.rgb *= mix( 1.0, ${reach ? '0.78 + 0.55 * clamp( skin + 0.1, 0.0, 1.0 )' : 'clamp( 0.92 + 1.25 * ( skin - 0.30 ), 0.35, 1.35 )'}, near ); ${reach ? 'diffuseColor.rgb = mix( diffuseColor.rgb, stoneDust(), dusty * 0.8 );' : 'diffuseColor.rgb = mix( diffuseColor.rgb, dust, max( dusty * 0.8, foot ) );'}${reach ? '' : `
  diffuseColor.rgb *= 1.0 - 0.28 * ( 1.0 - smoothstep( 0.05, 0.24, high + 0.16 * broad + 0.08 * less ) ); // where it stands little of the sky reaches it, as the ground before it`}
}`);
  };
  m.customProgramCacheKey = () => `look-ground-stone:${reach}:${near ? near.fine : ''}`; return m;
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

/** Only what is in use goes to the card. */
const send = (a: THREE.InstancedBufferAttribute, count: number) => { a.clearUpdateRanges(); a.addUpdateRange(0, count * a.itemSize); a.needsUpdate = true; };
type Laid = { spec: StoneClass; meshes: THREE.InstancedMesh[]; shade: THREE.InstancedMesh | null; stone: THREE.InstancedBufferAttribute | null; tails: THREE.InstancedMesh | null; /** How far its first stones have come up, metres, and how many seconds they have been at it (-1: none lie yet). */ come: { value: number }; since: number; /** Where the camera was when they were laid, and for which map. */ at: THREE.Vector2; made: string };
export class GroundStones {
  readonly group = new THREE.Group();
  private readonly laid: Laid[] = [];
  private work: Generator<void, void> | null = null; private near = 0.5;
  /** `sand`: what the ground wears, for the tails. */
  constructor(sand: THREE.Material) {
    this.group.name = 'look ground stones'; this.group.userData.cameraTransparent = true;
    CLASSES.forEach((spec, k) => {
      const come = { value: ALL }, wear = growing(stoneMaterial(spec.reach), come), meshes = Array.from({ length: spec.shapes * 2 }, (_, s) => { const m = new THREE.InstancedMesh(shapeOf(spec, k * 10 + s % spec.shapes + 1, s >= spec.shapes), wear, Math.ceil(CAP / spec.shapes)); m.setColorAt(0, new THREE.Color(1, 1, 1)); m.count = 0; quiet(m, `look ground stones ${k}.${s}`); this.group.add(m); return m; });
      let shade: THREE.InstancedMesh | null = null, stone: THREE.InstancedBufferAttribute | null = null;
      if (spec.shade) { const plane = new THREE.PlaneGeometry(2, 1).rotateX(-Math.PI / 2); plane.attributes.position.needsUpdate = true; stone = new THREE.InstancedBufferAttribute(new Float32Array(CAP * 2), 2); plane.setAttribute('stone', stone); shade = new THREE.InstancedMesh(plane, growing(shadeMaterial(spec.reach), come), CAP); shade.count = 0; quiet(shade, `look ground shade ${k}`); this.group.add(shade); }
      const tails = spec.tail ? new THREE.InstancedMesh(tailGeometry(), sand, CAP) : null; if (tails) { tails.count = 0; quiet(tails, `look ground tails ${k}`); this.group.add(tails); }
      this.laid.push({ spec, meshes, shade, stone, tails, come, since: -1, at: new THREE.Vector2(Infinity, Infinity), made: '' });
    });
  }
  /** `sun`: towards it; `share`: how much of the light on level ground is the sun's, 0 to 1. */
  light(sun: THREE.Vector3, share: number, dust: THREE.Color) { shared.uStoneDust.value.copy(dust); const flat = Math.hypot(sun.x, sun.z) || 1; shared.uStoneSun.value.set(sun.x / flat, sun.z / flat, Math.min(9, flat / Math.max(0.05, sun.y)), share); }
  /** Lay them again when the camera has gone on by a part of a class's reach, or the map or the amount is another one: one
   *  class at a time, and no longer in a frame than `until`. True: a class was finished, and another may be due. */
  update(map: GroundMap, eye: THREE.Vector3, amount: number, palette: readonly THREE.Color[], wind: number, until = Infinity, near = 0.5): boolean {
    if (!map.noted) return false; this.near = near;
    if (!this.work) {
      const key = `${map.edition}|${amount}|${wind}|${near}`, k = this.laid.findIndex((l) => (l.made !== key || Math.hypot(eye.x - l.at.x, eye.z - l.at.y) > l.spec.reach * AGAIN) && map.knows(eye.x, eye.z, l.spec.reach)); if (k < 0) return false;
      const due = this.laid[k]; due.made = key; due.at.set(eye.x, eye.z); this.work = this.lay(due, k, map, eye.clone(), amount, palette, wind);
    }
    do { if (this.work.next().done) { this.work = null; return true; } } while (performance.now() < until); return false;
  }
  /** Before anything else of a frame: what lies for the first time comes up a little further. `seconds`: since the last frame; `atOnce`: nobody sees it. */
  grow(seconds: number, atOnce: boolean) {
    for (const l of this.laid) {
      if (l.since < 0 || l.come.value === ALL) continue;
      l.since += Math.min(STEADY, seconds); l.come.value = atOnce ? ALL : front(l.since, l.spec.reach);
      if (l.tails) l.tails.position.y = l.come.value === ALL ? 0 : -SUNK * (1 - smooth(0, UP, l.since));
    }
  }
  /** Do all classes lie? */
  get laidOut() { return !this.work && this.laid.every((l) => l.since >= 0); }
  /** Works out where they lie, then hands all of a class over in one go, so that no half-laid field is seen. */
  private *lay(due: Laid, k: number, map: GroundMap, eye: THREE.Vector3, amount: number, palette: readonly THREE.Color[], wind: number): Generator<void, void> {
    const m = new THREE.Matrix4(), q = new THREE.Quaternion(), turn = new THREE.Quaternion(), turnTo = new THREE.Quaternion(), up = new THREE.Vector3(0, 1, 0), n = new THREE.Vector3(), p = new THREE.Vector3(), s = new THREE.Vector3(), c = new THREE.Color(), one = new THREE.Vector3(1, 1, 1), axis = new THREE.Vector3(), lee = new THREE.Quaternion().setFromAxisAngle(up, -wind), long = new THREE.Vector3();
      const { spec, meshes, shade, stone, tails } = due, counts = meshes.map(() => 0), most = meshes[0].instanceMatrix.count, high = Math.max(0, eye.y - (map.height(eye.x, eye.z) ?? map.noted!.base)), flat = Math.sqrt(Math.max(0, spec.reach ** 2 - high * high)); let shades = 0, tailed = 0;
      const each = Math.max(1, Math.round(spec.dense * amount * spec.cell * spec.cell)), i0 = Math.floor((eye.x - flat) / spec.cell), i1 = Math.floor((eye.x + flat) / spec.cell), j0 = Math.floor((eye.z - flat) / spec.cell), j1 = Math.floor((eye.z + flat) / spec.cell);
      const lie: number[] = [], stone_: number[][] = meshes.map(() => []), tint: number[][] = meshes.map(() => []), shadeAt: number[] = [], tailAt: number[] = [], sizes: number[] = []; // place, cell and number of each
      if (amount > 0 && flat > 0) for (let j = j0; j <= j1; j++, yield) for (let i = i0; i <= i1; i++) for (let e = 0; e < each; e++) {
        const seed = k * 1000 + e * 11, x = (i + hash(i, j, seed)) * spec.cell, z = (j + hash(i, j, seed + 1)) * spec.cell; if (Math.hypot(x - eye.x, z - eye.z) > flat) continue;
        const contact = map.mark(x, z, 0); if (contact > 0.45) continue;
        if (hash(i, j, seed + 2) > thickness(x, z, map.mark(x, z, 1), this.near) * (1 - 0.5 * map.mark(x, z, 2)) * (1 - 0.8 * map.mark(x, z, 3))) continue;
        lie.push(x, z, i, j, e);
      }
      const room = 0.8 * CAP * 5 / Math.max(1, lie.length); // too many: fewer everywhere, not none on one side
      for (let a = 0; a < lie.length; a += 5) {
        if (a % 160 === 0) yield; const x = lie[a], z = lie[a + 1], i = lie[a + 2], j = lie[a + 3], e = lie[a + 4], seed = k * 1000 + e * 11; if (room < 1 && hash(i, j, seed + 14) > room) continue;
        const y = map.height(x, z); if (y === null) continue;
        const dx = (map.height(x + 0.4, z) ?? y) - (map.height(x - 0.4, z) ?? y), dz = (map.height(x, z + 0.4) ?? y) - (map.height(x, z - 0.4) ?? y); n.set(-dx, 0.8, -dz).normalize(); if (n.y < 0.75) continue;
        const shape = Math.floor(hash(i, j, seed + 3) * spec.shapes) + (Math.hypot(x - eye.x, y - eye.y, z - eye.z) > plainBeyond(spec) ? spec.shapes : 0), own = counts[shape]; if (own >= most) continue;
        const size = spec.least + (spec.most - spec.least) * hash(i, j, seed + 4) ** 3, sunk = Math.max(0.06 + 0.4 * hash(i, j, seed + 5), 1.3 - STEP / size);
        q.setFromUnitVectors(up, n); axis.set(hash(i, j, seed + 6) - 0.5, 0, hash(i, j, seed + 7) - 0.5).normalize(); turn.setFromAxisAngle(up, hash(i, j, seed + 8) * 6.2832);
        p.set(x, y, z);
        if (shade && stone && shades < CAP) { shades++; shadeAt.push(...m.compose(p, q, one).elements); sizes.push(size * 0.86, size * (0.66 - sunk * 0.7)); }
        if (tails && tailed < CAP) { tailed++; tailAt.push(...m.compose(p, turnTo.copy(q).multiply(lee), long.set(size * (1.7 + 1.5 * hash(i, j, seed + 13)), size * (0.22 - 0.2 * sunk), size * 0.8)).elements); }
        q.multiply(turn).multiply(turn.setFromAxisAngle(axis, (hash(i, j, seed + 9) - 0.5) * 0.7));
        p.addScaledVector(n, size * (0.42 - sunk)); s.setScalar(size); stone_[shape].push(...m.compose(p, q, s).elements);
        const pick = hash(i, j, seed + 10), v = hash(i, j, seed + 12); // stones broken off the rock around, each a little its own
        if (palette.length) c.copy(palette[Math.min(palette.length - 1, Math.floor(pick ** 1.6 * palette.length))]); else map.tint(x, z, c).multiplyScalar(0.5);
        c.multiplyScalar(0.8 + 0.7 * v);
        counts[shape]++; tint[shape].push(c.r, c.g, c.b);
      }
      meshes.forEach((mesh, a) => { mesh.instanceMatrix.array.set(stone_[a]); mesh.instanceColor!.array.set(tint[a]); mesh.count = counts[a]; mesh.visible = counts[a] > 0; send(mesh.instanceMatrix, counts[a]); send(mesh.instanceColor!, counts[a]); });
      if (due.since < 0) { due.since = 0; due.come.value = 0; }
      if (tails) { tails.instanceMatrix.array.set(tailAt); tails.count = tailed; tails.visible = tailed > 0; send(tails.instanceMatrix, tailed); }
      if (shade && stone) { shade.instanceMatrix.array.set(shadeAt); stone.array.set(sizes); shade.count = shades; shade.visible = shades > 0; send(shade.instanceMatrix, shades); send(stone, shades); }
  }
  get count() { return this.laid.reduce((n, l) => n + l.meshes.reduce((a, m) => a + m.count, 0), 0); }
  dispose() { this.work = null; this.group.removeFromParent(); for (const { meshes, shade, tails } of this.laid) { if (tails) { tails.geometry.dispose(); tails.dispose(); } for (const m of [...meshes, ...(shade ? [shade] : [])]) { m.geometry.dispose(); (m.material as THREE.Material).dispose(); m.dispose(); } } }
}
