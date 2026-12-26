// Lit windows for homes drawn from simple shapes (kit/2). A def tagged `building` and `home` whose drawing has upright panes of glass (a
// `glass` tint or material) shows building/1's rooms behind some of them after dark: the same painted room
// (eden-window-interiors.ts), the same share of rooms lit at each hour (WorldNightLights.windowsLitAt, the world's clock).
// Which ones is worked out from where the home stands and where the pane sits in it, so every viewer sees the same windows
// lit. A home has an evening of its own: it lights up a little earlier or later in the dusk than the next, some of its
// panes never, and it goes dark at its own hour. Presentation only: no light falls on anything, and by day nothing changes.
//
// The panes stay in the home's own mesh: two more numbers a corner say which triangles they are, so a street of homes costs
// the draws it did.
import * as THREE from 'three';
import { kitWhen, type KitShape } from '@souls/generators';
import { EDEN_ROOM_GLSL } from '../../../../mars/viewer/app/engine-view/content/assets/eden-window-interiors.ts';

type Shapes = { shapes: readonly KitShape[] };
type On = { params?: Record<string, unknown>; state?: Record<string, unknown> };
/** A pane's outdoor face in the home's own frame: its lower edge's middle, the way it looks out, its size in metres. */
type Pane = { at: THREE.Vector3; out: THREE.Vector3; along: THREE.Vector3; w: number; h: number };

/** A home to live in: a window with curtains or a blind says `home` too, and is no building. */
export const isHome = (def: { tags: readonly string[] }) => def.tags.includes('building') && def.tags.includes('home');

const THIN = 0.12, LEAST = 0.3, ON_FACE = 0.004;
function paneOf(sh: KitShape): Pane | null {
  if ((sh.kind !== 'box' && sh.kind !== 'rbox') || !sh.size || sh.role || sh.glow || sh.pitch || sh.roll || sh.scale) return null;
  if (sh.tint !== 'glass' && sh.material !== 'glass') return null;
  const [x, h, z] = sh.size, thin = Math.min(x, z), w = Math.max(x, z);
  if (thin > THIN || w < LEAST || h < LEAST) return null;
  const yaw = (sh.yaw ?? 0) + (x < z ? Math.PI / 2 : 0), out = new THREE.Vector3(Math.sin(yaw), 0, Math.cos(yaw));
  const at = new THREE.Vector3(sh.at[0], sh.at[1] - h / 2, sh.at[2]);
  if (out.x * at.x + out.z * at.z < 0) out.negate();
  // `along` is what the shader makes of the face's normal
  return { at: at.addScaledVector(out, thin / 2), out, along: new THREE.Vector3(out.z, 0, -out.x), w, h };
}
/** The panes a home's drawing shows with these params and state. */
export const homePanes = (args: Shapes, on: On = {}): Pane[] =>
  args.shapes.filter((s) => !s.when || kitWhen(s.when, on.params ?? {}, on.state ?? {})).flatMap((s) => paneOf(s) ?? []);

const VERTEX = /* glsl */ `
vEdenPane = vec4(0.0); vEdenPaneN = vec3(0.0, 0.0, 1.0); vEdenHome = vec2(1.0);
if (edenPane.z > 0.0) {
 mat4 homeWorld = modelMatrix;
#ifdef USE_INSTANCING
 homeWorld = homeWorld * instanceMatrix;
#endif
#ifdef USE_BATCHING
 homeWorld = homeWorld * batchingMatrix;
#endif
 vec3 N = mat3(homeWorld) * objectNormal; float size = max(length(N), 1e-4); N /= size;
 vec3 T = normalize(vec3(N.z, 0.0, -N.x) + vec3(1e-5, 0.0, 0.0));
 vec3 at = (homeWorld * vec4(position, 1.0)).xyz - T * (edenPane.x - edenPane.z * .5) * size;
 // the home's own place, to the metre: the same for all of its panes
 vec2 stands = floor(at.xz - (T.xz * edenHome.x + N.xz * edenHome.y) * size + .4963);
 vEdenPane = edenPane * size; vEdenPaneN = N;
 vEdenHome = vec2(homeHash(vec3(stands, 7.0)), homeHash(vec3(stands, 0.0) + vec3(floor(edenHome * 8.0 + .5), 19.0) * vec3(3.0, 5.0, 1.0)));
}`;
/** vEdenHome.x: when this home's evening ends (0: never quite, 1: it stays dark); .y: which of its panes. */
const FRAGMENT = /* glsl */ `
if (vEdenPane.z > .01 && uEdenNight.x > .001) {
 float lit = uEdenWindows.x - vEdenHome.x;
 float k = smoothstep(0.0, .012, lit) * step(vEdenHome.y, clamp(.3 + 1.2 * lit, .3, .8));
 k *= smoothstep(0.0, .05, uEdenNight.x - .04 - .4 * fract(vEdenHome.x * 9.7));
 vec3 wp = vEdenNightWorld, far = wp - cameraPosition, vW = normalize(far), N = normalize(vEdenPaneN);
 if (k > 0.0 && dot(N, vW) < 0.0) {
  vec3 T = normalize(vec3(N.z, 0.0, -N.x) + vec3(1e-5, 0.0, 0.0));
  float W = vEdenPane.z, seed = fract(vEdenHome.x * 3.7 + vEdenHome.y);
  vec3 R = vec3(max(W + 1.6, 3.0), 2.5, 3.2);
  vec3 o = vec3((R.x - W) * .5 + vEdenPane.x, vEdenPane.w + vEdenPane.y, 0.0), d = vec3(dot(vW, T), vW.y, dot(vW, -N));
  float cover; vec3 room = edenCurtain(vEdenPane.x / W, 0.0, seed, edenRoom(o, d, R, seed, uEdenWindows.y), cover);
  // far off a room is less than a few pixels: its own warm light, without the pattern that would flicker
  room = mix(room, vec3(.86, .62, .36), smoothstep(25.0, 90.0, length(far)) * .85);
  totalEmissiveRadiance = mix(totalEmissiveRadiance, room * .7, k);
  diffuseColor.rgb *= 1.0 - k; diffuseColor.a = mix(diffuseColor.a, 1.0, k);
 }
}`;
const HASH = /* glsl */ `
float homeHash(vec3 p) { p = fract(p * vec3(.1031, .1030, .0973)); p += dot(p, p.yxz + 33.33); return fract((p.x + p.y) * p.z); }`;

const made = new WeakMap<THREE.Material, THREE.Material>();
/** The same material, with the rooms behind its panes. Without the page's night lighting (WorldNightLights.ts) it draws as before. */
function withRooms(base: THREE.Material): THREE.Material {
  let m = made.get(base); if (m) return m;
  made.set(base, m = base.clone());
  const own = Object.getPrototypeOf(m) as THREE.Material;
  m.onBeforeCompile = function (sh, renderer) {
    own.onBeforeCompile.call(this, sh, renderer);
    if (!sh.uniforms.uEdenNight || !sh.uniforms.uEdenWindows) return;
    sh.vertexShader = sh.vertexShader
      .replace('void main() {', `attribute vec4 edenPane;\nattribute vec2 edenHome;\nvarying vec4 vEdenPane;\nvarying vec3 vEdenPaneN;\nvarying vec2 vEdenHome;\n${HASH}\nvoid main() {`)
      .replace('#include <begin_vertex>', `#include <begin_vertex>\n${VERTEX}`);
    sh.fragmentShader = sh.fragmentShader
      .replace('void main() {', `uniform vec4 uEdenWindows;\nvarying vec4 vEdenPane;\nvarying vec3 vEdenPaneN;\nvarying vec2 vEdenHome;\n${EDEN_ROOM_GLSL}\nvoid main() {`)
      .replace('#include <emissivemap_fragment>', `#include <emissivemap_fragment>\n${FRAGMENT}`);
  };
  m.customProgramCacheKey = function () { return `${own.customProgramCacheKey.call(this)}|home-windows/1`; };
  // it reads numbers of the corner and places in the world, nothing of the object: homes merge as others do (StaticBatchOwner)
  m.userData.batchSafePatch = true;
  return m;
}

/** Mark the panes of a drawn home (`buildKit`'s group, in the home's own frame) and let them light up after dark. */
export function lightHomeWindows(home: THREE.Object3D, args: Shapes, on: On = {}): void {
  const panes = homePanes(args, on); if (!panes.length) return;
  const p = new THREE.Vector3(), n = new THREE.Vector3();
  for (const o of home.children) {
    const mesh = o as THREE.Mesh; if (!mesh.isMesh || Array.isArray(mesh.material) || mesh.geometry.index) continue;
    const { position, normal } = mesh.geometry.attributes, of = new Float32Array(position.count * 4), from = new Float32Array(position.count * 2);
    let found = false;
    for (let i = 0; i < position.count; i += 3) {
      n.fromBufferAttribute(normal, i); if (Math.abs(n.y) > 0.01) continue;
      const pane = panes.find((w) => n.dot(w.out) > 0.999 && [0, 1, 2].every((k) => {
        p.fromBufferAttribute(position, i + k).sub(w.at);
        return Math.abs(p.dot(w.out)) < ON_FACE && Math.abs(p.dot(w.along)) < w.w / 2 + ON_FACE && p.y > -ON_FACE && p.y < w.h + ON_FACE;
      }));
      if (!pane) continue; found = true;
      for (let k = i; k < i + 3; k++) {
        p.fromBufferAttribute(position, k).sub(pane.at);
        of.set([p.dot(pane.along) + pane.w / 2, p.y, pane.w, pane.at.y], k * 4); from.set([pane.at.dot(pane.along), pane.at.dot(pane.out)], k * 2);
      }
    }
    if (!found) continue;
    mesh.geometry.setAttribute('edenPane', new THREE.BufferAttribute(of, 4)); mesh.geometry.setAttribute('edenHome', new THREE.BufferAttribute(from, 2));
    mesh.material = withRooms(mesh.material);
  }
}
