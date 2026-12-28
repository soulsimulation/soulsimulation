// Animated water for every water surface (rivers, lakes, ponds, the sea): a standard material
// whose normals ripple with two scrolling wave sets, plus a flow term along the uv's u axis for
// rivers (u = metres along the flow). Time comes from the clock in onBeforeRender, so no layer
// hook is needed; motion is a pure function of wall time (every viewer sees the same thing).
// Owner: L3. The entity layer can use `waterMaterial()` for lakes and the sea (patch 02).
import { GLINT_HUE } from '../glint-hue.ts';
import * as THREE from 'three';
import { shownTo } from '../atmosphere/sky-depth.ts';
import { browserQuality } from '../quality-tier.ts';
import { detailFromTheStart } from '../WorldWaterDetail.ts';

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
/** A phone keeps the sea's plain program: no calm water (7 to 10 sums of noise at every point), the same text as before it. A page without a screen (tests) counts as a computer. */
const onPhone = (): boolean => { try { return browserQuality().tier === 'phone'; } catch { return false; } };
/** How little of its bed a far land's sea lets through (`sea.murk`): 1 none. */
export const seaMurk = (sea: { murk?: unknown }): number => (typeof sea.murk === 'number' ? Math.max(0.3, Math.min(1, sea.murk)) : 0.86);
/** #10681: a sea that is shallow and still: `calm` 0 (as ever) to 1; `shallow` its colour where one still sees the bed.
 *  `without` (x0, z0, x1, z1): where another surface of the same sea lies, and this one is not drawn: two over each other hid the bed. */
export type SeaCalm = { calm: number; shallow: string; without?: readonly [number, number, number, number] };
export const seaCalm = (sea: { calm?: unknown; shallow?: unknown }): SeaCalm | null => (typeof sea.calm === 'number' && sea.calm > 0 && !onPhone() ? { calm: Math.min(1, sea.calm), shallow: typeof sea.shallow === 'string' ? sea.shallow : '#6f7a68' } : null);
export type SeaBed = { x: number; z: number; r: number };
/** `flow` m/s along +u (rivers), 0 for still water. `color` the deep tint. `letGo`: see LET_GO (waterMesh sets the view's end). `past`: a calm sea's
 *  other part, past the view's end: the air greys it as it does this part, or the sea has a line where the one goes over into the other. */
export function waterMaterial(opts: { flow?: number; color?: string; opacity?: number; letGo?: SeaBed | null; still?: SeaCalm | null; past?: boolean } = {}): THREE.MeshStandardMaterial {
  const flow = opts.flow ?? 0, color = opts.color ?? '#3a7ca8', opacity = opts.opacity ?? 0.8, bed = opts.letGo ?? null, still = opts.still ?? null, past = opts.past === true, phone = onPhone();
  const key = `${flow}|${color}|${opacity}|${bed ? `${bed.x} ${bed.z} ${bed.r}` : ''}${still ? `|${still.calm} ${still.shallow} ${still.without ?? ''}${past ? ' past' : ''}` : ''}`;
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
    if (still) calmWater(shader, still);
    // a calm sea carries both in one program, with or without a bed (#10723: each costs a first visit a sixth of a second behind the cover): no bed is one of no width, and no cap one past everything
    if (!bed && !still) return;
    shader.uniforms.uViewEnd = shared.uViewEnd; shader.uniforms.uBed = { value: bed ? new THREE.Vector3(bed.x, bed.z, bed.r) : new THREE.Vector3() };
    if (still) shader.uniforms.uAirCap = { value: bed || past ? AIR_CAP_M : 1e9 };
    shader.fragmentShader = shader.fragmentShader.replace('#include <common>', `#include <common>\nuniform float uViewEnd;\nuniform vec3 uBed;${still ? '\nuniform float uAirCap;' : ''}`)
      .replace('#include <opaque_fragment>', (still ? 'if (uBed.z > 0.0) ' : '') + LET_GO_GLSL + '\n#include <opaque_fragment>')
      // the scene's own air, only never thicker than AIR_CAP_M. It keeps three's line: the page's colour grade is in it and the look
      // hangs its distance air on it, and without them this sea met the lake inside the world in a straight edge
      .replace('#include <fog_fragment>', phone ? `#ifdef USE_FOG\n  { float air = fogDensity * min(vFogDepth, ${AIR_CAP_M}.0); gl_FragColor.rgb = mix(gl_FragColor.rgb, fogColor, 1.0 - exp(-air * air)); }\n#endif`
        : `#define vFogDepth min( vFogDepth, ${still ? 'uAirCap' : `${AIR_CAP_M}.0`} )\n#include <fog_fragment>\n#undef vFogDepth`);
  };
  m.customProgramCacheKey = () => `l3-water-${flow > 0 ? 'flow' : 'still'}${still ? '-calm/2' : bed ? '-let-go' : ''}`;
  cache.set(key, m);
  return m;
}

/** The water's edge on a still day: how far a point lies from where the water ends (`calmLine`, metres, + in the water). One clear line that breathes
 *  by a hand's width and laps by a few centimetres; along it a thread of glassy water, and on that thin foam, torn, with gaps as long as
 *  itself; above it dark wet sand that dries out in patches and still shines where the water has just been. No surf, no dried salt.
 *  Widths are measured across the shore, or a flat look along it makes a broad stripe of a thin line; what is finer than a pixel is its mean. */
const EDGE_GLSL = `
            #define calmBit(cell, seed) mix(0.5, calmNoise(vWaterWorld.xz / cell + seed).x, 1.0 - smoothstep(cell * 0.4, cell * 1.4, foot))
            { float bits = calmNoise(vWaterWorld.xz / 5.3 + 2.0).x, beat = uTime * 0.33 + 6.3 * calmNoise(vWaterWorld.xz / 27.0).x, big = calmBit(0.9, 11.0), mid = calmBit(0.12, 5.0), small = calmBit(0.022, 31.0), torn = big * 0.45 + mid * 0.55;
              float rim = 2.0 + 1.5 * (calmNoise(vWaterWorld.xz / 16.0 + 5.0).x - 0.5) + 0.8 * (bits - 0.5) + 0.3 * (big - 0.5) + 0.05 * (mid - 0.5) + 0.1 * sin(beat) + 0.03 * sin(beat * 3.7 + 9.0 * big);
              calmLine = mix(reach - rim, calmLine, smoothstep(5.0, 7.0, reach)); calmIn = smoothstep(-0.5 * across, 0.5 * across, calmLine);
              float dried = -calmLine + 0.8 * (bits - 0.5) + 0.7 * (mid - 0.5);
              calmWet = (1.0 - calmIn) * (1.0 - smoothstep(0.5, 1.0, dried)) * mix(1.0, smoothstep(0.22, 0.62, torn), smoothstep(0.15, 0.7, dried)) * smoothstep(0.0, 0.4, reach) * (1.0 - clamp(vWaterUv.y, 0.0, 1.0)) * uCalm;
              float fresh = 1.0 - smoothstep(0.0, 0.4, 0.4 * (big - 0.5) - calmLine), gaps = smoothstep(0.37, 0.5, bits * 0.55 + big * 0.45), wide = 0.008 + 0.05 * gaps * big * (0.2 + 1.6 * mid), at = abs(calmLine - 0.02 - 0.05 * (mid - 0.5) - 0.012 * (small - 0.5)),
              wetter = calmWet * fresh * (0.3 + 0.7 * smoothstep(0.25, 0.75, big * 0.7 + mid * 0.3));
              calmShore = mix(0.05 * calmWet + 0.3 * wetter, 1.0, calmIn); calmGlint = mix(0.16 * wetter, 1.0, calmIn);
              calmFoam = clamp((1.0 - smoothstep(wide * 0.4, wide + across, at)) * min(1.0, 2.0 * wide / across) * max(smoothstep(0.42, 0.56, torn) * gaps * (0.25 + 0.75 * smoothstep(0.3, 0.6, small)), 0.14), 0.0, 0.8) * uCalm; }
            #undef calmBit
`;

/** Metres from a lake's outline to where its water comes out of the ground: the bed falls away softly (the lake's `edge`), and until
 *  then it lies above the water and hides whatever is drawn there. The shore's drawing begins here, not at the outline. */
const BED_ABOVE_M = 3.3;
/** What makes it calm: no rolling waves and no white dashes, but breath-fine ripples in patches with smooth water between
 *  them; by the shore one sees the bed through it. Its corners carry how far the shore is (`shoreWater`; far off where none says so). */
function calmWater(shader: { uniforms: Record<string, THREE.IUniform>; fragmentShader: string }, of: SeaCalm) {
  shader.uniforms.uCalm = { value: of.calm }; shader.uniforms.uShallow = { value: new THREE.Color(of.shallow) }; shader.uniforms.uWithout = { value: new THREE.Vector4(...(of.without ?? [0, 0, 0, 0])) };
  const put = (a: string, b: string) => { if (!shader.fragmentShader.includes(a)) throw new Error(`water: no ${a.slice(0, 40)}`); shader.fragmentShader = shader.fragmentShader.replace(a, b); };
  put('#include <common>', `#include <common>
uniform float uCalm; uniform vec3 uShallow; uniform vec4 uWithout;
#define CALM_UP normalize((viewMatrix * vec4(0.0, 1.0, 0.0, 0.0)).xyz)   // not vNormal: the far land's sea is a face that looks down, drawn from both sides in one pass, and there it mirrored the whole sky
float calmRough = 0.0, calmWet = 0.0, calmShore = 1.0, calmLine = 0.0, calmIn = 1.0, calmFoam = 0.0, calmGlint = 1.0;
float calmHash(vec2 p){ p = fract(mod(p, 512.0) * vec2(0.1031, 0.1130)); p += dot(p, p.yx + 33.33); return fract((p.x + p.y) * p.x * 7.13 + p.y); }
vec3 calmNoise(vec2 p){ vec2 i = floor(p), f = fract(p), u = f * f * (3.0 - 2.0 * f), du = 6.0 * f * (1.0 - f); float a = calmHash(i), b = calmHash(i + vec2(1, 0)), c = calmHash(i + vec2(0, 1)), d = calmHash(i + vec2(1, 1));
  return vec3(a + (b - a) * u.x + (c - a) * u.y + (a - b - c + d) * u.x * u.y, du * (vec2(b - a, c - a) + (a - b - c + d) * u.yx)); }`);
  put('vec3 wn = normalize(', `float a1 = length(fwidth(p)), ruffled = mix(smoothstep(0.35, 0.7, calmNoise(p / vec2(90.0, 34.0) + uTime * 0.006).x), 0.43, smoothstep(60.0, 240.0, a1));   // far off a pixel holds many patches: their mean, not a lottery
        vec2 r1 = calmNoise(p * vec2(1.1, 1.9) + vec2(uTime * 0.35, uTime * 0.21)).yz * (1.0 - smoothstep(0.25, 0.9, a1)) + calmNoise(p * vec2(2.9, 4.6) - vec2(uTime * 0.5, uTime * 0.33)).yz * 0.6 * (1.0 - smoothstep(0.08, 0.3, a1));
        g = mix(g, r1 * (0.012 + 0.05 * ruffled), uCalm) * mix(0.15, 1.0, calmIn); calmRough = ruffled;
        vec3 wn = normalize(`);
  put('sparkle * (uFlow > 0.0 ? 0.12 : 0.2)', 'sparkle * (uFlow > 0.0 ? 0.12 : 0.2 * (1.0 - uCalm))');
  // the bed shows through the first metres and tints the next; a wavering line, not a painted one
  put('#include <roughnessmap_fragment>', '#include <roughnessmap_fragment>\n  roughnessFactor = mix(roughnessFactor, mix(0.2, 0.31, smoothstep(10.0, 400.0, length(vWaterWorld - cameraPosition))) + 0.2 * (1.0 - calmIn), uCalm);');
  put('// soft broken streaks, not a W across the bed', `// soft broken streaks, not a W across the bed
        if (all(greaterThan(vWaterWorld.xz, uWithout.xy)) && all(lessThan(vWaterWorld.xz, uWithout.zw))) discard;
        { float reach = max(vWaterUv.x - ${BED_ABOVE_M}, 0.0), foot = length(fwidth(vWaterWorld.xz)), across = fwidth(vWaterUv.x) + 0.004; calmLine = reach - 2.0; float up = smoothstep(25.0, 140.0, cameraPosition.y - vWaterWorld.y);
          if (reach < 7.0) {${EDGE_GLSL}          }
          float out0 = max(calmLine, 0.0), off = out0 + (calmNoise(vWaterWorld.xz / vec2(71.0, 47.0)).x - 0.5) * min(out0 * 0.7, 34.0) + (calmNoise(vWaterWorld.xz / 19.0 + 7.0).x - 0.5) * min(out0 * 0.5, 9.0);
          // from high above the shallows are a narrow seam, half the sea's own blue and half wet sand: at eye height's green and width, or in the sand's tone alone, they glow around the lake
          vec3 shoal = mix(uShallow * vec3(0.3, 0.44, 0.4), mix(diffuseColor.rgb, vec3(0.12, 0.115, 0.095), 0.5), up);
          float film = smoothstep(0.0, 2.4, off), lanes = mix(calmNoise(vWaterWorld.xz / vec2(420.0, 170.0) + 3.0).x, 0.5, smoothstep(300.0, 1200.0, foot)) * 0.65 + mix(calmNoise(vWaterWorld.xz / vec2(130.0, 60.0)).x, 0.5, smoothstep(100.0, 400.0, foot)) * 0.35;
          // water swallows red within a few metres, green next, blue last: over sand it turns to its own blue, and not by way of a green belt
          vec3 seen = exp(-off / (vec3(1.2, 1.6, 4.5) * mix(1.0, 0.6, up))) * (1.0 - clamp(vWaterUv.y, 0.0, 1.0));
          diffuseColor.rgb = mix(diffuseColor.rgb, mix(diffuseColor.rgb * (0.86 + 0.28 * lanes), shoal, seen), uCalm); diffuseColor.a *= mix(1.0, 0.42 + 0.58 * film, uCalm);
          // above the line only wet sand, dark: the ground itself, its grains and shells, shows through it as through the first metre of water
          diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.05, 0.043, 0.032), (1.0 - calmIn) * uCalm); diffuseColor.a = mix((0.6 - 0.4 * up) * calmWet, diffuseColor.a, mix(1.0, calmIn, uCalm));
          diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.70, 0.71, 0.67), calmFoam); diffuseColor.a = max(diffuseColor.a, calmFoam); calmShore *= 1.0 - calmFoam; }`);
  // only the sun and lamps are mirrored: the page's last light is a fill that stands in no sky (daylight.ts), and a ripple that threw it back was a pale patch half a metre wide
  put('#include <lights_physical_pars_fragment>', `#include <lights_physical_pars_fragment>
#if NUM_DIR_LIGHTS > 1
void calmDirect(const in IncidentLight l, const in vec3 at, const in vec3 n, const in vec3 v, const in vec3 cn, const in PhysicalMaterial m, inout ReflectedLight back) {
  vec3 was = back.directSpecular; RE_Direct_Physical(l, at, n, v, cn, m, back); vec3 up = CALM_UP;
  // a high sun looked down at: ripples of 9 degrees throw it up at one spot by the viewer's feet, torn white streaks on still water. A low sun's path stays
  back.directSpecular = mix(was, back.directSpecular, calmGlint * (1.0 - 0.9 * uCalm * smoothstep(0.45, 0.7, dot(l.direction, up)) * smoothstep(0.3, 0.55, dot(v, up)))); if (uCalm > 0.0 && dot(l.direction, directionalLights[NUM_DIR_LIGHTS - 1].direction) > 0.99999) back.directSpecular = was; }
#undef RE_Direct
#define RE_Direct calmDirect
#endif`);
  // a glint that grows bright softly: a plate with a hard rim is what a mere limit makes of it
  put('gl_FragColor.rgb = min(gl_FragColor.rgb, uFlow', 'float shine = max(gl_FragColor.r, max(gl_FragColor.g, gl_FragColor.b)), over = max(shine - 0.6, 0.0); vec3 soft = gl_FragColor.rgb * (min(shine, 0.6) + over / (1.0 + over * 3.4)) / max(shine, 1e-4); gl_FragColor.rgb = uCalm > 0.0 ? mix(min(gl_FragColor.rgb, vec3(0.7, 0.8, 0.87)), soft, uCalm) : min(gl_FragColor.rgb, uFlow');
  // no twinkling points (WorldWaterDetail.ts `waterGlitter`, 2 cm long, out to 70 m): on still water they read as crumbs
  put('#include <tonemapping_fragment>', '#define waterGlitter(w, n, eye, t) 0.0\n#include <tonemapping_fragment>');
  // the sky lies on it: seen flat it is nearly all sky, from above hardly any. The sky by the horizon has the colour of the scene's
  // haze, whatever the hour; a ruffled patch turns to the darker sky higher up, so wind shows as lanes
  put('#include <fog_fragment>', `#ifdef USE_FOG
  { float low = max(dot(CALM_UP, normalize(vViewPosition)), 0.0) + 0.02 + 0.05 * calmRough, sky = (0.02 + 0.9 * pow(1.0 - min(low, 1.0), 5.0)) * uCalm * calmShore;   // wet sand shines too, but less
    vec3 sun = reflectedLight.directSpecular; sun *= mix(0.55, 1.2, calmRough) / (1.0 + mix(1.4, 2.4, smoothstep(0.04, 0.2, low)) * max(sun.r, max(sun.g, sun.b)));   // the sun's path stays on it, broken by smooth water
    gl_FragColor.rgb = mix(gl_FragColor.rgb, min(fogColor * mix(vec3(1.0), vec3(0.66, 0.8, 0.93), smoothstep(0.03, 0.5, low)) + sun, 1.0), sky); gl_FragColor.a = mix(gl_FragColor.a, 1.0, sky); }
#endif
#include <fog_fragment>`);
}
type V2 = readonly [number, number];
const SHORE_AT = [0, 3, 9, 30, 110];
type Box = readonly [number, number, number, number];
/** Where a sea inside the world (its outline's box) gives way to the one beyond `world` (both x0, z0, x1, z1). A side that ends in the ground's
 *  outermost tile or past it goes on out there: a world whose ground has grown under its sea has the end of it in that tile. */
export function seaEnds(sea: Box, world: Box, tile = 64): [number, number, number, number] {
  return world.map((v, k) => ((k < 2 ? sea[k] - v : v - sea[k]) < tile ? sea[k] : v)) as [number, number, number, number];
}
/** Flat water in an outline whose corners say how far the shore is: strips along it, one surface beyond them. A side whose two ends
 *  lie outside `world` (x0, z0, x1, z1; or in its outermost tile, `seaEnds`) and on the outline's own box is no shore: there the outline is cut off and the water goes on. Any other
 *  side out there is a shore, with no bed over it: its corners count from where the ground inside would have let the water out. */
export function shoreWater(area: readonly V2[], world: readonly [number, number, number, number]): THREE.BufferGeometry {
  let turn = 0; area.forEach((a, i) => { const b = area[(i + 1) % area.length]; turn += a[0] * b[1] - b[0] * a[1]; }); const poly = turn > 0 ? [...area] : [...area].reverse(), n = poly.length;
  const out = ([x, z]: V2) => x < world[0] || z < world[1] || x > world[2] || z > world[3], xs = poly.map((p) => p[0]), zs = poly.map((p) => p[1]), ends = [[Math.min(...xs), Math.max(...xs)], [Math.min(...zs), Math.max(...zs)]],
    box: Box = [ends[0][0], ends[1][0], ends[0][1], ends[1][1]], to = seaEnds(box, world),
    cut = (a: V2, b: V2) => box.some((v, e) => v === to[e] && Math.abs(a[e % 2] - v) < 0.01 && Math.abs(b[e % 2] - v) < 0.01), shore = poly.map((a, i) => !cut(a, poly[(i + 1) % n]));
  const inward = poly.map((p, i): V2 => {   // to the middle between its two sides; where the shore ends, the strips end in a point
    const side = (k: number): V2 => { const a = poly[(k + n) % n], b = poly[(k + 1 + n) % n], l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1; return [-(b[1] - a[1]) / l, (b[0] - a[0]) / l]; };
    const was = shore[(i + n - 1) % n], is = shore[i]; if (!was || !is) return [0, 0];
    const a = side(i - 1), b = side(i), x = a[0] + b[0], z = a[1] + b[1], l = Math.hypot(x, z) || 1, k = Math.min(1.5, 2 / l); return [(x / l) * k, (z / l) * k];
  });
  // far in, the strips follow the shore's sweep and not its small points, or they would fold over each other in every little bay
  const swept = inward.map((v, i): V2 => { if (!v[0] && !v[1]) return v; let x = 0, z = 0; for (let k = -4; k <= 4; k++) { const o = inward[(i + k + n) % n]; x += o[0]; z += o[1]; } const l = Math.hypot(x, z) || 1; return [x / l, z / l]; });
  const at = (i: number, m: number): [number, number] => { const way = m > 24 ? swept : inward; return [poly[i][0] + way[i][0] * m, poly[i][1] + way[i][1] * m]; }, pos: number[] = [], uv: number[] = [], idx: number[] = [];
  // where the shore leaves this water for another surface, its shallow runs out over the last 200 m: the other one has none
  const side = poly.map((a, i) => { const b = poly[(i + 1) % n]; return Math.hypot(b[0] - a[0], b[1] - a[1]); }), toEnd = poly.map((_, i) => {
    const go = (step: 1 | -1) => { let m = 0; for (let k = 0, j = i; k < n && m < 200; k++) { const s = step > 0 ? j : (j + n - 1) % n; if (!shore[s]) return m; m += side[s]; j = (j + step + n) % n; } return 200; };
    return Math.min(go(1), go(-1));
  });
  const put = (p: V2, m: number, end = 0) => { pos.push(p[0], 0, p[1]); uv.push(m, end); return pos.length / 3 - 1; };
  const rows = SHORE_AT.map((m) => poly.map((_, i) => put(at(i, m), shore[i] || shore[(i + n - 1) % n] ? m + (out(poly[i]) ? BED_ABOVE_M : 0) : 999, 1 - toEnd[i] / 200)));
  for (let k = 1; k < rows.length; k++) for (let i = 0; i < n; i++) if (shore[i]) { const j = (i + 1) % n; idx.push(rows[k - 1][i], rows[k][i], rows[k - 1][j], rows[k - 1][j], rows[k][i], rows[k][j]); }
  const last = rows.at(-1)!, flat = last.map((v) => new THREE.Vector2(pos[v * 3], pos[v * 3 + 2]));
  const rest = last.map((v) => put([pos[v * 3], pos[v * 3 + 2]], uv[v * 2], uv[v * 2 + 1]));
  for (const [a, b, c] of THREE.ShapeUtils.triangulateShape(flat, [])) idx.push(rest[a], rest[c], rest[b]);
  const geo = new THREE.BufferGeometry(); geo.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); geo.setAttribute('normal', new THREE.Float32BufferAttribute(pos.map((_, i) => (i % 3 === 1 ? 1 : 0)), 3)); setWaterUv(geo, uv); geo.setIndex(idx); return geo;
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
