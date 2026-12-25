// #9997: another sky than the page's own. `kind` chooses; the colours by the sun's height are in ../sky/air.ts.
//
// The page draws its sky from a few numbers it sets every frame. This sets them again right after it, before the sky's light
// (environment.ts) and all that follows it read them. The page's weather is kept: clouds, rain and fog a creator asks for
// bring the page's own grey back.
import * as THREE from 'three';
import { NOISE_MAP } from '../../../atmosphere/chunks.ts';
import { ScaledNumber, TintedColor } from '../../../atmosphere/lighting.ts';
import type { SkyDome } from '../../../atmosphere/sky.ts';
import { clockMs, hash01 } from '../../../atmosphere/weather.ts';
import type { Daylight } from '../../../daylight.ts';
import { registerLookFrame, registerLookPatch } from '../registry.ts';
import { airNow, airOf, asBrightAs, luma, readAir, type SkyAir, type SkyKind } from '../sky/air.ts';
import { domeUniforms as drawn, drawAir, isFarLand, isSkyDome, lightFar } from '../sky/dome.ts';
import { SkyBands } from '../sky/bands.ts';
import { setAfter, setHigh } from '../sky/high.ts';
import { turning, turnSky, type Turning } from '../sky/moons.ts';
import { heightFor, readWeather, smooth, weatherNow } from '../sky/weather-now.ts';
import { tiered } from '../tiered.ts';

export const sky = {
  /** 'page': the page's own. 'mars-held': dust in the air, blue around a low sun. Or a table of one's own
   *  (../sky/air.ts). */
  kind: 'page' as SkyKind | SkyAir,
  /** The glow around the sun, its size, the ice, the moons and the finer stars. A phone has the colours alone. */
  drawn: tiered(true, false),
  /** How dense the high veil of ice is on a day that has one, 0 to 1, and the share of the time there is some. */
  ice: 0.45,
  iceTime: 0.12,
  /** A deeper and browner sky overhead, 0 to 1. The light on things stays. */
  high: 0,
  /** The glow that stays for more than an hour after sunset, bluish where the sun went down and dusty rose opposite, 0 to 1. The light on things stays. */
  after: 0,
  /** A few thin bands of ice and veils of dust low over the land, 0 to 1. That other ice makes way. */
  bands: 0,
  /** How plain the banks and the uneven haze of the dust are by day, 0 to 1. */
  dust: 1,
  /** Edges of the sun's shadows, times the page's own softness: light from a dusty sky comes from all around the sun. */
  soft: 1.35,
  /** How much of the sky's colour the page's plain fill light takes. */
  fill: 0.4,
  /** Where this sky is darker than the page's, as at dusk, the light it gives is raised, so that the ground and what stands on
   *  it stay as bright: 1 makes up for just what the sky lost, 0 for nothing. A lighter one, as at night, gives no more. */
  hold: tiered(2.4, 1.2),
};

type Dome = SkyDome['uniforms'];
type Held = { sun: TintedColor; hemi: TintedColor; fill: TintedColor; soft: ScaledNumber; turning: Turning };
const held = new WeakMap<THREE.Scene, Held>(), air = airNow(), weather = weatherNow();
const TURN = Math.PI * 2, hue = new THREE.Color(), grey = new THREE.Color(), NIGHT_FILL = new THREE.Color('#c4c5c9'), ICE = new THREE.Color('#e4ebf4'), at = new THREE.Vector4();

const hold = (light: Daylight): Held => ({ sun: new TintedColor(() => light.sun.color), hemi: new TintedColor(() => light.hemi.color), fill: new TintedColor(() => light.fill.color),
  soft: new ScaledNumber(() => light.sun.shadow.radius, (v) => { light.sun.shadow.radius = v; }), turning: turning() });
/** Only what the page does not set anew each frame has to be given back: its sky and its fog come fresh with the next one. */
function letGo(scene: THREE.Scene) {
  const h = held.get(scene); if (!h) return;
  held.delete(scene); h.sun.restore(); h.hemi.restore(); h.fill.restore(); h.soft.restore();
}
/** Ice in the high air: a slow wave over the world's days, above a mark that `share` of the time passes. */
export function iceAt(ms: number, share: number): number {
  const t = ms / (7 * 3600e3), i = Math.floor(t), v = hash01(i, 9997) + (hash01(i + 1, 9997) - hash01(i, 9997)) * smooth(0, 1, t - i);
  return share <= 0 ? 0 : smooth(1 - share, 1 - share * 0.6, v);
}

registerLookPatch({ id: 'sky', order: 300, uniforms: drawn, applies: (material, _object, { sky: k }) => k.drawn && airOf(k.kind) !== null && isSkyDome(material), patch: drawAir });
registerLookPatch({ id: 'sky-far', order: 300, uniforms: drawn, applies: (material, _object, { sky: k }) => k.drawn && airOf(k.kind) !== null && isFarLand(material), patch: lightFar });
let lift = 1;
/** The bands and veils, drawn once; null while no sky here has any. */
let bands: SkyBands | null = null;
const noBands = () => { bands?.dispose(); bands = null; };
registerLookFrame({
  id: 'sky-light', order: -45,   // right after the environment has set its strength anew, which also takes this back
  frame({ scene, record: { sky: k, environment } }) { if (environment.on && lift !== 1 && airOf(k.kind) !== null) scene.environmentIntensity *= lift; },
});
registerLookFrame({
  id: 'sky', order: -60,   // after the lights' strengths, before the sky's light is read
  // under the page's cover they are drawn in one go
  beforeLink({ renderer, record: { sky: k } }) { if (!k.drawn || k.bands <= 0 || airOf(k.kind) === null) return; (bands ??= new SkyBands()).step(renderer, NOISE_MAP.value, true); return noBands; },
  start: ({ scene }) => () => { lift = 1; letGo(scene); noBands(); },
  frame({ renderer, scene, light, record: { sky: k }, daylight }) {
    const own = airOf(k.kind), dome = (scene.userData.skyNow as (() => Dome | null) | undefined)?.() ?? null;
    if (!own || !dome || daylight === null) { lift = 1; letGo(scene); return; }
    let h = held.get(scene); if (!h) held.set(scene, h = hold(light));
    const fog = (scene.fog as THREE.FogExp2 | null)?.color ?? null, day = daylight, w = readWeather(dome, day, weather);
    const height = heightFor(w.sun, day); readAir(own, height, w.dust, air);
    // how much of this sky the weather leaves
    const clear = (1 - 0.75 * smooth(0.55, 1, w.cloud)) * (1 - smooth(0.2, 0.85, w.fog)) * (1 - 0.6 * w.rain), open = clear * (1 - smooth(0.45, 0.8, w.cloud));
    const low = 1 - smooth(3, 22, height);

    const was = luma(dome.uZenith.value) + luma(dome.uHorizon.value);
    dome.uZenith.value.lerp(air.zenith, clear); dome.uHorizon.value.lerp(air.horizon, clear); fog?.lerp(air.horizon, clear);
    const share = (luma(dome.uZenith.value) + luma(dome.uHorizon.value)) / Math.max(1e-5, was);
    lift = Math.min(2, 1 + (1 / Math.max(0.2, share) - 1) * (share < 1 ? k.hold : 1) * low);
    drawn.uAirFar.value = 1 + (Math.min(1, share) * 0.7 - 1) * low; // and behind the dust of a low sun, darker than the sky
    // no heaped clouds in fair weather; those of real weather take some of the air's colour
    const heaped = Math.max(smooth(0.4, 0.7, w.cloud), 1 - clear);
    dome.uCloud.value.x = heaped > 0 ? dome.uCloud.value.x * heaped : -1;
    if (heaped > 0) for (const c of [dome.uCloudLit.value, dome.uCloudShade.value]) c.lerp(asBrightAs(air.horizon, c, hue), 0.6 * clear);
    // the blue around a low sun, as the wide band the sky's light knows; the drawn sky has its true shape
    const band = air.glow * low * open;
    // a phone has no such shape: there the page's own is kept faint, or it is a pale patch in a grey sky
    dome.uDusk.value.set(air.around.r, air.around.g, air.around.b, k.drawn ? band : band * 0.4);
    dome.uSunColor.value.copy(air.near).multiplyScalar(k.drawn ? 1 : 1 - 0.65 * low); dome.uMoon.value.w = 0; dome.uBow.value.y = w.stars;

    // the lights, each as bright as the page has it
    const sun = h.sun.sample()!, hemi = h.hemi.sample()!, fill = h.fill.sample()!;
    h.sun.write(asBrightAs(grey.copy(sun).lerp(asBrightAs(air.light, sun, hue), clear), sun, hue));
    hue.copy(air.zenith).add(air.horizon); const l = luma(hue); hue.lerp(grey.setRGB(l, l, l), 1 - k.fill);
    asBrightAs(hue, hemi, grey); h.hemi.write(hue.copy(hemi).lerp(grey, clear).multiplyScalar(lift));
    asBrightAs(NIGHT_FILL, fill, grey); h.fill.write(hue.copy(fill).lerp(grey, 1 - day));
    h.soft.apply(1 + (k.soft - 1) * open * (1 + w.dust));

    if (!k.drawn) return;
    const { uAirAround: around, uAirNear: near, uAirSun: disc, uAirIce: ice, uAirDust: dust, uAirMoonNear: m1, uAirMoonFar: m2 } = drawn;
    around.value.set(air.around.r * air.glow * open, air.around.g * air.glow * open, air.around.b * air.glow * open, 1 / air.reach);
    near.value.set(air.near.r, air.near.g, air.near.b, (0.9 + 0.5 * low) * open * smooth(-6, 0, height));
    const ms = clockMs(light.clock), sky = ms !== null && turnSky(ms, h.turning, dome.uStarRot.value) ? open * (0.2 + 0.8 * (1 - day)) : 0;
    disc.value.set(low, 0.0098, ms === null ? 0 : k.ice * iceAt(ms, k.iceTime) * open * (1 - k.bands), w.stars);
    // round the sky once in 18 and in 27 hours: nobody sees that move, and no two hours are alike
    const hours = (ms ?? 0) / 3600e3; dust.value.set((hours / 18) % 1 * TURN, (hours / 27) % 1 * TURN, k.dust * open * (1 - w.dust) * smooth(-4, 8, height), 0);
    if (k.bands > 0) (bands ??= new SkyBands()).step(renderer, NOISE_MAP.value);
    setHigh(k.high * open * (1 - w.dust), (bands?.ready ? k.bands : 0) * open * (1 - w.dust), height, low, hours, air.horizon, air.near); setAfter(k.after * open * (1 - w.dust), dome.uSun.value);
    ice.value.copy(ICE).multiplyScalar(Math.min(1, 1.25 * luma(air.horizon) + 0.02));
    for (const [to, m] of [[m1, h.turning.near], [m2, h.turning.far]] as const) to.value.copy(at.set(m.x, m.y, m.z, sky * smooth(-0.01, 0.05, m.y)));
  },
});
