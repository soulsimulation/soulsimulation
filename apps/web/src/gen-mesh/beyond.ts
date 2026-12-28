// #10677: how land and water that go on past the view's end are drawn. The view ends at about 2.1 km (atmosphere/sky-depth.ts),
// a horizon seen from 400 m up lies 76 km off. What stands here is drawn at its true place on the curved earth, but with a
// depth of its own just before the sky, so behind every real thing: first the ground, over it strips, roads and water in the
// order in which they are drawn, over those the mountains (scenery.mesh.ts, `panorama`). The materials are those of the same
// things nearby, under the same lights, so nothing shows where the one takes over from the other.
import * as THREE from 'three';
import { BEFORE_SKY, SKY_DEPTH } from '../atmosphere/sky-depth.ts';
import { NOISE_MAP } from '../atmosphere/chunks.ts';
import { GRADE_GLSL } from '../atmosphere/grade.ts';
import { AIR_CAP_M } from './water.ts';
import { browserQuality } from '../quality-tier.ts';

type V2 = [number, number];
/** How the earth falls away with the square of the distance, the air's bending of light included. */
export const FALLS = (1 - 0.13) / (2 * 6371000);
/** How far the land is drawn, m: past the horizon of an eye 6 km up. */
export const LAND_TO_M = 300_000;
/** The depth just before the sky, for the shaders that draw there. The panorama's plain and the mountains' foot stand at it, and before
 *  it, by `STACK`, first the land that goes on, then what lies on that and the ranges. None nearer to the sky: with a few steps of the
 *  depth buffer it shines through. In a long view it is counted from the sky, so that no land of the far ring stands behind.
 *
 *  A step of the depth buffer is 1.2e-7. Across a triangle a card is off by more than that: with 3e-7 between them the panorama's plain
 *  showed through the land in angular scraps, with 5e-7 in a few, from 7e-7 on in none (#10677, measured on one Apple card from 2, 300
 *  and 1,000 m); the rest is reserve for other cards. Ways, sea and ranges need no distance from each other: ways and sea write no
 *  depth, and the ranges are drawn after them. More than this does not fit: 4 km of land with nine ranges round it lie before the sky,
 *  and its last corner still has to show. */
export const FAR_DEPTH = /* glsl */`(uSkyDepth > 0.999995 ? uSkyDepth - ${BEFORE_SKY.toExponential()} : (projectionMatrix[2][2] * -farP * 0.88 + projectionMatrix[3][2]) / (farP * 0.88))`;
export const STACK = { ranges: -1.6e-6, over: -1.6e-6, ground: -1e-6, foot: 0 } as const;
/** The long haze of the world's panorama, for the land under it: metres of air that leave a third (0: none), its colour, and the
 *  light it is in. */
export const LONG_AIR = { uFarHaze: { value: new THREE.Color() }, uFarVis: { value: 0 }, uFarLight: { value: 1 } };
/** The sky low down as it is drawn just now (atmosphere/sky.ts): with distance the far land goes over into it, so that it ends in
 *  haze and not in a ruled line of another colour. `uFarReach`: metres after which most of it has; 0: no sky is drawn. */
export const FAR_SKY = { uFarSky: { value: new THREE.Color() }, uFarDusk: { value: new THREE.Vector4() }, uFarSun: { value: new THREE.Vector4(0, 1, 0, 0) }, uFarSunColor: { value: new THREE.Color() }, uFarReach: { value: 0 } };
/** Metres of air in a world that does not say how far one sees. */
const SEEN_M = 45_000;
type SkyNow = Record<'uHorizon' | 'uSunColor', { value: THREE.Color }> & Record<'uDusk' | 'uSun', { value: THREE.Vector4 }>;
export function readSky(scene: THREE.Object3D) {
  const sky = (scene.userData.skyNow as (() => SkyNow | null) | undefined)?.() ?? null; FAR_SKY.uFarReach.value = sky ? (LONG_AIR.uFarVis.value || SEEN_M) * 0.9 : 0; if (!sky) return;
  FAR_SKY.uFarSky.value.copy(sky.uHorizon.value); FAR_SKY.uFarDusk.value.copy(sky.uDusk.value); FAR_SKY.uFarSun.value.copy(sky.uSun.value); FAR_SKY.uFarSunColor.value.copy(sky.uSunColor.value);
}
/** `farSky(direction)`: its colour there; `farGone(metres)`: how much of what lies so far off has gone over into the end of the view,
 *  and `farEnd` that end's colour: the haze that the world states, as far as it lies before the sky there; the sky in a world that
 *  states none. So the ground under red walls ends in their dust, and no blue slit parts the two (#10677). */
export const FAR_SKY_GLSL = /* glsl */`uniform vec3 uFarSky, uFarSunColor;
uniform vec4 uFarDusk, uFarSun;
uniform float uFarReach;
vec3 farSky(vec3 d) {
  vec3 c = uFarSky; float side = max(dot(normalize(d.xz + 1e-5), normalize(uFarSun.xz + 1e-5)), 0.0);
  c += uFarDusk.rgb * uFarDusk.w * 0.887 * (0.2 + 0.8 * side * side);
  return c + uFarSunColor * pow(max(dot(normalize(vec3(d.x, 0.0, d.z) + 1e-5), uFarSun.xyz), 0.0), 24.0) * 0.12 * uFarSun.w;
}
float farGone(float metres) { return uFarReach > 0.0 ? 1.0 - exp(-pow(max(metres, 0.0) / uFarReach, 1.5)) : 0.0; }
vec3 farEnd(vec3 d, vec3 haze, float seen, float metres) { return mix(farSky(d), haze, seen > 0.0 ? 1.0 - exp(-max(metres, 0.0) / seen) : 0.0); }`;

/** A copy of `near` that is drawn beyond the view. `over`: laid over the ground there. */
export function beyond<M extends THREE.MeshStandardMaterial>(near: M, base: number, over: boolean): M {
  const m = near.clone(), own = near.onBeforeCompile, key = near.customProgramCacheKey();
  // see-through things are drawn after everything solid; this has to lie under the mountains, so it mixes among the solid ones
  if (near.transparent) { m.transparent = false; m.blending = THREE.CustomBlending; m.blendSrc = THREE.SrcAlphaFactor; m.blendDst = m.blendDstAlpha = THREE.OneMinusSrcAlphaFactor; m.blendSrcAlpha = THREE.OneFactor; }
  m.depthWrite = !over; m.polygonOffset = false; m.name = 'far land beyond';
  m.onBeforeCompile = (sh, renderer) => {
    own.call(m, sh, renderer);
    if (sh.uniforms.uAirCap) sh.uniforms.uAirCap = { value: AIR_CAP_M };   // a calm sea: the air greys this part as it does the one before it (water.ts), or a line lies between the two
    Object.assign(sh.uniforms, LONG_AIR, FAR_SKY, { uSkyDepth: SKY_DEPTH, uBase: { value: base } });
    sh.vertexShader = sh.vertexShader.replace('#include <common>', '#include <common>\nuniform float uSkyDepth, uBase;\nvarying float vPastView;\nvarying vec3 vFarTo;')
      .replace('#include <project_vertex>', /* glsl */`float farP = projectionMatrix[3][2] / (projectionMatrix[2][2] + 1.0), farAway = max(length(transformed.xz - cameraPosition.xz), 1.0), eyeUp = max(cameraPosition.y - uBase, 0.5), falls = farAway * farAway * ${FALLS.toExponential(5)};
  float slope = (transformed.y - uBase - falls - eyeUp) / farAway; if (falls > eyeUp) slope = max(slope, -2.0 * sqrt(eyeUp * ${FALLS.toExponential(5)})); // past the horizon: at its line
  transformed.y = cameraPosition.y + slope * farAway;
  #include <project_vertex>
  gl_Position = projectionMatrix[2][3] == 0.0 ? vec4(2.0, 2.0, 2.0, 1.0) : vec4(gl_Position.xy, (${FAR_DEPTH} + ${(over ? STACK.over : STACK.ground).toExponential()}) * gl_Position.w, gl_Position.w); // a map shows no horizon
  float viewReach = max(farP * 0.88, ${AIR_CAP_M}.0); vPastView = max(farAway - viewReach, 0.0); vFarTo = transformed - cameraPosition;`)
      .replace('#include <fog_vertex>', `#include <fog_vertex>\n#ifdef USE_FOG\nif (uSkyDepth < 0.999995) vFogDepth = min(vFogDepth, viewReach); // in a long view the air ends by itself (chunks.ts)\n#endif`);
    // the page's sky ends with its grade as everything in the fog does: so does the sky that comes in here
    const graded = THREE.ShaderChunk.fog_pars_fragment.includes('uEdenGradeA') ? GRADE_GLSL : '';
    sh.fragmentShader = sh.fragmentShader.replace('#include <common>', () => `#include <common>\nuniform vec3 uFarHaze;\nuniform float uFarVis, uFarLight;\nvarying float vPastView;\nvarying vec3 vFarTo;\n${FAR_SKY_GLSL}`)
      .replace('#include <opaque_fragment>', 'if (uFarVis > 0.0) outgoingLight = mix(outgoingLight, uFarHaze * uFarLight, min(1.0 - exp(-vPastView / uFarVis), 0.94));\n#include <opaque_fragment>')
      .replace('#include <fog_fragment>', () => `#include <fog_fragment>\n#ifdef USE_FOG\n  { vec4 land = gl_FragColor; gl_FragColor = linearToOutputTexel(vec4(farEnd(vFarTo, uFarHaze * uFarLight, uFarVis, vPastView), 1.0)); ${graded} gl_FragColor = vec4(mix(land.rgb, gl_FragColor.rgb, farGone(vPastView)), land.a); }\n#endif`);
  };
  m.customProgramCacheKey = () => `${key} beyond${over ? ' over' : ''}`;
  return m;
}
/** Whether the page draws land past its view's end. A phone doesn't: it gets no triangle, draw or texture read more than it had (#10677). */
export const landGoesOn = (): boolean => browserQuality().tier !== 'phone';
/** Puts a mesh of it there. `order`: the later, the more it lies over the others (all of them before the mountains and the sky). */
export function putBeyond(mesh: THREE.Mesh, order: number, name: string): THREE.Mesh {
  mesh.name = name; mesh.frustumCulled = false; mesh.renderOrder = 1e6 - 1.9 + order * 0.1; mesh.castShadow = mesh.receiveShadow = false; mesh.raycast = () => {}; mesh.userData.cameraTransparent = true;
  const own = mesh.onBeforeRender; mesh.onBeforeRender = function (this: THREE.Object3D, ...a) { own.apply(this, a); readSky(a[1]); };
  return mesh;
}

/** The part of a triangle that lies in another (both seen from above, in either order), as a polygon. */
function common(tri: readonly V2[], by: readonly V2[]): V2[] {
  const side = (a: V2, b: V2, p: V2) => (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]), turn = Math.sign(side(by[0], by[1], by[2]));
  let out = [...tri];
  for (let k = 0; k < 3 && out.length; k++) {
    const a = by[k], b = by[(k + 1) % 3], was = out; out = [];
    was.forEach((p, i) => {
      const q = was[(i + 1) % was.length], sp = side(a, b, p) * turn, sq = side(a, b, q) * turn;
      if (sp >= 0) out.push(p);
      if (sp >= 0 !== sq >= 0) { const t = sp / (sp - sq); out.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]); }
    });
  }
  return out;
}
/** A level surface with the outline `poly`, cut where a net of rings and spokes round the middle crosses it, from `from` to
 *  LAND_TO_M: so fine that it can follow the curve of the earth. */
export function levelBeyond(poly: readonly V2[], cx: number, cz: number, from: number, level: number): THREE.BufferGeometry {
  const SPOKES = 120, faces = THREE.ShapeUtils.triangulateShape(poly.map(([x, z]) => new THREE.Vector2(x, z)), []).map((f) => f.map((i) => poly[i])).map((t) => ({ t, x0: Math.min(...t.map((p) => p[0])), x1: Math.max(...t.map((p) => p[0])), z0: Math.min(...t.map((p) => p[1])), z1: Math.max(...t.map((p) => p[1])) }));
  const pos: number[] = [], at = (r: number, s: number): V2 => { const a = (s / SPOKES) * Math.PI * 2; return [cx + Math.cos(a) * r, cz + Math.sin(a) * r]; };
  for (let r = from; r < LAND_TO_M; r *= 1.25) for (let s = 0; s < SPOKES; s++) {
    const a = at(r, s), b = at(r * 1.25, s), c = at(r, s + 1), d = at(r * 1.25, s + 1);
    for (const tri of [[a, c, b], [b, c, d]]) {
      const x0 = Math.min(tri[0][0], tri[1][0], tri[2][0]), x1 = Math.max(tri[0][0], tri[1][0], tri[2][0]), z0 = Math.min(tri[0][1], tri[1][1], tri[2][1]), z1 = Math.max(tri[0][1], tri[1][1], tri[2][1]);
      for (const f of faces) {
        if (f.x0 > x1 || f.x1 < x0 || f.z0 > z1 || f.z1 < z0) continue;
        const p = common(tri, f.t); for (let i = 2; i < p.length; i++) pos.push(p[0][0], level, p[0][1], p[i - 1][0], level, p[i - 1][1], p[i][0], level, p[i][1]);
      }
    }
  }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); g.setAttribute('normal', new THREE.Float32BufferAttribute(pos.map((_, i) => (i % 3 === 1 ? 1 : 0)), 3));
  return g;
}

/** A path in the land as it goes on. What is given past `reach` from the middle was never seen: it is kept while it leads away,
 *  then the path runs straight on. `ends`: those straight runs, each from the last place kept outward, in ever longer steps. */
export function pathBeyond(path: readonly V2[], cx: number, cz: number, reach: number, to = 40_000): { path: V2[]; ends: V2[][] } {
  const away = (p: V2) => Math.hypot(p[0] - cx, p[1] - cz), first = path.findIndex((p) => away(p) < reach); if (first < 0) return { path: [...path], ends: [] };
  let last = path.length - 1; while (away(path[last]) >= reach) last--;
  const ends: V2[][] = [];
  const outward = (part: readonly V2[]): V2[] => {
    let n = 1; while (n < part.length && away(part[n]) > away(part[n - 1])) n++;
    const kept = part.slice(0, n), end = kept[n - 1]; if (away(end) < reach) return [...kept, ...part.slice(n)];
    let from = kept[0]; for (const p of kept) if (Math.hypot(end[0] - p[0], end[1] - p[1]) > 200) from = p;
    const l = Math.hypot(end[0] - from[0], end[1] - from[1]) || 1, u: V2 = [(end[0] - from[0]) / l, (end[1] - from[1]) / l], run: V2[] = [end];
    for (let d = 250; d <= to; d *= 1.6) run.push([end[0] + u[0] * d, end[1] + u[1] * d]);
    ends.push(run); return kept;
  };
  const tail = outward(path.slice(last)), head = outward(path.slice(0, first + 1).reverse()).reverse();
  return { path: [...head.slice(0, -1), ...path.slice(first, last), ...tail], ends };
}

/** How far a line that nobody gave strays to one side after `d` metres: in bends that grow with the way. */
const stray = (d: number, seed: number) => { const t = Math.log(d) * 2.6 + seed; return (Math.sin(t) * 0.64 + Math.sin(t * 2.7 + 1.3) * 0.36) * d; };
/** A way's straight run (`pathBeyond`) in steps short enough to fade over, as far as anything of it is seen. */
export function straightBeyond([[x0, z0], ...run]: readonly V2[], to = 3000): V2[] {
  const [x1, z1] = run[run.length - 1], l = Math.hypot(x1 - x0, z1 - z0) || 1, out: V2[] = [[x0, z0]];
  for (let d = 60; d < to; d *= 1.2) out.push([x0 + ((x1 - x0) * d) / l, z0 + ((z1 - z0) * d) / l]);
  return out;
}
/** A dry stream bed's straight run (`pathBeyond`) in bends, as far as anything of it is seen. */
export function strayBeyond(run: readonly V2[], seed: number, to = 4000): V2[] {
  const [x0, z0] = run[0], [x1, z1] = run[run.length - 1], l = Math.hypot(x1 - x0, z1 - z0) || 1, ux = (x1 - x0) / l, uz = (z1 - z0) / l, out: V2[] = [[x0, z0]], from = stray(60, seed) * 0.16;
  for (let d = 60; d < to; d *= 1.08) { const off = stray(d, seed) * 0.16 - from * Math.min(1, 200 / d); out.push([x0 + ux * d - uz * off, z0 + uz * d + ux * off]); }
  return out;
}
/** An outline given in a few straight pieces, without its corners where it lies outside a rectangle (the world's own ground); inside and
 *  at the edge every point keeps its place, and so do the far ends. `closed`: false for a way, whose ends stay too. */
export function roundPast(poly: V2[], [x0, z0, x1, z1]: readonly [number, number, number, number], closed = true): V2[] {
  const out = ([x, z]: V2) => Math.hypot(Math.max(x0 - x, 0, x - x1), Math.max(z0 - z, 0, z - z1)), NEAR = 12_000, STEP = 40, LEAD = 1000, pts: V2[] = [];
  poly.forEach((a, i) => {
    const b = poly[(i + 1) % poly.length], l = Math.hypot(b[0] - a[0], b[1] - a[1]), na = out(a) < NEAR, nb = out(b) < NEAR; pts.push(a);
    if ((!closed && i === poly.length - 1) || (!na && !nb) || (!out(a) && !out(b))) return;
    for (let n = Math.ceil(l / STEP), k = 1; k < n; k++) { const d = (l * k) / n; if ((na && nb) || (na ? d : l - d) < LEAD) pts.push([a[0] + ((b[0] - a[0]) * k) / n, a[1] + ((b[1] - a[1]) * k) / n]); }
  });
  const n = pts.length, give = pts.map((p, i) => { const o = out(p), next = (k: number) => Math.hypot(p[0] - pts[k][0], p[1] - pts[k][1]) <= STEP * 1.01; return (closed || (i > 0 && i < n - 1)) && o < NEAR && next((i + 1) % n) && next((i + n - 1) % n) ? 0.5 * Math.min(1, o / 150) : 0; });
  let now = pts; for (let pass = 0; pass < 60; pass++) now = now.map((p, i) => { const w = give[i]; if (!w) return p; const a = now[(i + n - 1) % n], b = now[(i + 1) % n]; return [p[0] + ((a[0] + b[0]) / 2 - p[0]) * w, p[1] + ((a[1] + b[1]) / 2 - p[1]) * w]; });
  return now;
}
/** A shore as it goes on past what is given: not ruled to the horizon, but in ever wider bays. `from`: metres from the middle inside
 *  which nothing moves. */
export function waverBeyond(poly: V2[] | null, cx: number, cz: number, from: number, seed: number): V2[] | null {
  if (!poly) return null;
  const out: V2[] = [], away = (p: V2) => Math.hypot(p[0] - cx, p[1] - cz);
  poly.forEach((a, i) => {
    const b = poly[(i + 1) % poly.length], [near, far] = away(a) <= away(b) ? [a, b] : [b, a], dx = far[0] - near[0], dz = far[1] - near[1], l = Math.hypot(dx, dz); out.push(a);
    if (away(near) > LAND_TO_M * 0.5 || away(far) < LAND_TO_M) return;   // only what runs from here to past the horizon
    const start = Math.max(0, from - away(near)), run: V2[] = [];
    for (let d = Math.max(300, start * 0.2); d < LAND_TO_M; d *= d < 30_000 ? 1.08 : 1.25) {   // round bays, as far as one can tell
      const off = stray(d, seed) * Math.min(0.13, 5000 / d), at = start + d;
      run.push([near[0] + (dx * at - dz * off) / l, near[1] + (dz * at + dx * off) / l]);
    }
    out.push(...(near === a ? run : run.reverse()));
  });
  return out;
}

/** Gives land round a world (its bounds: middle and half sides) what one sees of land from far off or from the air: paler and darker
 *  flats, a few hundred metres to some kilometres wide, and with `woods` darker woods on them. By the place in the world, so that a
 *  copy `beyond` goes on in the same ones; nothing within some hundred metres of the eye. */
export function flatsOn(m: THREE.MeshStandardMaterial, [cx, cz, hx, hz]: readonly [number, number, number, number], woods: boolean): void {
  m.onBeforeCompile = (sh) => {
    Object.assign(sh.uniforms, { uFlats: NOISE_MAP, uBounds: { value: new THREE.Vector4(cx, cz, hx, hz) } });
    sh.vertexShader = sh.vertexShader.replace('#include <common>', '#include <common>\nvarying vec2 vFlatXZ;').replace('#include <begin_vertex>', '#include <begin_vertex>\nvFlatXZ = (modelMatrix * vec4(transformed, 1.0)).xz;');
    sh.fragmentShader = sh.fragmentShader.replace('#include <common>', '#include <common>\nuniform sampler2D uFlats;\nuniform vec4 uBounds;\nvarying vec2 vFlatXZ;').replace('#include <color_fragment>', /* glsl */`#include <color_fragment>
  { float off = smoothstep(150.0, 900.0, length(vFlatXZ - cameraPosition.xz) + cameraPosition.y) * smoothstep(0.0, 250.0, length(max(abs(vFlatXZ - uBounds.xy) - uBounds.zw, 0.0)));
    if (off > 0.0) {
      float flats = smoothstep(0.3, 0.7, texture2D(uFlats, vFlatXZ / 4700.0).r * 0.5 + texture2D(uFlats, mat2(0.8, 0.6, -0.6, 0.8) * vFlatXZ / 11300.0 + 0.4).b * 0.5);
      diffuseColor.rgb *= 1.0 - off * vec3(${woods ? '0.2, 0.13, 0.16' : '0.17, 0.15, 0.17'}) * (flats - 0.35);${woods ? `
      float wood = smoothstep(0.0, 0.2, texture2D(uFlats, mat2(0.6, -0.8, 0.8, 0.6) * vFlatXZ / 1730.0 + 0.19).g - 0.62 + 0.3 * flats);
      diffuseColor.rgb *= 1.0 - off * vec3(0.3, 0.2, 0.24) * wood;` : ''}
    } }`);
  };
  m.customProgramCacheKey = () => `flats${woods ? ' woods' : ''}`;
  m.needsUpdate = true;   // the world may have grown
}

/** Plain land round a middle, from the edge `from(angle)` to LAND_TO_M: for a world whose land simply goes on. */
export function plainBeyond(near: THREE.MeshStandardMaterial, cx: number, cz: number, level: number, colour: THREE.Color, from: (angle: number) => number, spokes = 96): THREE.Mesh {
  const pos: number[] = [], normal: number[] = [], col: number[] = [], idx: number[] = [], rings = 24, row = spokes + 1;
  for (let r = 0; r <= rings; r++) for (let s = 0; s <= spokes; s++) {
    const a = (s / spokes) * Math.PI * 2, start = from(a), d = start * (LAND_TO_M / start) ** (r / rings);
    pos.push(cx + Math.cos(a) * d, level, cz + Math.sin(a) * d); normal.push(0, 1, 0); col.push(colour.r, colour.g, colour.b);
    if (r < rings && s < spokes) { const i = r * row + s; idx.push(i, i + 1, i + row, i + 1, i + row + 1, i + row); }
  }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); g.setAttribute('normal', new THREE.Float32BufferAttribute(normal, 3)); g.setAttribute('color', new THREE.Float32BufferAttribute(col, 3)); g.setIndex(idx);
  return putBeyond(new THREE.Mesh(g, beyond(near, level, false)), 0, 'far land: ground beyond');
}
