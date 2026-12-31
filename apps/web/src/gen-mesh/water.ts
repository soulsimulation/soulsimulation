// Animated water for every water surface (rivers, lakes, ponds, the sea): a standard material
// whose normals ripple with two scrolling wave sets, plus a flow term along the uv's u axis for
// rivers (u = metres along the flow). Time comes from the clock in onBeforeRender, so no layer
// hook is needed; motion is a pure function of wall time (every viewer sees the same thing).
// Owner: L3. The entity layer can use `waterMaterial()` for lakes and the sea (patch 02).
import { GLINT_HUE } from '../light/glint-hue.ts';
import * as THREE from 'three';
import { shownTo } from '../atmosphere/sky-depth.ts';
import { detailFromTheStart } from '../light/WorldWaterDetail.ts';

const shared = { uTime: { value: 0 }, uViewEnd: { value: 1e9 } };
let last = -1;
/** #10836: a colour made no brighter than `most`, all three channels by one factor, none past 1. Limited channel by channel, an orange glint lost
 *  its red first, then its green, and drew as stripes of other hues. At uGlintHue 0 it is `most` itself, to the last bit. */
export const SAME_HUE_GLSL = `uniform float uGlintHue;
vec3 sameHue(vec3 c, vec3 most){ const vec3 eye = vec3(0.2126, 0.7152, 0.0722); if (uGlintHue <= 0.0) return most;
  return mix(min(c, most), c * min(min(1.0, dot(most, eye) / max(dot(c, eye), 1e-4)), 1.0 / max(max(c.r, max(c.g, c.b)), 1e-4)), uGlintHue); }`;
/** Advance the shared water clock (idempotent within a frame). */
export function tickWater(nowMs = performance.now()) { if (nowMs !== last) { last = nowMs; shared.uTime.value = nowMs / 1000; } }

const cache = new Map<string, THREE.MeshStandardMaterial>();
/** Where water that goes on past the view's end is let go (#10314, #10677), in parts of the distance to which things are shown: whole up to the
 *  first, gone at the second, short of where the camera cuts it off in a line. Never before the line of sight has left the
 *  sea bed drawn under it (`letGo`, a disc: middle and radius), whose round end would show through. */
export const LET_GO = [0.84, 0.99] as const;
/** #10526: how far the scene's air greys such water: as far as it greys the panorama that goes on behind it
 *  (scenery.mesh.ts, uNearCap), or a pale band of its own lay across the sea before the horizon. */
export const AIR_CAP_M = 2100;
const LET_GO_GLSL = `{ vec2 wo = cameraPosition.xz - uBed.xy, wr = vWaterWorld.xz - cameraPosition.xz; float wa = max(dot(wr, wr), 1.0), wb = dot(wo, wr), wd = length(vWaterWorld - cameraPosition);
  float bedEnd = (sqrt(max(wb * wb - wa * (dot(wo, wo) - uBed.z * uBed.z), 0.0)) - wb) / wa * wd;
  float wz = vViewPosition.z; bedEnd *= wz / wd;
  diffuseColor.a *= 1.0 - smoothstep(clamp(bedEnd, ${LET_GO[0]} * uViewEnd, 0.97 * uViewEnd), ${LET_GO[1]} * uViewEnd, wz); }`;
/** How little of its bed a far land's sea lets through (`sea.murk`): 1 none. */
export const seaMurk = (sea: { murk?: unknown }): number => (typeof sea.murk === 'number' ? Math.max(0.3, Math.min(1, sea.murk)) : 0.86);
export type SeaBed = { x: number; z: number; r: number };
/** `flow` m/s along +u (rivers), 0 for still water. `color` the deep tint. `letGo`: see LET_GO (waterMesh sets the view's end). */
export function waterMaterial(opts: { flow?: number; color?: string; opacity?: number; letGo?: SeaBed | null } = {}): THREE.MeshStandardMaterial {
  const flow = opts.flow ?? 0, color = opts.color ?? '#3a7ca8', opacity = opts.opacity ?? 0.8, bed = opts.letGo ?? null;
  const key = `${flow}|${color}|${opacity}|${bed ? `${bed.x} ${bed.z} ${bed.r}` : ''}`;
  const hit = cache.get(key); if (hit) return hit;
  // flowing water: a softer glint (no white glare bands at grazing angles)
  const m = new THREE.MeshStandardMaterial({ color, transparent: true, opacity, roughness: flow > 0 ? 0.34 : 0.18, metalness: flow > 0 ? 0.06 : 0.12, side: THREE.DoubleSide, depthWrite: false,
    forceSinglePass: true });   // seen from above and from below, never one side through the other: one pass, one program
  m.onBeforeCompile = (shader) => {
    shader.uniforms.uTime = shared.uTime;
    shader.uniforms.uGlintHue = GLINT_HUE;
    shader.uniforms.uFlow = { value: flow };
    shader.vertexShader = shader.vertexShader
      .replace('#include <common>', '#include <common>\nvarying vec2 vWaterUv;\nvarying vec3 vWaterWorld;\nattribute vec2 waterUv;')
      .replace('#include <begin_vertex>', '#include <begin_vertex>\nvWaterUv = waterUv;\nvWaterWorld = (modelMatrix * vec4(transformed, 1.0)).xyz;');
    shader.fragmentShader = shader.fragmentShader
      .replace('#include <common>', '#include <common>\nuniform float uTime;\nuniform float uFlow;\nvarying vec2 vWaterUv;\nvarying vec3 vWaterWorld;\nvec2 wv(vec2 p, vec2 d, float f, float s){ float ph = dot(p, d) * f + uTime * s; return d * cos(ph) * f; }\n' + SAME_HUE_GLSL)
      .replace('#include <normal_fragment_maps>', `#include <normal_fragment_maps>
      {
        vec2 p = uFlow > 0.0 ? vec2(vWaterUv.x - uTime * uFlow, vWaterUv.y) : vWaterWorld.xz;
        vec2 g = wv(p, normalize(vec2(1.0, 0.3)), 0.9, 1.3) * 0.05 + wv(p, normalize(vec2(-0.4, 1.0)), 1.7, 1.9) * 0.03 + wv(p, normalize(vec2(0.7, -0.8)), 3.1, 2.7) * 0.015;
        // still water calms with distance: far off, the three regular waves under a low sun read as a tiled grid of glints
        if (uFlow <= 0.0) g *= mix(1.0, 0.12, smoothstep(30.0, 110.0, length(vWaterWorld - cameraPosition)));
        if (uFlow > 0.0) g = g * 0.6 + vec2(sin(vWaterUv.x * 1.4 + sin(vWaterUv.y * 0.9) * 1.2 - uTime * uFlow * 1.7) * 0.012, 0.0); // ripples across the flow (no chevrons)
        vec3 wn = normalize(vec3(-g.x, 1.0, -g.y));
        normal = normalize((viewMatrix * vec4(wn, 0.0)).xyz);
      }`)
      // still water far off reads matte (old Eden's lakes): a mirror-smooth far lake under a bright dusk sky was a white sheet
      .replace('#include <roughnessmap_fragment>', '#include <roughnessmap_fragment>\n  if (uFlow <= 0.0) roughnessFactor = mix(roughnessFactor, 0.6, smoothstep(45.0, 150.0, length(vWaterWorld - cameraPosition)));')
      .replace('#include <color_fragment>', `#include <color_fragment>
      {
        vec2 p = uFlow > 0.0 ? vec2(vWaterUv.x - uTime * uFlow * 1.2, vWaterUv.y) : vWaterWorld.xz * 0.35;
        float a = sin(p.x * 1.3 + uTime * 0.7 + sin(p.y * 0.71 + uTime * 0.13) * 2.1);
        float b = sin(p.y * 1.1 - uTime * 0.5 + sin(p.x * 0.53 - uTime * 0.11) * 2.3);
        float sparkle = smoothstep(0.93, 1.0, a * b) * (0.5 + 0.5 * sin(p.x * 0.17 + p.y * 0.23));
        diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.86, 0.93, 0.97), sparkle * (uFlow > 0.0 ? 0.12 : 0.2));
        if (uFlow > 0.0) { float streak = smoothstep(0.75, 1.0, sin(p.x * 0.8 + sin(vWaterUv.y * 0.5 + p.x * 0.11) * 0.7)) * (0.6 + 0.4 * sin(vWaterUv.y * 1.3 + p.x * 0.07)); diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.7, 0.84, 0.9), streak * 0.06);
        } // soft broken streaks, not a W across the bed
      }`)
      // flowing water: cap the sun glint at a pale blue so a grazing view never reads as a white strip
      // still water: a low sun (a June dusk) lit every wave crest of the three-wave normal into a grid of white diamonds;
      // the glint is capped at a bright sky blue there (it still reads as sun on water, never as a white tiled patch)
      // W5: the cap comes before the fog, so it caps the glint, not the fog: after it, a far lake in rain or fog was
      // clamped back to blue-grey and drew as a flat unfogged quad while the land around it faded into the fog
      .replace('#include <fog_fragment>', '  gl_FragColor.rgb = min(gl_FragColor.rgb, uFlow > 0.0 ? sameHue(gl_FragColor.rgb, vec3(0.58, 0.74, 0.84)) : sameHue(gl_FragColor.rgb, mix(vec3(0.7, 0.8, 0.87), vec3(0.42, 0.56, 0.66), smoothstep(45.0, 150.0, length(vWaterWorld - cameraPosition)))));\n#include <fog_fragment>');
    if (!bed) return;
    shader.uniforms.uViewEnd = shared.uViewEnd; shader.uniforms.uBed = { value: new THREE.Vector3(bed.x, bed.z, bed.r) };
    shader.fragmentShader = shader.fragmentShader.replace('#include <common>', '#include <common>\nuniform float uViewEnd;\nuniform vec3 uBed;')
      .replace('#include <opaque_fragment>', LET_GO_GLSL + '\n#include <opaque_fragment>')
      .replace('#include <fog_fragment>', `#ifdef USE_FOG\n  { float air = fogDensity * min(vFogDepth, ${AIR_CAP_M}.0); gl_FragColor.rgb = mix(gl_FragColor.rgb, fogColor, 1.0 - exp(-air * air)); }\n#endif`);
  };
  m.customProgramCacheKey = () => `l3-water-${flow > 0 ? 'flow' : 'still'}${bed ? '-let-go' : ''}`;
  cache.set(key, m);
  return m;
}

/** Give a geometry the attribute the water shader reads (world xz for still water when none is set). */
export function setWaterUv(g: THREE.BufferGeometry, uv?: number[]) {
  if (!uv) { const p = g.attributes.position as THREE.BufferAttribute; uv = []; for (let i = 0; i < p.count; i++) uv.push(p.getX(i), p.getZ(i)); }
  g.setAttribute('waterUv', new THREE.Float32BufferAttribute(uv, 2));
}
/** A water mesh that keeps the shared clock moving while it is drawn. `of`: the name of what it will be part of. */
export function waterMesh(g: THREE.BufferGeometry, m: THREE.Material, name: string, of = ''): THREE.Mesh {
  if (!g.attributes.waterUv) setWaterUv(g);
  const mesh = new THREE.Mesh(g, m); mesh.name = name; mesh.userData.cameraTransparent = true; mesh.renderOrder = 2; detailFromTheStart(mesh, of);
  mesh.onBeforeRender = (_r, _s, camera) => { tickWater(); shared.uViewEnd.value = shownTo((camera as THREE.PerspectiveCamera).far); };
  return mesh;
}
