// Steam, smoke, sparks and drops that things give off, as their kind's record says (`looks.gives_off`,
// packages/form-rules/src/gives-off.ts): all of a world in one draw. Each puff, spark or drop is a small square whose place is a
// pure function of the world's time and its own seeds, so a still, a look back and every viewer show the same; the wind is
// the page's. The movements are the page's own: wisps as fx/steam.ts, puffs as atmosphere/particles.ts Smoke, sparks as the
// embers of fx/fire.ts, drops as fx/water-jets.ts. What a source is (place, size, colour) stands in one row of a small
// texture, written only when it changes or its thing moves.
import * as THREE from 'three';
import { declaredState, type Value } from '../../../../packages/form-rules/src/looks.ts';
import { givesOff, type GivenOff, type GivesOffRow, type Like } from '../../../../packages/form-rules/src/gives-off.ts';
import { WIND } from '../atmosphere/wind.ts';
import { BELOW, GivenOffBelow, TILES, type Near } from './given-off-below.ts';

/** Points in all, on a computer and on a phone (past that every row has fewer), a phone's share of a row's points, how large
 *  a puff may get on the screen, px (and never more than a third of its height: `CAP`), and how many screens full all of them
 *  together may paint (past that the rows that paint most show fewer, denser puffs, `mostOf`). */
export const MOST = { points: 24000, phonePoints: 3000, phoneShare: 0.5, px: 360, phonePx: 180, screens: 20, phoneScreens: 4 };
/** Points of one row: some for a point, more for each square metre it comes off, and the most. */
const POINTS: Record<Like, [number, number, number]> = { steam: [90, 30, 200], smoke: [36, 6, 90], sparks: [60, 10, 120], drops: [10, 20, 160] };
const BODY: Record<Like, number> = { steam: 0, smoke: 1, sparks: 2, drops: 3 };
/** A puff's size over its life beside the one it leaves with, by its body (steam, smoke, sparks, drops: a drop is a streak). */
const GROWS = [1.72, 4.36, 1, 6];
const CAP = 0.33, TEXELS = 8, COLUMNS = 16;
/** World time comes round after this, s; a whole number of lives goes into it, so nothing jumps when it does. */
export const ROUND = 3600;
const GRAVITY: Partial<Record<Like, number>> = { sparks: 4.2, drops: 9.8 };

/** How much one row may paint so that all together paint `budget`: what paints less keeps it all, the rest share what is left. */
export function mostOf(areas: number[], budget: number): number {
  let left = budget, sum = 0; for (const a of areas) sum += a;
  if (sum <= budget) return Infinity;
  const by = areas.filter((a) => a > 0).sort((a, b) => a - b);
  for (let i = 0; i < by.length; i++) { const n = by.length - i; if (by[i] * n > left) return left / n; left -= by[i]; }
  return Infinity;
}
/** How many points each row gets: its own number, all less by one share when together they are more than `most`. */
export function pointsOf(rows: readonly Pick<GivenOff, 'like' | 'over'>[], most: number, share = 1): number[] {
  const own = rows.map(({ like, over: [x, z] }) => { const [one, more, top] = POINTS[like]; return Math.round(share * Math.min(top, one + more * Math.max(x * z / 1e6, Math.max(x, z) / 2000))); });
  const all = own.reduce((a, b) => a + b, 0), k = all > most ? most / all : 1;
  return k === 1 ? own : own.map((n) => Math.floor(n * k));
}
/** How long one is seen, s: a falling drop until it is on the ground, `high` m below, if that is longer. */
export function lifeOf(g: Pick<GivenOff, 'like' | 'lasts_ms' | 'falls' | 'out_mm_s'>, high: number): number {
  let life = g.lasts_ms / 1000;
  if (g.falls && g.like === 'drops') { const v = g.out_mm_s[1] / 1000; life = Math.max(life, Math.min(6, (v + Math.sqrt(Math.max(0, v * v + 2 * 9.8 * Math.max(0, high)))) / 9.8 + 0.15)); }
  return ROUND / Math.max(1, Math.round(ROUND / life));
}
/** World time in µs as seconds within one round. */
export const secondsOf = (us: number | bigint) => Number(((typeof us === 'bigint' ? us : BigInt(Math.round(us))) % BigInt(ROUND * 1e6) + BigInt(ROUND * 1e6)) % BigInt(ROUND * 1e6)) / 1e6;

const VERT = /* glsl */`
uniform highp sampler2D uSources; uniform float uSecs, uPx, uWide, uCap, uMost; uniform vec4 uWindNow;
attribute vec4 aSeed; attribute float aSource;
${BELOW}
varying vec4 vC; varying vec2 vAt; varying float vAdd, vAge, vThin; flat varying int vBody;
#include <fog_pars_vertex>
float h(float x){ return fract(sin(x * 91.3458) * 47453.5453); }
void main(){
  int s = int(aSource + .5); ivec2 c = ivec2((s % COLUMNS) * TEXELS, s / COLUMNS);
  vec4 a0 = texelFetch(uSources, c + ivec2(0, 0), 0), a1 = texelFetch(uSources, c + ivec2(1, 0), 0), a2 = texelFetch(uSources, c + ivec2(2, 0), 0), a3 = texelFetch(uSources, c + ivec2(3, 0), 0);
  vec4 a4 = texelFetch(uSources, c + ivec2(4, 0), 0), a5 = texelFetch(uSources, c + ivec2(5, 0), 0), a6 = texelFetch(uSources, c + ivec2(6, 0), 0), a7 = texelFetch(uSources, c + ivec2(7, 0), 0);
  float amount = a0.w, life = a1.w, size = a2.w, rise = a3.w, spread = a5.x, g = a5.z, ground = a5.w, lives = a6.x, seed = a6.y;
  vBody = int(a5.y + .5);
  float u = uSecs / life + aSeed.x + seed, cyc = mod(floor(u), lives), q = fract(u), a = q * life;
  float r1 = h(aSeed.y + cyc * 1.37 + seed), r2 = h(aSeed.z + cyc * 2.11 + seed), r3 = h(aSeed.w + cyc * .73 + seed), r4 = h(aSeed.y * .7 + cyc * 3.07 + seed);
  // what this row would paint, as fit() counts it, and so the share of its points it may show
  float wide0 = min(uCap, size * a6.w * projectionMatrix[1][1] * uPx / max(.7 * size, distance(cameraPosition, a0.xyz) - .5 * (length(a1.xyz) + length(a2.xyz))));
  float share = min(1., uMost / max(1., .785 * a6.z * amount * wide0 * wide0));
  // as much of it shows as the amount and that share say: each point has its own threshold
  float on = clamp((amount * share - aSeed.w * .0095) * 20., 0., 1.);
  float ang = r4 * 6.2831853, wind = uWindNow.y;
  vec3 p = a0.xyz + a1.xyz * (2. * r1 - 1.) + a2.xyz * (2. * r2 - 1.), side = vec3(cos(ang), 0., sin(ang)), blow = vec3(uWindNow.z, 0., uWindNow.w);
  float alpha = 1., px = size, sun = 1.; vThin = 1.;
  if (vBody < 2) {
    float turn = ang + a * (.5 + r3) + sin(a * .7 + r1 * 20.) * .4, up = vBody == 1 ? 1. - .5 * min(1., wind) : 1.;
    p += a3.xyz * (1. - exp(-a * 3.)) / 3. * (.6 + .8 * r2) + vec3(0., rise * a * (.7 + .6 * r3) * up, 0.)
       + vec3(cos(turn), 0., sin(turn)) * spread * sqrt(q) * (.3 + .7 * r2) + blow * (.02 + .09 * wind) * a * a;
    if (vBody == 0) { px *= .5 + 2.2 * q; alpha = .13 * smoothstep(0., .2, q) * (1. - smoothstep(.4, 1., q)); }
    else { px *= 1. + 6. * q; alpha = .62 * smoothstep(0., .06, q) * pow(1. - q, 1.6); sun = mix(.82, 1., q); }
  } else {
    vec3 v = a3.xyz * (.65 + .7 * r3) + side * spread / life * (.3 + .9 * r1) + vec3(0., rise, 0.);
    p += v * a - vec3(0., .5 * g * a * a, 0.);
    if (g == 0.) p += side * sin(a * 2.3 + r1 * 20.) * spread * .35;
    if (vBody == 2) { p.y = max(p.y, ground + .01); alpha = (1. - q * q) * (.7 + .3 * sin(uSecs * (9. + 7. * r1) + r2 * 50.)); }
    else { float under = below(a7, p.xz); if (under >= 0.) ground = max(ground, a0.y - under);
      // no two alike: as long as it falls in 8 to 26 ms, and some fainter
      px = max(size, length(v - vec3(0., g * a, 0.)) * (.008 + .018 * r4)); vThin = size / px; alpha = (.4 + .4 * r3) * smoothstep(0., .05, a) * smoothstep(-.02, .01, p.y - ground); if (g == 0.) alpha *= 1. - smoothstep(.85, 1., q); }
  }
  vec4 mvPosition = viewMatrix * vec4(p, 1.);
  float far = -mvPosition.z, wide = px * projectionMatrix[1][1] * uPx / max(.05, far);
  // the eye inside a cloud looks through what is right before it, and nothing covers the screen: what would be larger than
  // may be is thinner instead. A spark or a drop far off is a small dot, not less than a pixel and a half
  alpha *= on * smoothstep(.15 * px, .7 * px + .1, far) * min(1., uCap * 1.5 / wide) * (vBody < 2 ? min(1., wide / 1.5) : clamp(wide * vThin / 1.5, .35, 1.));
  if (vBody < 2) alpha = 1. - pow(1. - min(alpha, .95), min(8., 1. / share));   // fewer of them, denser
  float drawn = clamp(wide, vBody == 2 ? 2. : 1.5, uCap); if (vBody == 3) vThin = max(vThin, 1.5 / drawn);
  gl_Position = projectionMatrix * mvPosition; vAt = position.xy; gl_Position.xy += position.xy * drawn / vec2(uWide, uPx) * gl_Position.w;
  if (alpha < .003) gl_Position = vec4(2., 2., 2., 1.);
  vC = vec4(a4.rgb * sun, alpha); vAdd = a4.w; vAge = q;
  #include <fog_vertex>
}`.replaceAll('COLUMNS', String(COLUMNS)).replaceAll('TEXELS', String(TEXELS));
const FRAG = /* glsl */`
uniform float uDay;
varying vec4 vC; varying vec2 vAt; varying float vAdd, vAge, vThin; flat varying int vBody;
#include <common>
#include <fog_pars_fragment>
void main(){
  vec2 d = vAt; if (vBody == 3) d.x /= vThin;
  float r = dot(d, d) * 4.; if (r > 1.) discard;
  float soft = vBody < 2 ? (1. - r) * (1. - r) : 1. - smoothstep(.3, 1., sqrt(r));
  // by night as dark as the page's smoke, but for what shines of itself
  vec3 lit = vC.rgb * max(mix(vec3(.15, .15, .175), vec3(1.), .15 + .85 * uDay), vec3(vAdd));
  if (vBody == 2) lit = mix(lit, lit * vec3(1., .45, .3), vAge);
  gl_FragColor = vec4(lit, vC.a * soft * (vBody == 3 ? 1. - .35 * uDay : 1.));   // by day water is seen through
  #include <colorspace_fragment>
  #include <fog_fragment>
  // what shines adds its light, what doesn't covers: both in one draw
  gl_FragColor = vec4(gl_FragColor.rgb * gl_FragColor.a, gl_FragColor.a * (1. - .8 * vAdd));
}`;

type Fields = Record<string, { default?: unknown; min?: number; max?: number }>;
type Held = { obj: () => THREE.Object3D | null; rows: GivesOffRow[]; fields: Fields; state: Record<string, Value>; given: GivenOff[]; timed: boolean; seed: number; first: number; part: ({ role: THREE.Object3D; at: THREE.Vector3 } | null)[]; last: Float64Array; shown: boolean; built?: THREE.Object3D; under: (Under | null)[] };
/** Where a row was looked under (`given-off-below.ts`), at which step (-1: not yet), and of how much that stirred it has heard. */
type Under = { row: number; tile: number; at: number; heard: number; stale: boolean; x: number; y: number; z: number; half: number };
/** A spot looked at is left for so many pictures, however it moves. */
const AGAIN = 20;
export type GivesOffDef = { gives_off?: { rows: GivesOffRow[]; units: Record<string, string> }; state?: Fields };
const hash01 = (n: number) => { const s = Math.sin(n * 127.1 + 311.7) * 43758.5453; return s - Math.floor(s); };
const seedOf = (id: string) => { let h = 2166136261; for (let i = 0; i < id.length; i++) h = Math.imul(h ^ id.charCodeAt(i), 16777619); return ((h >>> 0) % 997) / 997; };
const colour = new THREE.Color(), v = new THREE.Vector3(), m = new THREE.Matrix4(), m3 = new THREE.Matrix3(), size = new THREE.Vector2(), eye = new THREE.Vector3(), NOWHERE = new THREE.Matrix4().makeScale(0, 0, 0);

export class GivenOffLayer {
  readonly points: THREE.Mesh<THREE.InstancedBufferGeometry, THREE.ShaderMaterial>;
  private held = new Map<string, Held>();
  /** Eight texels a row, sixteen rows side by side (no phone's largest texture is reached); it grows with the rows. */
  data = new Float32Array(TEXELS * 4 * COLUMNS);
  private texture = new THREE.DataTexture(this.data, TEXELS * COLUMNS, 1, THREE.RGBAFormat, THREE.FloatType);
  private rows = 0; private steps = 0; private nextLook = 0;
  private below = new GivenOffBelow(); private looking: { u: Under; x: number; y: number; z: number; half: number; heard: number } | null = null; private stirs = 0;
  private laid = false;
  private things: Near | null; private stirred: () => { n: number; at: readonly (readonly [number, number, number])[] } | null; private floor: (x: number, z: number) => number | null;
  private phone: () => boolean; private still: () => boolean; private clock: () => number | bigint | null; private day: () => number;
  /** `clock`: the world's time at the moment the picture is made from, µs; null while the page doesn't know it: nothing is drawn.
   *  `day`: 0 by night to 1; `still`: less motion is asked for; `things`: what a drop can fall on, by where;
   *  `stirred`: where things came to rest or went, circles [x, z, radius], the last 1,024 of `n`; `floor`: the open ground's height. */
  constructor({ clock, day = () => 1, phone = () => false, still = () => false, things = null, stirred = () => null, floor = () => null }: { clock: () => number | bigint | null; day?: () => number; phone?: () => boolean; still?: () => boolean; things?: Near | null; stirred?: () => { n: number; at: readonly (readonly [number, number, number])[] } | null; floor?: (x: number, z: number) => number | null }) {
    this.clock = clock; this.things = things; this.stirred = stirred; this.floor = floor; this.day = day; this.phone = phone; this.still = still;
    const weather = Object.fromEntries(Object.entries(THREE.ShaderLib.physical.uniforms).filter(([k]) => k.startsWith('uEden')));
    const material = new THREE.ShaderMaterial({ name: 'given off', vertexShader: VERT, fragmentShader: FRAG, transparent: true, depthWrite: false, toneMapped: false, fog: true,
      uniforms: { ...THREE.UniformsUtils.clone(THREE.UniformsLib.fog), ...weather, uSources: { value: this.texture }, uSecs: { value: 0 }, uPx: { value: 500 }, uWide: { value: 900 }, uCap: { value: MOST.px }, uMost: { value: 1e30 }, uBelow: { value: this.below.texture }, uDay: { value: 1 }, uWindNow: WIND },
      blending: THREE.CustomBlending, blendEquation: THREE.AddEquation, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor });
    const p = this.points = new THREE.Mesh(new THREE.InstancedBufferGeometry(), material);
    p.name = 'given off: steam, smoke, sparks, drops'; p.frustumCulled = false; p.visible = false; p.renderOrder = 4; p.matrixAutoUpdate = false;
    p.castShadow = p.receiveShadow = false; p.raycast = () => {}; p.userData.cameraTransparent = true; p.userData.noRainCover = true;
    p.onBeforeRender = (renderer, _scene, camera) => {
      const to = renderer.getRenderTarget(); if (to) size.set(to.width, to.height); else renderer.getDrawingBufferSize(size);
      this.fit(camera, size.x, size.y);
    };
  }
  /** How much is drawn: things, rows and points. */
  get counts() { let rows = 0; for (const h of this.held.values()) rows += h.rows.length; return { things: this.held.size, rows, points: this.points.geometry.getAttribute('aSource')?.count ?? 0 }; }

  /** Whether something came to rest, was taken up or went over the ground `u` was looked at. */
  private stirredBy(u: Under): boolean {
    const s = this.stirred(), from = u.heard, to = Math.min(this.stirs, s?.n ?? 0); u.heard = to; if (!s || to < from) return to < from; if (s.n - from > 1024) return true;
    for (let i = from; i < to; i++) { const [x, z, r] = s.at[i % 1024]; if (Math.hypot(x - u.x, z - u.z) < r + u.half * 1.42) return true; }
    return false;
  }
  /** A picture's share of looking what is under the spots that drip, one spot at a time: one not looked at yet, for its drops
   *  wait for it, else one that has moved by more than 10 cm or has something new under it. Else what was found stands. */
  private look() {
    const d = this.data;
    if (this.looking) {
      if (!this.below.run()) return; const { u, ...at } = this.looking; this.looking = null; Object.assign(u, at); u.at = this.steps;
      for (const h of this.held.values()) if (h.under.includes(u)) h.last.fill(NaN); return;
    }
    let due: Under | null = null, most = 0;
    for (const h of this.held.values()) if (h.shown) for (const [i, u] of h.under.entries()) if (u && h.given[i].amount > 0) {
      const o = u.row * TEXELS * 4, since = this.steps - u.at, by = u.at < 0 ? 1e9 : since < AGAIN ? 0 : u.stale || Math.hypot(d[o] - u.x, d[o + 1] - u.y, d[o + 2] - u.z) > 0.1 || (u.stale = this.stirredBy(u)) ? since : 0;
      if (by > most) { most = by; due = u; }
    }
    this.stirs = this.stirred()?.n ?? 0; if (!due || !this.things) return; const o = due.row * TEXELS * 4, [x, y, z] = [d[o], d[o + 1], d[o + 2]];
    // as wide as it comes off, and what it is thrown and blown aside on its way down
    const aside = Math.hypot(d[o + 12], d[o + 14]) * Math.min(2, d[o + 7]) * 1.35 + d[o + 20] + 0.1, half = Math.min(40, Math.max(Math.abs(d[o + 4]) + Math.abs(d[o + 8]), Math.abs(d[o + 6]) + Math.abs(d[o + 10])) + aside), near = this.things(x, z, half * 1.42);
    due.stale = false; this.below.begin({ tile: due.tile, x, y, z, half, a: [d[o + 4], d[o + 6]], b: [d[o + 8], d[o + 10]], aside }, near); this.looking = { u: due, x, y, z, half, heard: this.stirs };
  }
  private under(u: Under) { this.data.set(u.at < 0 ? [0, 0, 0, 0] : [u.tile + 1, u.half, u.x, u.z], u.row * TEXELS * 4 + 28); }

  /** For one picture, `wide` by `high` px: how large a puff may be, and how much one row may paint (the shader counts a row's own
   *  the same way). One creator's thick smoke over everything costs others nothing: the rows that paint little keep theirs. */
  fit(camera: THREE.Camera, wide: number, high: number) {
    const u = this.points.material.uniforms, phone = this.phone(), cap = Math.min(phone ? MOST.phonePx : MOST.px, high * CAP), d = this.data;
    u.uPx.value = high / 2; u.uWide.value = wide / 2; u.uCap.value = cap; eye.setFromMatrixPosition(camera.matrixWorld);
    const areas: number[] = [], lens = camera.projectionMatrix.elements[5] * high / 2;
    for (let i = 0; i < this.rows; i++) {
      const o = i * TEXELS * 4, px = d[o + 11]; if (!d[o + 3]) { areas.push(0); continue; }
      const off = Math.hypot(d[o] - eye.x, d[o + 1] - eye.y, d[o + 2] - eye.z) - (Math.hypot(d[o + 4], d[o + 5], d[o + 6]) + Math.hypot(d[o + 8], d[o + 9], d[o + 10])) / 2;
      const w = Math.min(cap, px * d[o + 27] * lens / Math.max(0.7 * px, off)); areas.push(0.785 * d[o + 26] * d[o + 3] * w * w);
    }
    const most = mostOf(areas, (phone ? MOST.phoneScreens : MOST.screens) * wide * high); u.uMost.value = Math.min(most, 1e30);
    return areas.reduce((sum, a) => sum + Math.min(a, most), 0) / (wide * high);
  }

  /** A thing as it is drawn now: what its kind gives off in its state, or nothing. `obj`: what stands where it is, at any moment; `built`: its parts; `as`: the
   *  thing whose puffs they are, for a picture of it as it was (the same puffs then). */
  put(id: string, def: GivesOffDef, state: Record<string, unknown> | undefined, obj: () => THREE.Object3D | null, built?: THREE.Object3D, as = id) {
    const rows = def.gives_off?.rows ?? [], was = this.held.get(id), fields = def.state ?? {};
    if (!rows.length) { this.drop(id); return; }
    const begun = Object.fromEntries(Object.entries(fields).filter(([, f]) => f.default !== undefined).map(([k, f]) => [k, f.default]));
    const now = declaredState({ ...begun, ...state }, def.gives_off!.units);
    const same = JSON.stringify(was?.rows) === JSON.stringify(rows); if (!same) this.laid = false;
    this.held.set(id, { obj, rows, fields, state: now, given: givesOff(rows, { state: now, fields, now_us: this.clock() ?? undefined }), timed: Object.values(now).some((x) => typeof x === 'object'), seed: seedOf(as), first: was?.first ?? 0, part: rows.map((r) => partFor(r, built)), last: new Float64Array(16).fill(NaN), shown: true, built, under: same && was ? was.under : [] });
  }
  drop(id: string) { if (this.held.delete(id)) this.laid = false; }
  clear() { this.held.clear(); this.laid = false; this.points.visible = false; }

  /** Before each picture: what moved or changed is written; the rest costs a comparison a thing. */
  step() {
    const us = this.held.size ? this.clock() : null;
    if (us === null) { this.points.visible = false; return; }
    if (!this.laid) this.lay(); else this.look();
    const u = this.points.material.uniforms;
    u.uSecs.value = this.still() ? 0 : secondsOf(us); u.uDay.value = this.day();
    let wrote = false, any = false; const look = this.steps++ % 32 === 0;
    for (const h of this.held.values()) {
      // a part of a model that comes later than its thing
      if (look && h.built) h.part.forEach((p, i) => { if (!p && h.rows[i].part !== undefined && (h.part[i] = partFor(h.rows[i], h.built))) h.last.fill(NaN); });
      if (h.timed) { const g = givesOff(h.rows, { state: h.state, fields: h.fields, now_us: us }); if (g.some((x, i) => x.amount !== h.given[i].amount)) { h.given = g; h.last.fill(NaN); } }
      const o = h.obj(), parts = h.part.some(Boolean); let shown = !!o;
      for (let x = o; x && shown; x = x.parent) shown = x.visible;
      if (o) { o.updateWorldMatrix(true, false); if (parts) for (const p of h.part) p?.role.updateWorldMatrix(true, false); }
      const at = o ? o.matrixWorld : NOWHERE;
      if (shown && h.given.some((g) => g.amount > 0)) any = true;
      if (!parts && shown === h.shown && at.elements.every((x, i) => x === h.last[i])) continue;
      h.shown = shown; h.last.set(at.elements); this.write(h, at, shown); wrote = true;
    }
    if (wrote) this.texture.needsUpdate = true;
    this.points.visible = any;
  }
  /** Which row of the texture is whose, and the points of each; the same whatever order the things came in. */
  private lay() {
    this.laid = true; this.looking = null; this.below.stop(); let row = 0, tile = 0;
    const kept: GivenOff[] = [], taken = new Set<number>(); for (const h of this.held.values()) for (const u of h.under) if (u) taken.add(u.tile);   // what was looked under stays so when another comes
    for (const [, h] of [...this.held.entries()].sort(([a], [b]) => (a < b ? -1 : 1))) {
      h.last.fill(NaN); h.first = row; h.under = h.rows.map((r, i) => { if (r.like !== 'drops') return null; const was = h.under[i]; if (was) return { ...was, row: row + i }; while (taken.has(tile)) tile++; if (tile >= TILES) return null; taken.add(tile); return { x: 0, y: 0, z: 0, half: 1, at: -1, heard: 0, stale: false, row: row + i, tile }; }); row += h.rows.length; kept.push(...h.given);
    }
    if (row * TEXELS * 4 > this.data.length) {
      const high = 2 ** Math.ceil(Math.log2(row / COLUMNS)); this.data = new Float32Array(high * COLUMNS * TEXELS * 4); this.texture.dispose();
      this.points.material.uniforms.uSources.value = this.texture = new THREE.DataTexture(this.data, TEXELS * COLUMNS, high, THREE.RGBAFormat, THREE.FloatType);
    }
    const n = pointsOf(kept, this.phone() ? MOST.phonePoints : MOST.points, this.phone() ? MOST.phoneShare : 1), all = n.reduce((a, b) => a + b, 0), seeds = new Float32Array(all * 4), source = new Float32Array(all);
    this.rows = row; let k = 0;
    n.forEach((count, s) => { this.data[s * TEXELS * 4 + 26] = count; for (let i = 0; i < count; i++, k++) { seeds.set([(i + hash01(i + 0.5)) / count, hash01(i * 3 + 1) * 100, hash01(i * 3 + 2) * 100, (i * 61.803) % 100], k * 4); source[k] = s; } });
    // squares and not the card's own points: one of those goes out all at once when its middle leaves the picture
    const g = new THREE.InstancedBufferGeometry(); g.instanceCount = all; g.setIndex([0, 1, 2, 0, 2, 3]);
    g.setAttribute('position', new THREE.BufferAttribute(new Float32Array([-0.5, -0.5, 0, 0.5, -0.5, 0, 0.5, 0.5, 0, -0.5, 0.5, 0]), 3)); g.setAttribute('aSeed', new THREE.InstancedBufferAttribute(seeds, 4)); g.setAttribute('aSource', new THREE.InstancedBufferAttribute(source, 1));
    this.points.geometry.dispose(); this.points.geometry = g;
  }
  private write(h: Held, at: THREE.Matrix4, shown: boolean) {
    // it falls to the open ground where that was looked at, else to the foot of its thing
    const foot = at.elements[13], low = Math.min(foot, this.floor(at.elements[12], at.elements[14]) ?? foot), scale = v.setFromMatrixColumn(at, 1).length() || 1, d = this.data;
    h.given.forEach((g, i) => {
      const p = h.part[i], own = p ? p.role.matrixWorld : at, o = (h.first + i) * TEXELS * 4;
      const put = (k: number, x: number, y: number, z: number, w: number) => { d[o + k * 4] = x; d[o + k * 4 + 1] = y; d[o + k * 4 + 2] = z; d[o + k * 4 + 3] = w; };
      (p ? v.copy(p.at) : v.set(...g.from).multiplyScalar(0.001)).applyMatrix4(own);
      const u = h.under[i], ground = u && u.at >= 0 ? low : foot, life = lifeOf(g, v.y - low), waits = !!u && u.at < 0 && !!this.things; // no drop is seen before it is known what stops it
      put(0, v.x, v.y, v.z, shown && !waits ? g.amount / 1000 : 0); m3.setFromMatrix4(own);
      v.set(g.over[0] / 2000, 0, 0).applyMatrix3(m3); put(1, v.x, v.y, v.z, life);
      v.set(0, 0, g.over[1] / 2000).applyMatrix3(m3); put(2, v.x, v.y, v.z, g.size_mm / 1000 * scale);
      v.set(...g.out_mm_s).multiplyScalar(0.001).applyMatrix3(m3); put(3, v.x, v.y, v.z, g.rise_mm_s / 1000 * scale);
      colour.set(g.color); put(4, colour.r, colour.g, colour.b, g.glow / 1000);
      put(5, g.spread_mm / 1000 * scale, BODY[g.like], g.falls ? GRAVITY[g.like] ?? 0 : 0, ground); put(6, Math.round(ROUND / life), h.seed + i * 0.37, d[o + 26], GROWS[BODY[g.like]]); if (u) this.under(u); else put(7, 0, 0, 0, 0);
    });
  }
  dispose() { this.clear(); this.points.removeFromParent(); this.points.geometry.dispose(); this.points.material.dispose(); this.texture.dispose(); this.below.dispose(); }
}
function partOf(built: THREE.Object3D | undefined, role: string): THREE.Object3D | undefined { let found: THREE.Object3D | undefined; built?.traverse((x) => { if (x !== built && x.userData.role === role) found ??= x; }); return found; }
function partFor(r: GivesOffRow, built: THREE.Object3D | undefined) { const role = r.part === undefined ? undefined : partOf(built, r.part); return role ? { role, at: restIn(built!, role, new THREE.Vector3(...r.from).multiplyScalar(0.001)) } : null; }
/** A spot given on the whole thing, in the frame of the part it moves with. */
function restIn(built: THREE.Object3D, part: THREE.Object3D, at: THREE.Vector3): THREE.Vector3 { built.updateWorldMatrix(true, true); return at.applyMatrix4(built.matrixWorld).applyMatrix4(m.copy(part.matrixWorld).invert()); }
