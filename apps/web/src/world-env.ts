// R4-LIVE: the living-world presentation of a god (new) world — its weather and time — read from the entity world's
// state (the god's `world` op; apps/server/src/god/world-env.ts is the setter). Presentation only.
import * as THREE from 'three';
import type { SetWeather } from './WorldAtmosphere.ts';
import { setWeatherInForce } from '@souls/world-compiler/weather-rules';
import { nightOf, setClockNight, setSkyPalette, worldSeconds } from './gen-mesh/motion.ts';
import { bulbSpacing, defLights, flickers, isStrand, lightPhase, nightLightStrength, PatternNightMap, OVER_FADE, poolBase, storeyLayers, strandBulbs, lightKey, paintOnlySources, publishedLights, setNightLightStrength, setUnderRoofs, sharedNightLights, worldNightBounds, type AuthoredLight, type NightBounds, type NightShare, type NightSource } from './WorldNightLights.ts';
import type { HaloSource } from './atmosphere/halos.ts';
import { WorldVisibilityInstances } from './WorldVisibilityInstances.ts';
import { isWorldNode, pinnedHour } from './v2-engine/pinned-hour.ts';
import { lightOn } from './gen-mesh/light-on.ts';
import { lampLights, lampLit, shareSpots } from './v2-engine/own-lights.ts';

type WorldStateLike = { weather?: { kind?: string; clouds?: number; rain?: number; wind?: number; fog?: number; intensity?: number; until?: number | null } | null } | null | undefined;

/** A picture's local time override, in minutes after midnight. Ordinary viewers ignore it. */
export function parseShotHour(search: string): number | null {
  const q = new URLSearchParams(search), hour = q.get('hour');
  if (!q.has('shot') || !hour || !/^([01]\d|2[0-3]):[0-5]\d$/.test(hour)) return null;
  return Number(hour.slice(0, 2)) * 60 + Number(hour.slice(3));
}
/** Keep the world's calendar date; replace only the presentation time. The streamed clock is never edited. */
/** A world's presentation calendar: `state.time.calendar` "MM-DD" replaces the clock's month and day (the year, hour and
 *  minutes stay), so the sky, sun path and dusk follow that season (Eden 2026: early June, so 19:00 is golden hour as on
 *  old /w/eden). Presentation only: the server clock and every schedule keep the world clock. */
export function calendarClock(clock: string | null, state: unknown): string | null {
  const cal = (state as { time?: { calendar?: unknown } } | null)?.time?.calendar;
  if (!clock || typeof cal !== 'string' || !/^(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])$/.test(cal) || !/^\d{4}-\d{2}-\d{2}T/.test(clock)) return clock;
  return `${clock.slice(0, 5)}${cal}${clock.slice(10)}`;
}
/** P7d: the world's clock when the server sent this page (apps/server/src/edge-snapshot.ts withWorldClock), as the naive
 *  local datetime the sky takes (a take's clock goes through shiftIso: no zone; the sun's position is NaN with one), or null. */
export function entryWorldClock(): string | null {
  const c = typeof window === 'undefined' ? null : (window as unknown as { __simWorldClock?: unknown }).__simWorldClock;
  return typeof c === 'string' ? c.match(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d{1,3})?/)?.[0] ?? null : null;
}
/** P7d: how many Souls the world had when the server sent this page (edge-snapshot.ts withWorldClock), or null when the page
 *  does not say. With Souls, LiveWorld stays in broadcast, which opens on the world's first landmark (WorldDirector's opening). */
export function entryWorldSouls(): number | null {
  const n = typeof window === 'undefined' ? null : (window as unknown as { __simWorldSouls?: unknown }).__simWorldSouls;
  return typeof n === 'number' && Number.isInteger(n) && n >= 0 ? n : null;
}
export function shotClockAt(clock: string | null, hour: number | null): string | null {
  if (hour === null || !clock || !Number.isInteger(hour) || hour < 0 || hour >= 1440 || !/^\d{4}-\d{2}-\d{2}T/.test(clock)) return clock;
  return `${clock.slice(0, 10)}T${String(Math.floor(hour / 60)).padStart(2, '0')}:${String(hour % 60).padStart(2, '0')}:00`;
}

/** The hour a creator stages the sky at (`god time HH:MM`, field 91 on the world's own node: µs after local midnight), in whole
 *  minutes, or null for the world's own time (`live`, or none). It is for the light and the sky alone: the world's clock goes on.
 *  Of now; a moment looked back to has the hour of its own time (v2-engine/pinned-hour.ts). Remembers which node is the world's. */
export function stagedHours(): (nodes: ReadonlyMap<string, object> | null) => number | null {
  let root = '';
  return (nodes) => {
    let world = nodes?.get(root);
    if (nodes && !isWorldNode(world)) { world = undefined; for (const [id, n] of nodes) if (isWorldNode(n)) { root = id; world = n; break; } }
    return pinnedHour(world);
  };
}

/** r2.1: `?shot=1` readiness waits for the first world clock to reach the lights. Takes (and so the clock) arrive a few
 *  hundred ms after the entity layer settles; until then the sky is the no-clock midday, so `look --views/--frames
 *  --hour 21` captured day in its first views. Resolves true once `hasClock()`, false after `timeoutMs` (a world
 *  without a clock still gets its picture) or on abort. */
export function whenShotClock(hasClock: () => boolean, { timeoutMs, signal, frame = (fn: () => void) => requestAnimationFrame(fn) }: { timeoutMs: number; signal?: AbortSignal; frame?: (fn: () => void) => unknown }): Promise<boolean> {
  const until = performance.now() + timeoutMs;
  return new Promise(resolve => {
    const check = () => { if (hasClock()) resolve(true); else if (signal?.aborted || performance.now() >= until) resolve(false); else frame(check); };
    check();
  });
}

/** The god's set weather, or null when the world follows the scheduled weather ('auto', the default, or a rain/storm
 *  past its end tick: WEATHER-RULES; `tick` NaN = unknown, trusts a stamped end). */
export function setWeatherOf(state: WorldStateLike, tick = NaN): SetWeather | null {
  const w = state?.weather;
  if (!w || !setWeatherInForce(w, tick)) return null;
  const n = (v: unknown, d: number) => (typeof v === 'number' && Number.isFinite(v) ? Math.max(0, Math.min(1, v)) : d);
  return { kind: w.kind!, clouds: n(w.clouds, 0.1), rain: n(w.rain, 0), wind: n(w.wind, 0.1), fog: n(w.fog, 0), intensity: n(w.intensity, 1) };
}

/** #10225: whether the page draws the living sky: a world's own in the past as live, but for an old recording that names no
 *  scenery (on plain ground); the old landscape's, which is drawn only live, live only. */
export const skyDrawn = (o: { god: boolean; expansion: boolean; past: boolean; scene: string | null }): boolean =>
  o.god ? o.scene !== 'history-unbound' : o.expansion && !o.past;

/** #10225: whether the sky is cut to the moment a frame shows, not eased to it: at each jump of the time shown, `seconds` of the
 *  world, while looking back and as the page comes back to live. A live world's own jumps still ease (clockEaser). */
export function momentCuts(jump = 5): (seconds: number, past: boolean) => boolean {
  let last = NaN, looked = false;
  return (seconds, past) => {
    const jumped = Math.abs(seconds - last) > jump, cut = jumped && (past || looked);
    last = seconds; looked = past || (looked && !jumped);
    return cut;
  };
}

/** The entity layer's world state (its model is private to the layer; read-only here). */
export const entityWorldState = (layer: unknown): WorldStateLike => (layer as { model?: { state?: WorldStateLike } | null }).model?.state ?? null;

/** The roof probe's and the lamps' rays go by the page's triangle cells (#9934). */
const RAYS = new WorldVisibilityInstances();
/** What keeps the rain off: a label or something the camera sees through doesn't. */
const shelters = (o: THREE.Object3D) => o.visible && !(o as THREE.Sprite).isSprite && !(o.userData as { cameraTransparent?: boolean }).cameraTransparent;
/** "Is this point under a god-built roof?" — one upward ray into the god's things, at most every 400 ms per point
 *  (rain, leaves and motes are camera-local: they must not fall through a ceiling). */
export class CoverProbe {
  private ray = new THREE.Raycaster();
  private up = new THREE.Vector3(0, 1, 0);
  private at = new THREE.Vector3(Infinity, 0, 0);
  private last = 0;
  private covered = false;
  // a camera for sprites (labels) in the god's layer: three's Sprite.raycast needs one; label hits are skipped below
  private roots: () => THREE.Object3D[];
  /** PERF-PASSES: when set, the objects worth casting at for an upward ray at (x, z) (WorldEntityLayer.coverCandidates:
   *  the layer's other groups and the things whose bounds cover the point) instead of the whole root (~9,000 objects on
   *  Eden 2026, every frame the camera moved more than a metre). Null falls back to the roots. */
  candidates: ((x: number, z: number) => THREE.Object3D[]) | null = null;
  constructor(roots: () => THREE.Object3D[]) { this.roots = roots; this.ray.far = 40; this.ray.camera = new THREE.PerspectiveCamera(); }
  test(x: number, y: number, z: number): boolean {
    const now = performance.now();
    if (now - this.last < 400 && this.at.distanceToSquared(_p.set(x, y, z)) < 1) return this.covered;
    this.last = now; this.at.set(x, y, z);
    this.ray.set(this.at, this.up);
    const roots = this.candidates ? this.candidates(x, z) : this.roots();
    this.covered = RAYS.meets(roots, this.ray, shelters);
    return this.covered;
  }
}
const _p = new THREE.Vector3();
/** One cover probe per root group, shared by everything that asks about the camera (the atmosphere's rain and motes,
 *  the sound's muffling): P1 phones - each asked its own probe, so the camera's upward ray into the whole layer (~9,000
 *  objects, several ms on a phone) ran twice; now the second asker within 400 ms and 1 m gets the same answer. */
const SHARED_COVER = new WeakMap<THREE.Object3D, CoverProbe>();
export function sharedCoverProbe(root: THREE.Object3D): CoverProbe {
  let p = SHARED_COVER.get(root);
  if (!p) SHARED_COVER.set(root, (p = new CoverProbe(() => [root])));
  return p;
}

// ---------------------------------------------------------------- the living view of a god world

type ModelLike = {
  entities: Map<string, { id: string; def: string; state?: Record<string, unknown>; in?: { parent: string } }>;
  resolvedDef(ref: string): { components?: { light?: AuthoredLight; lights?: AuthoredLight[] }; tags?: string[]; size?: { box?: readonly number[] };
    make?: { args?: { shapes?: readonly { kind?: string; at?: readonly number[]; glow?: number }[] } } } | undefined;
  worldPose(e: unknown): { x: number; y: number; z: number; yaw?: number; s?: number };
  readPass?<T>(fn: () => T): T;
  slotsOf?(e: unknown): readonly { id: string; kind?: string; p: readonly number[]; polygon?: readonly (readonly number[])[]; floor?: number }[];
  constants?: { extent?: number };
  ground?(): { extent?: readonly number[] };
  editSeq?: number;
};
type LayerLike = { active: boolean; groundAt(x: number, z: number): number | null; groundPeek?(x: number, z: number): number | null; lightCandidates?(): Iterable<{ id: string }> | null; group: THREE.Object3D; movingLights?():Iterable<string>; heldLamps?():Iterable<{ e: { id: string; def: string; state?: Record<string, unknown> }; def: object }>; lightObject?(id:string):THREE.Object3D|undefined; coverCandidates?(x: number, z: number): THREE.Object3D[];
  stirred?: { n: number; at: [number, number, number][] } };

type House = { id: string; x: number; y: number; z: number; s: number; yaw: number; reach: number; storeys: { y: number; x: number; z: number; hx: number; hz: number }[] };
/** #11630: the houses of a world and, for each floor with rooms, its height and the box round those rooms in the house's own
 *  directions. A lamp is not told by the world which house it stands in: a house is found by its place. `read` keeps what was
 *  read of a thing for as long as it stays the same. */
export function housesOf(m: Pick<ModelLike, 'entities' | 'resolvedDef' | 'worldPose' | 'slotsOf'>, read: WeakMap<object, House | null>, near: readonly { x: number; z: number }[]): House[] {
  const out: House[] = []; if (!m.slotsOf || !near.length) return out;
  for (const e of m.entities.values()) {
    let house = read.get(e);
    if (house === undefined) {
      const box = m.resolvedDef(e.def)?.size?.box; if (!box || box[1] < 2 || Math.max(box[0], box[2]) < 2) { read.set(e, null); continue; }
      const p = m.worldPose(e); if (!near.some((l) => Math.hypot(l.x - p.x, l.z - p.z) < HOUSE_REACH)) continue;
      const floors = new Map<number, House['storeys'][number] & { x1: number; z1: number }>(), s = p.s ?? 1; let slots: ReturnType<NonNullable<ModelLike['slotsOf']>> = []; try { slots = m.slotsOf(e); } catch { /* a thing that cannot be made has no rooms */ }
      for (const r of slots) if (r.kind === 'room' && r.polygon && r.floor !== undefined) for (const [px, pz] of r.polygon) {
        const a = r.p[0] + px, b = r.p[r.p.length - 1] + pz, f = floors.get(r.floor); if (!f) floors.set(r.floor, { y: r.p[1], x: a, x1: a, z: b, z1: b, hx: 0, hz: 0 }); else { f.x = Math.min(f.x, a); f.x1 = Math.max(f.x1, a); f.z = Math.min(f.z, b); f.z1 = Math.max(f.z1, b); }
      }
      const storeys = [...floors.values()].map((f) => ({ y: f.y * s, x: (f.x + f.x1) / 2 * s, z: (f.z + f.z1) / 2 * s, hx: (f.x1 - f.x) / 2 * s, hz: (f.z1 - f.z) / 2 * s }));
      read.set(e, house = storeys.length ? { id: e.id, x: p.x, y: p.y, z: p.z, s, yaw: p.yaw ?? 0, reach: Math.max(...storeys.map((f) => Math.hypot(f.x, f.z) + Math.hypot(f.hx, f.hz))), storeys } : null);
    }
    if (house) out.push(house);
  }
  return out;
}
const HOUSE_REACH = 60;
/** The outline of the storey a place stands on, its floor at `y`: null out of doors and beyond the outline (a balcony). */
export function storeyRoom(houses: readonly House[], x: number, y: number, z: number): NonNullable<NightSource['room']> | null {
  for (const h of houses) {
    const dx = x - h.x, dz = z - h.z; if (Math.hypot(dx, dz) > h.reach) continue;
    const c = Math.cos(h.yaw), d = Math.sin(h.yaw), lx = dx * c - dz * d, lz = dx * d + dz * c;
    for (const f of h.storeys) if (Math.abs(h.y + f.y - y) < 0.6 && Math.abs(lx - f.x) < f.hx && Math.abs(lz - f.z) < f.hz) return { x: h.x + f.x * c + f.z * d, z: h.z - f.x * d + f.z * c, hx: f.hx, hz: f.hz, yaw: h.yaw };
  }
  return null;
}
/** God worlds get Eden's living presentation: lamps that light at dusk with warm pools and halos, the sky, weather
 *  (scheduled, or the god's), and rain that stays out of god-built rooms. One per live view. */
/** W2 darker night: a pool's radius and its soft outer halo, per metre of light range (were 0.42 / 1.25: Eden 2026's 800
 *  lamps' halos summed into a wash that lit whole lawns; fires were 0.55). `?poolr=` / `?poolhalo=` are shot dials. */
const POOL_HALO = (() => { const v = typeof location !== 'undefined' ? Number(new URLSearchParams(location.search).get('poolhalo')) : NaN; return Number.isFinite(v) && v > 0 && v < 4 ? v : 0.4; })();
/** W2: a lamp pool's peak (was 1.2: pools saturated to full-day grass, lime discs at night). `?poollamp=` dial. */
/** W2: a lamp pool's peak (was 1.2: pools saturated to full-day grass, lime discs at night). `?poollamp=` dial. */
const POOL_LAMP = (() => { const v = typeof location !== 'undefined' ? Number(new URLSearchParams(location.search).get('poollamp')) : NaN; return Number.isFinite(v) && v > 0 && v < 4 ? v : 0.8; })();
const POOL_RADIUS = (() => { const v = typeof location !== 'undefined' ? Number(new URLSearchParams(location.search).get('poolr')) : NaN; return Number.isFinite(v) && v > 0 && v < 4 ? v : 0.3; })();
/** #10850: an open fire's pool (a hearth's and a torch's stay as they were), its size per metre of light range and its peak (was 0.4 / 0.4 / 1.1: a flat disc as bright as
 *  day, lime on grass): strongest within two metres, gone softly by about seven, dark between fires that stand apart.
 *  What a fire lights is a deeper colour than its flames are: with their own yellow, grass by a fire is green. */
const FIRE_RADIUS = 0.2, FIRE_HALO = 0.5, FIRE_PEAK = 0.7, FIRE_DEPTH = 1.75;
export function firelight(flames = '#ffb060'): string {
  const c = new THREE.Color(flames), most = Math.max(c.r, c.g, c.b) || 1, deep = (v: number) => most * (v / most) ** FIRE_DEPTH;
  return `#${c.setRGB(deep(c.r), deep(c.g), deep(c.b)).getHexString()}`;
}
/** #5904: a strand's per-bulb pool radius per metre its bulb hangs above the ground, its halo per metre of radius, and
 *  its band's peak against a lamp's; the light of a strand def that names none. */
const STRAND_RADIUS = 0.75, STRAND_HALO = 1.6, STRAND_PEAK = 1.4, STRAND_LIGHT: AuthoredLight = { color: '#ffd9a0', range: 4 };
/** #6672, #6678: a light standing on an upper storey (a holder, or a floor just under where it stands, more than this many
 *  metres above the ground) paints its pool on its storey's own layer of the night map, lighting only what is at or above
 *  its floor, never the rooms below through their ceilings. A light standing high with nothing under it (a tall street
 *  lamp, a pendant over open ground) lights the ground. */
const UPPER_STOREY = 2;
/** #12091: a small lamp lights the table it stands on and who sits there. The ground under it gets BELOW of that, and all of
 *  them together at most BELOW_MOST of a street lamp there: less than a metre from a campfire. */
const BELOW = 0.35, BELOW_MOST = 0.17;
const overBase = (foot: number, ground: number) => ground + Math.min(1.2, Math.max(OVER_FADE, foot - ground));
/** #6678: the floor is the lowest surface this far under where a light stands (a desk lamp's desk stands on it). */
const FLOOR_REACH = 1.2;
const STOREY_PROBE = new THREE.Raycaster(), DOWN = new THREE.Vector3(0, -1, 0);
/** #7613: the floor probes' time, ms: a scan probes the lights it has no floor for while this lasts, and the rest, with
 *  those to ask again (`askFloors`), are probed a few each frame for as long. Each probe casts at everything drawn round
 *  the light (on Eden 2026, about 360 lights standing high at 2 to 3 ms each): all in one scan, the page stood still
 *  about 1.1 s every 10 s. */
const FLOOR_BUDGET_MS = 3;
/** #9705: a floor is asked again when something near its light came to rest, was taken up or went (the layer's `stirred`).
 *  The safety net, for what tells nobody (a thing that never rests, a building site): each once in this time, spread evenly. */
const FLOOR_ROUND_MS = 300_000;
/** The floor under a light standing at (x, y, z): the lowest surface drawn (not the light itself) within FLOOR_REACH under
 *  it, when something is solid just under it (the floor or the furniture it stands on); else null. */
function floorUnder(roots: THREE.Object3D[], own: THREE.Object3D | undefined, x: number, y: number, z: number): number | null {
  if (!roots.length) return null;
  STOREY_PROBE.set(_p.set(x, y + 0.3, z), DOWN); STOREY_PROBE.far = 0.3 + FLOOR_REACH;
  let stands = false, floor = Infinity;
  RAYS.under(roots, STOREY_PROBE, shelters, (h) => {
    for (let o: THREE.Object3D | null = h.object; o; o = o.parent) if (o === own) return;
    if (h.point.y >= y - 0.3) stands = true;
    floor = Math.min(floor, h.point.y);
  });
  return stands ? floor : null;
}
type SkyModel = Pick<ModelLike, 'entities' | 'resolvedDef' | 'worldPose' | 'readPass' | 'constants'> & { ground?(): { waters?: { area?: [number, number][]; level?: number }[] } };
/** W2b: the balloons' loops ([cx, cz, rx, rz] × 4, or null for none) and the fog band ([x0, z0, x1, z1] over the largest
 *  water at least ~120 m across, and its level; or null). Loops spread over the bounds of the world's top-level things. */
export function skyThingsOf(m: SkyModel, balloons: unknown): { tracks: number[][] | null; band: number[] | null } {
  let x0 = Infinity, z0 = Infinity, x1 = -Infinity, z1 = -Infinity, has = false;
  const scan = () => { for (const e of m.entities.values()) {
    if ((e as { in?: { parent?: string } }).in?.parent !== 'world') continue;
    const d = m.resolvedDef(e.def); if (d?.tags?.includes('balloon')) has = true;
    if (d?.tags?.some((t) => /^(terrain|landform|ground|lake|sea|ocean|zone|land-use|boundary)$/.test(t))) continue;
    const p = m.worldPose(e); if (!Number.isFinite(p.x) || !Number.isFinite(p.z)) continue;
    x0 = Math.min(x0, p.x); x1 = Math.max(x1, p.x); z0 = Math.min(z0, p.z); z1 = Math.max(z1, p.z);
  } };
  if (m.readPass) m.readPass(scan); else scan();
  let tracks: number[][] | null = null;
  if (balloons !== false && (balloons === true || has) && Number.isFinite(x0)) {
    const cx = (x0 + x1) / 2, cz = (z0 + z1) / 2, w = Math.max(60, (x1 - x0) / 2), dd = Math.max(60, (z1 - z0) / 2), k = Math.min(1, Math.min(w, dd) / 250);
    tracks = [[cx - 0.35 * w, cz - 0.1 * dd, 70 * k, 40 * k], [cx + 0.3 * w, cz - 0.35 * dd, 55 * k, 35 * k], [cx - 0.05 * w, cz + 0.25 * dd, 24 * k, 20 * k], [cx + 0.15 * w, cz + 0.05 * dd, 60 * k, 50 * k]];
  }
  let band: number[] | null = null, best = 0;
  for (const wtr of m.ground?.().waters ?? []) {
    const a = wtr.area; if (!a || a.length < 3) continue;
    const xs = a.map((q) => q[0]), zs = a.map((q) => q[1]), bx0 = Math.min(...xs), bx1 = Math.max(...xs), bz0 = Math.min(...zs), bz1 = Math.max(...zs);
    const area = Math.abs(a.reduce((s, [px, pz], i) => { const [qx, qz] = a[(i + 1) % a.length]; return s + px * qz - qx * pz; }, 0)) / 2;
    if (Math.min(bx1 - bx0, bz1 - bz0) < 120 || area < 20000 || area <= best) continue;
    best = area; band = [bx0, bz0, bx1, bz1, wtr.level ?? 0];
  }
  return { tracks, band };
}
export class GodWorldLiving {
  /** Carries the god's lamps as `edenLightSources` for the atmosphere's halos and fireflies (found by its scene scan). */
  readonly group = new THREE.Group();
  private signature = '';
  private checkedAt = -Infinity;
  private checkedSource: {model:unknown;seq:unknown}|null = null;
  /** P1 phones: the light scan's inputs (the layer's model and its diff seq); unchanged inputs skip the scan. */
  private scanned: { model: unknown; seq: number; light: unknown; at: number } | null = null;
  private patterns: PatternNightMap | null = null;
  private patterned = false;
  private portable = new Map<string,{index:number;over?:number;halo:number;at:readonly number[]}[]>();
  private sourcePools:NightSource[]=[];
  private readonly houses=new WeakMap<object,House|null>();
  private sourceHalos:HaloSource[]=[];
  /** #9600: the published light each pool belongs to (its place in sourceHalos), or -1: a light nobody publishes. */
  private poolLights:number[]=[];
  /** Where each pool went in the painted map, or -1: the look's light volume shows its light. */
  private paintedAt:number[]=[];
  private paintedShare:NightShare|null=null;
  /** The height of each pool's own lamp, in the order of `sourcePools`; and whether the painted map has the bases the roof
   *  rule needs (`roofBases`): they are worked out at night only. */
  /** How high each pool's lamp hangs: at least a metre over its foot, so a lantern set down on a deck still lights that deck. */
  private poolTops:number[]=[];
  private based=false;
  /** Has the world a light on an upper storey? Null until every light's floor is known; once true it stays so for the visit. */
  private storeys:boolean|null=null;
  /** The lights standing high whose floor isn't known yet, undrawn and unlit ones too. Null until the first scan has listed them. */
  private waiting:Set<string>|null=null;
  private bounds:NightBounds|null=null;
  private moveVersion=0;
  private sourceScans=0;
  /** #7613: the floor under each light standing high (`floorUnder`), by light and place; those still to probe, or to
   *  probe again (`askFloors`), with the time the current pass may spend; whether a probe found a floor changed. */
  private floors = new Map<string, number | null>();
  private floorQueue = new Map<string, { id: string; x: number; y: number; z: number }>();
  private floorUntil = 0;
  /** #9705: the lights standing high, the longest unasked by the round first; the copy of the world they were asked in; the
   *  layer's `stirred` count up to which they were asked, and at the last frame; when the round last asked one. */
  private floorSpots = new Map<string, { id: string; x: number; y: number; z: number }>();
  private floorsOf: unknown = null;
  private stirAsked = 0;
  private stirSeen = 0;
  private roundAt = 0;
  private floorMoved = false;
  /** M01-style counter: floor probes run, for tests and the camera log. */
  floorProbes = 0;
  lightFrame(){return{portable:this.portable.size,scans:this.sourceScans,moves:this.group.userData.edenLightMoves??[],moveVersion:this.moveVersion,map:this.patterns?.inspect()??null};}
  private reduced = false;
  private clockless = false;
  lights = 0;
  /** M01 counter: full entity scans for lamp pools (each visits every placed entity). */
  scans = 0;
  // explicit fields (not parameter properties): lane bugs' tests load this file under Node's strip-only TypeScript
  private layer: LayerLike;
  private renderer?: THREE.WebGLRenderer;
  /** Look pass: pool radius scale and pool brightness at night (1, 1 = the 3.2 look). */
  private pools: { radius: number; gain: number; smallLamps?: boolean };
  constructor(layer: LayerLike, renderer?: THREE.WebGLRenderer, pools: { radius: number; gain: number; smallLamps?: boolean } = { radius: 1, gain: 1 }) {
    this.layer = layer; this.renderer = renderer; this.pools = pools;
    this.group.name = 'god-world lights (presentation)'; this.group.userData.cameraTransparent = true;
  }
  private readonly peek = (x: number, z: number) => this.layer.groundPeek ? this.layer.groundPeek(x, z) : this.layer.groundAt(x, z);
  /** The roof rule (UNDER_ROOF_GLSL) runs at night, in a world with no light on an upper storey. */
  private get roofed() { return nightLightStrength() > 0 && this.storeys === false; }
  /** Answers `storeys` once no light standing high waits for its floor any more; a strand never paints a storey's layer. */
  private judgeStoreys(m: ModelLike) {
    if (this.sourcePools.some((s) => s.layer && !s.over)) this.storeys = true;
    if (this.storeys !== null || !this.waiting) return;
    for (const key of this.floors.keys()) this.waiting.delete(key.slice(0, key.lastIndexOf('|', key.lastIndexOf('|', key.lastIndexOf('|') - 1) - 1)));
    for (const id of this.waiting) if (!m.entities.has(id)) this.waiting.delete(id);
    if (this.waiting.size || [...this.floorQueue.keys()].some((key) => !this.floors.has(key))) return;
    this.storeys = false; this.based = false;
  }
  /** Each pool's base for the roof rule, or null where it doesn't run. */
  private roofBases(): number[] | null {
    return this.roofed ? this.sourcePools.map((s, i) => s.over ? s.base! : poolBase(this.peek, s.x, s.z, s.base ?? 0, s.halo ?? s.radius, this.poolTops[i])) : null;
  }
  private get model(): ModelLike | null { return (this.layer as unknown as { model?: ModelLike | null }).model ?? null; }
  private portablePose(id:string){const o=this.layer.lightObject?.(id);return o?{x:o.position.x,y:o.position.y,z:o.position.z,yaw:o.rotation.y,s:o.scale.x}:null;}
  private movePortable(){
    const moves:{index:number;at:HaloSource}[]=[];let roofed:boolean|null=null;
    for(const id of this.layer.movingLights?.()??[]){const entries=this.portable.get(id),p=entries&&this.portablePose(id);if(!entries||!p)continue;
      const c=Math.cos(p.yaw),s=Math.sin(p.yaw);
      for(const e of entries){const [dx,dy,dz]=e.at,x=p.x+(dx*c+dz*s)*p.s,z=p.z+(-dx*s+dz*c)*p.s,y=p.y+dy*p.s,old=this.sourceHalos[e.halo],pool=this.sourcePools[e.index];
        if(!old||!pool||Math.abs(x-old[0])+Math.abs(y-old[1])+Math.abs(z-old[2])<.00001)continue;
        const base=(this.layer.groundPeek?.(x,z)??this.layer.groundAt(x,z))??0;
        const top=Math.max(y,p.y+1);pool.x=x;pool.z=z;pool.base=base;this.poolTops[e.index]=top;roofed??=this.roofed;
        this.patterns?.moveSource(this.paintedAt[e.index]??-1,x,z,roofed?poolBase(this.peek,x,z,base,pool.halo??pool.radius,top):base);
        const up=e.over===undefined?undefined:this.sourcePools[e.over];if(up){up.x=x;up.z=z;up.base=overBase(p.y,base);this.patterns?.moveSource(this.paintedAt[e.over!]??-1,x,z,up.base);}
        const at:HaloSource=[x,y,z,old[3],old[4],old[5],old[6],old[7]];this.sourceHalos[e.halo]=at;moves.push({index:e.halo,at});
      }
    }
    if(moves.length){this.group.userData.edenLightMoves=moves;this.group.userData.edenLightMoveVersion=++this.moveVersion;}
    return moves.length>0;
  }
  private probeFloor(id: string, x: number, y: number, z: number): number | null {
    this.floorProbes++;
    return floorUnder(this.layer.coverCandidates?.(x, z) ?? [this.layer.group], this.layer.lightObject?.(id), x, y, z);
  }
  /** The floor under a light standing high, as far as it is known: probed now while the scan's time lasts, else the last
   *  answer (none: the ground) until a frame's probe gives it. */
  private floorAt(id: string, x: number, y: number, z: number, used: Set<string>): number | null {
    const key = `${id}|${x.toFixed(3)}|${y.toFixed(3)}|${z.toFixed(3)}`; used.add(key);
    if (this.floors.has(key)) return this.floors.get(key)!;
    const spot = { id, x, y, z }; this.floorSpots.set(key, spot);
    if (performance.now() < this.floorUntil) { const f = this.probeFloor(id, x, y, z); this.floors.set(key, f); this.floorQueue.delete(key); return f; }
    this.floorQueue.set(key, spot);
    return null;
  }
  /** #9705: which floors to ask again: near what stirred up to the last frame (this frame's is not all in place yet), all
   *  of them in a new copy of the world or when more stirred than the layer keeps, and one of the round when its time comes. */
  private askFloors(nowMs: number) {
    const s = this.layer.stirred, from = this.stirAsked, to = this.stirAsked = this.stirSeen; this.stirSeen = s?.n ?? 0;
    if (this.model !== this.floorsOf || (s && s.n - from > 1024)) { this.floorsOf = this.model; for (const [key, q] of this.floorSpots) this.floorQueue.set(key, q); }
    else if (s) for (let i = from; i < to; i++) { const [x, z, r] = s.at[i % 1024]; for (const [key, q] of this.floorSpots) if (Math.hypot(q.x - x, q.z - z) < r + 0.1) this.floorQueue.set(key, q); }
    if (this.floorQueue.size || nowMs - this.roundAt < FLOOR_ROUND_MS / this.floorSpots.size) return;
    this.roundAt = nowMs;
    for (const [key, q] of this.floorSpots) { this.floorSpots.delete(key); this.floorSpots.set(key, q); this.floorQueue.set(key, q); break; }
  }
  /** A frame's share of the floors still to probe; when one changed, the next update scans again with it. */
  private probeFloors() {
    if (!this.floorQueue.size) return;
    const until = performance.now() + FLOOR_BUDGET_MS;
    for (const [key, q] of this.floorQueue) {
      this.floorQueue.delete(key);
      const f = this.probeFloor(q.id, q.x, q.y, q.z);
      if (!this.floors.has(key) || this.floors.get(key) !== f) { this.floors.set(key, f); this.floorMoved = true; }
      if (performance.now() >= until) break;
    }
    if (!this.floorQueue.size && this.floorMoved) { this.floorMoved = false; this.scanned = null; this.checkedAt = -Infinity; }
  }
  /** #11482: the palette the sky had at the moment looked back to (V2History `skyPalette`); null: the one of today, in the layer's state. */
  private palette: string | null = null;
  /** Every frame: lamps follow the world clock; the night map is repainted when the god's lights change (checked 2×/s). */
  update(nowMs: number, daylight: number | null, reducedMotion = false, palette: string | null = null) {
    if (!this.layer.active) { setClockNight(null); setSkyPalette(this.palette = null); return; }
    if (palette !== this.palette) { this.palette = palette; setSkyPalette(palette); this.checkedAt = -Infinity; }
    setClockNight(daylight === null ? null : 1 - Math.max(0, Math.min(1, daylight)));
    setNightLightStrength(daylight, this.pools.gain);
    const moved=this.movePortable();
    this.askFloors(nowMs); this.probeFloors();
    if (this.paintedShare !== sharedNightLights() && this.bounds) this.paint(nowMs, reducedMotion);
    // the first of the night: painted again only where a pool's base differs from the ground under its lamp
    if (this.bounds && !this.based && nightLightStrength() > 0) {
      this.based = true; setUnderRoofs(this.roofed);
      if (this.roofBases()?.some((b, i) => b !== (this.sourcePools[i].base ?? 0)) || (this.roofed && this.paintedShare?.pools.length)) this.paint(nowMs, reducedMotion);
    }
    if (this.patterns && this.renderer && (moved||(this.patterned&&(!reducedMotion || reducedMotion !== this.reduced)))) this.patterns.render(this.renderer, worldSeconds(nowMs / 1000), reducedMotion);
    this.reduced = reducedMotion;
    if (daylight !== null && this.clockless) { this.clockless = false; this.checkedAt = -Infinity; }
    // M01: only a lamp-relevant diff (the entity layer's lightSeq) skips the 2 Hz gate; other edits wait for it,
    // as before the contact lamps. A layer without lightSeq keeps the conservative per-diff refresh.
    const tracked=this.layer as unknown as {seq?:unknown;lightSeq?:unknown};
    const source={model:this.model,seq:typeof tracked.lightSeq==='number'?tracked.lightSeq:tracked.seq};
    const changed=source.model!==this.checkedSource?.model||source.seq!==this.checkedSource?.seq;
    if (nowMs - this.checkedAt < 500 && !changed) return;
    this.checkedSource=source; this.checkedAt = nowMs;
    // MARSLAND-FAR: the sky palette, for the atmosphere's scene scan (atmosphere/palettes.ts)
    this.group.userData.edenSkyPalette = palette ?? (entityWorldState(this.layer) as { sky?: { palette?: string } } | null)?.sky?.palette ?? null;
    this.group.userData.edenSkyMood = (entityWorldState(this.layer) as { sky?: { mood?: unknown } } | null)?.sky?.mood ?? null;   // #11569: its own colours, atmosphere/mood.ts
    const m = this.model; if (!m) return;
    this.skyThings(m);
    // P7b: before the first clock a world whose sky palette is not night shows no lamp pools, so the scan of every entity
    // (~0.14 s of a 4x phone) waits for the clock (a phone's early arrival draws the world before its first take)
    if (daylight === null && nightOf(m as unknown as Parameters<typeof nightOf>[0]) <= 0) { this.clockless = true; return; }
    // P1 phones: the model changes only with a world diff (the layer's seq) or a resync (a new model), so the scan of
    // every entity (~4,900 on Eden 2026, ~4% of a phone frame) runs only then (and every 10 s, to be safe)
    const seq = (this.layer as unknown as { seq?: unknown }).seq, s = this.scanned;
    if (typeof seq === 'number' && s && s.model === m && s.seq === seq && s.light === tracked.lightSeq && nowMs - s.at < 10_000) return;
    const usedFloors = new Set<string>();
    this.scanned = typeof seq === 'number' ? { model: m, seq, light: tracked.lightSeq, at: nowMs } : null;
    this.scans++;
    const sources: NightSource[] = [], tops: number[] = [], poolLights: number[] = [], upperPools: NightSource[] = [], marks: HaloSource[] = [], beacons: [number, number, number][] = [];
    this.sourceScans++;
    const portable=new Map<string,{index:number;over?:number;halo:number;at:readonly number[]}[]>();
    const candidates = (this.layer.lightCandidates?.() as Iterable<ModelLike['entities'] extends Map<string, infer E> ? E : never> | null | undefined) ?? m.entities.values();   // PERF-STREAM: the drawn things only under streaming
    const waiting = this.waiting ? null : new Set<string>(), visited = new Set<string>();
    // #12091: the small lamps (whose def names no light), and those lit in a hand, come last: where places are few
    // (atmosphere/halos.ts) none takes a street lamp's
    type Lit = ModelLike['entities'] extends Map<string, infer E> ? E : never;
    const large: [Lit, ReturnType<ModelLike['resolvedDef']>][] = [], small: typeof large = [], inHand = new Set<string>();
    // (`smallLamps` false, a phone: they light nothing, as before; their layer would take 12.6 MB of the card's memory)
    const lampOf = (def: (typeof large)[number][1]) => def && this.pools.smallLamps !== false ? lampLights(def) : null;
    for (const e of candidates) { const def = m.resolvedDef(e.def); (lampOf(def) ? small : large).push([e, def]); }
    if (this.pools.smallLamps !== false) for (const { e, def } of this.layer.heldLamps?.() ?? []) { inHand.add(e.id); small.push([e, def as (typeof large)[number][1]]); }
    this.floorUntil = performance.now() + FLOOR_BUDGET_MS;
    const few: NightSource[] = [], over: NightSource[] = [], below: NightSource[] = [], scan = () => { for (const [e, def] of large.concat(small)) {
      if (!lightOn(e.state)) continue; // switched off, or a fire or candle put out
      if (waiting) visited.add(e.id);
      const components = def?.components, lamp = lampOf(def), lights: readonly AuthoredLight[] = def && lamp ? lampLit(def, lamp, e.state) ? lamp.lights : [] : defLights(components);
      // W2: any lighthouse sweeps its beams at night from its lantern room (near the top of its box)
      if (def?.tags?.includes('lighthouse')) { const p = m.worldPose(e), h = (def.size?.box?.[1] ?? 16) * (p.s ?? 1); beacons.push([p.x, p.y + h * 0.83, p.z]); }
      const moving=inHand.has(e.id)||def?.tags?.includes('recorded-item')===true;
      // #5904: a strand whose def names no light of its own (a model with glowing bulbs) still lights its bulbs
      const strandDef = !moving && isStrand(e.def, def?.tags), own = lights.length || !strandDef ? lights : [STRAND_LIGHT];
      if (!own.length) continue;
      const p = (moving&&this.portablePose(e.id))||m.worldPose(e), yaw = p.yaw ?? 0, scale = p.s ?? 1, cos = Math.cos(yaw), sin = Math.sin(yaw);
      const fire = /fire|hearth|brazier|campfire|torch/.test(e.def);
      const open = fire && !/hearth|torch/.test(e.def); // #10850: a fire on the ground, out of doors
      const flame = flickers(e.def) || !!lamp?.parts.includes('flame'); // W2: fire pools and halos flicker (an authored pattern wins)
      // #5904: a strand lights the ground bulb by bulb: one pool under each bulb (the model's, else the def's light points)
      // (its pool is as wide as its bulb hangs high), with the colour, pattern and phase of its nearest light; neighbours merge
      // into one band, normalised by the bulb spacing so a strand peaks like a lamp whatever its bulb count
      const bulbs = strandDef ? strandBulbs(def, own, def?.size?.box) : [];
      const strand = bulbs.length >= 2;
      if (strand) {
        const spacing = bulbSpacing(bulbs) * scale;
        // the lights below that publish one, in order
        const publishes = def?.tags?.includes('neon') ? [] : lights.filter((l) => l.on !== false), first = marks.length;
        for (const b of bulbs) {
          let i = 0, best = Infinity;
          for (const [j, l] of own.entries()) { const d = l.at ? Math.hypot(b[0] - l.at[0], b[2] - l.at[l.at.length - 1]) : Infinity; if (d < best) { best = d; i = j; } }
          const light = own[i];
          if (light.on === false) continue;
          const dx = b[0] * scale, dz = b[2] * scale, x = p.x + dx * cos + dz * sin, z = p.z - dx * sin + dz * cos;
          const base = (this.layer.groundPeek ? this.layer.groundPeek(x, z) : this.layer.groundAt(x, z)) ?? 0;
          const radius = STRAND_RADIUS * Math.max(1.5, Math.min(6, (b[1] > 0.5 ? b[1] : 2.5) * scale)) * this.pools.radius;
          sources.push({ x, z, base, radius, intensity: POOL_LAMP * STRAND_PEAK * Math.min(1, spacing / (Math.sqrt(Math.PI) * radius)), color: light.color ?? '#ffe9c4', halo: radius * STRAND_HALO, pattern: light.pattern, phase: lightPhase(e.id, i, own.length, light.pattern) });
          tops.push(p.y + b[1] * scale);
          const n = publishes.indexOf(light); poolLights.push(n < 0 ? -1 : first + n);
        }
      }
      // on an upper storey: held by a thing standing that high (a lamp on an upstairs desk: the holder's feet are the
      // floor), or standing that high on a floor or thing drawn just under it; a light high up with nothing under it
      // lights the ground as before. An upper light's pool goes on its storey's layer, from its floor up (#6678).
      const ground = (this.layer.groundPeek ? this.layer.groundPeek(p.x, p.z) : this.layer.groundAt(p.x, p.z)) ?? 0;
      const holder = e.in && e.in.parent !== 'world' ? m.entities.get(e.in.parent) : undefined;
      const held = !moving && holder ? m.worldPose(holder).y : null;
      const floor = moving ? null : held !== null && held - ground > UPPER_STOREY ? held
        : p.y - ground > UPPER_STOREY ? this.floorAt(e.id, p.x, p.y, p.z, usedFloors) : null;
      const upper = floor !== null, seen = lamp && upper && !this.storeys && !upperPools.length; // #12091: a small lamp is no reason to take every roof out of the rule (`storeys`): upstairs it glows, and lights where the large ones do
      if (waiting && !upper && !moving && !strandDef && p.y - ground > UPPER_STOREY) waiting.add(e.id);
      for (const [i, light] of lights.entries()) {
        if (light.on === false) continue;
        const at = light.at, dx = (at?.[0] ?? 0) * scale, dz = (at?.[at.length - 1] ?? 0) * scale;
        const x = p.x + dx * cos + dz * sin, z = p.z - dx * sin + dz * cos;
        const base = (this.layer.groundPeek ? this.layer.groundPeek(x, z) : this.layer.groundAt(x, z)) ?? 0, range = Math.max(2, Math.min(14, light.range ?? 8));
        const pattern = light.pattern ?? (flame ? 'flicker' as const : undefined);
        const phase = lightPhase(e.id, i, lights.length, pattern);
        if (!strand && !seen) { const pool: NightSource = { x, z, base: upper ? floor : base, radius: range * (open ? FIRE_RADIUS : fire ? 0.4 : POOL_RADIUS) * this.pools.radius, intensity: open ? FIRE_PEAK : fire ? 1.1 : POOL_LAMP, color: open ? firelight(light.color) : light.color ?? '#ffe9c4', halo: range * (open ? FIRE_HALO : POOL_HALO) * this.pools.radius, pattern, phase }; const put = (s: NightSource) => { sources.push(s); tops.push(p.y + Math.max(1, (at?.length === 3 ? at[1] : 0.9 * (def?.size?.box?.[1] ?? 0)) * scale)); poolLights.push(def?.tags?.includes('neon') ? -1 : marks.length); };
          if (lamp && !upper) { const s: NightSource = { ...pool, base: overBase(p.y, base), over: true }; over.push(s); few.push(s); put(s); pool.intensity *= BELOW; below.push(pool); }
          else if (lamp || (components?.lights && range < 5)) few.push(pool);
          put(pool); if (upper) upperPools.push(pool); }
        // Soul Actions entry 33: a neon sign draws its own bloom, following each tube as it strikes (fx/neon.ts); its
        // lights are only the coloured pools on the ground
        if (!def?.tags?.includes('neon')) {
          marks.push([x, at ? p.y + (at.length === 3 ? at[1] * scale : 0) : upper ? floor : base, z, moving ? 'portable' : at ? (/torch/.test(e.def) ? 'torch' : 'festoon') : fire ? 'fire' : 'lamp', range / 8, pattern, phase, at || light.pattern || components?.lights ? light.color : undefined]);
          if(moving){const entries=portable.get(e.id)??[];entries.push({index:sources.length-1,...(lamp&&!upper?{over:sources.length-2}:{}),halo:marks.length-1,at:[at?.[0]??0,at?.length===3?at[1]:0,at?.[at.length-1]??0]});portable.set(e.id,entries);}
        }
      }
    } };
    // the first scan also lists the lights it passed over (undrawn or unlit), for the roof rule: once, and never again
    const listRest = () => { for (const e of m.entities.values()) {
      if (visited.has(e.id)) continue;
      const def = m.resolvedDef(e.def); if (!defLights(def?.components).length || isStrand(e.def, def?.tags) || def?.tags?.includes('recorded-item')) continue;
      const p = m.worldPose(e), ground = this.peek(p.x, p.z) ?? 0, holder = e.in && e.in.parent !== 'world' ? m.entities.get(e.in.parent) : undefined;
      if (holder && m.worldPose(holder).y - ground > UPPER_STOREY) { this.storeys = true; return; }
      if (p.y - ground > UPPER_STOREY) waiting!.add(e.id);
    } };
    const read = () => {
      scan(); if (waiting && !upperPools.length) listRest();
      const houses = housesOf(m, this.houses, upperPools); for (const pool of upperPools) { const room = storeyRoom(houses, pool.x, pool.base ?? 0, pool.z); if (room) pool.room = room; }
    };
    if (m.readPass) m.readPass(read); else read();
    if (waiting) this.waiting = waiting;
    for (const key of this.floors.keys()) if (!usedFloors.has(key)) { this.floors.delete(key); this.floorSpots.delete(key); this.floorQueue.delete(key); }
    storeyLayers(upperPools, undefined, over); shareSpots(few, 0.75 * POOL_LAMP); shareSpots(below, BELOW_MOST * POOL_LAMP); // #12091: a heap of lanterns is no floodlight
    const bounds = worldNightBounds(m.constants?.extent, m.ground?.().extent);
    const sig = JSON.stringify([sources, marks, bounds, beacons]);
    this.portable=portable;
    if (sig === this.signature) { this.judgeStoreys(m); return; }
    this.signature = sig; this.lights = sources.length;
    this.sourcePools=sources;this.poolTops=tops;this.sourceHalos=marks;this.poolLights=poolLights;this.bounds=bounds;
    this.group.userData.edenLightSources = marks;
    // #12119: every place with light, for Broadcast: those, and each bulb of a string, which has its pool on the ground and no light of its own
    this.group.userData.litPlaces = [...marks, ...sources.filter((_, i) => poolLights[i] === -1).map((s) => [s.x, s.base ?? 0, s.z, 'strand', .25])];
    this.group.userData.edenLighthouses = beacons;
    this.judgeStoreys(m);
    this.paint(nowMs, reducedMotion);
  }
  /** The painted map of these lights: all of them, but for those the look's light volume shows (#9600). */
  private paint(nowMs: number, reducedMotion: boolean) {
    const share = this.paintedShare = sharedNightLights(), bounds = this.bounds!;
    const bases = this.roofBases(); this.based = nightLightStrength() > 0; setUnderRoofs(!!bases);
    const pools = bases ? this.sourcePools.map((s, i) => ({ ...s, base: bases[i] })) : this.sourcePools;
    let painted = pools;
    this.paintedAt = painted.map((_, i) => i);
    if (share) {
      const held = new Set(publishedLights(this.group).filter((l) => share.held.has(lightKey(l))).map((l) => l.index));
      painted = [];
      pools.forEach((s, i) => { this.paintedAt[i] = held.has(this.poolLights[i]) ? -1 : painted.push(s) - 1; });
      for (const { y, ...pool } of share.pools) { const base = this.peek(pool.x, pool.z) ?? y; painted.push({ ...pool, base: bases ? poolBase(this.peek, pool.x, pool.z, base, pool.halo ?? pool.radius, y) : base }); }
    }
    this.patterned=painted.some(s => s.pattern && s.pattern !== 'steady');
    // #6678: upper storeys' layers are drawn by the pattern map only (the byte map holds one ground height per place)
    // #9600: so are the look's pools: one draw when they change, where the byte map takes the processor a whole repaint
    if (this.renderer && (this.patterned||this.portable.size>0||painted.some(s => s.layer)||!!share?.pools.length)) {
      this.patterns ??= new PatternNightMap(); this.patterns.setSources(painted, bounds);
      this.patterns.render(this.renderer, worldSeconds(nowMs / 1000), reducedMotion);
    } else { this.patterns?.dispose(); this.patterns = null; paintOnlySources(painted.filter((s) => !s.layer), bounds); }
  }
  private skyKey = '';
  /** W2b: drifting hot-air balloons (a world with balloons of its own, or `state.sky.balloons: true`; `false` = none) on
   *  loops over what the god built, and the sea fog band over its largest water. Recomputed only when the world changes. */
  private skyThings(m: ModelLike) {
    const sky = (entityWorldState(this.layer) as { sky?: { balloons?: unknown } } | null)?.sky;
    const key = `${m.editSeq ?? ''}:${m.entities.size}:${String(sky?.balloons)}`;
    if (key === this.skyKey) return; this.skyKey = key;
    const { tracks, band } = skyThingsOf(m as unknown as SkyModel, sky?.balloons);
    this.group.userData.edenBalloonTracks = tracks; this.group.userData.edenFogBand = band;
  }
  /** For the atmosphere: the god's weather (null = scheduled) and "under a roof" for camera-local rain. `then`: a past moment's
   *  weather, in place of the world's own now (#10225). */
  atmosphere(tick = NaN, then?: WorldStateLike): { weather: SetWeather | null; indoors: (x: number, y: number, z: number) => boolean } {
    const probe = sharedCoverProbe(this.layer.group); if (!probe.candidates && this.layer.coverCandidates) probe.candidates = this.layer.coverCandidates;
    return { weather: setWeatherOf(then === undefined ? entityWorldState(this.layer) : then, tick), indoors: (x, y, z) => this.layer.active && probe.test(x, y, z) };
  }
  dispose() { setClockNight(null); setSkyPalette(null); setUnderRoofs(false); this.patterns?.dispose(); this.patterns = null; this.group.removeFromParent(); }
}

// ---------------------------------------------------------------- broadcast: a god world's establishing views
type TourViewLike = { id: string; label: string; p: readonly [number, number, number]; target: readonly [number, number, number];
  /** Ground radius (m) around `target` that holds the whole landmark: Explore's picture of it slices this much. */
  radius?: number;
  /** A one-room building (a hall, a classroom): its picture is taken from this eye inside the room, at eye height,
   *  like the "Inside: …" room views; travel and the broadcast still use `p`/`target`. */
  inside?: { p: readonly [number, number, number]; target: readonly [number, number, number] } };
type ViewModel = {
  entities: Map<string, { id: string; name?: string; def: string; in: { parent: string }; shape?: { area?: [number, number][]; path?: [number, number][] } }>;
  resolvedDef(ref: string): { layer?: string; tags?: string[]; components?: { landform?: unknown }; make?: { kind?: string } } | undefined;
  footprint(e: unknown): { c: [number, number]; half: [number, number]; y0: number; y1: number }[];
  editSeq?: number;
};
const IGNORE_TAGS = /^(terrain|landform|ground|path|road|vegetation|tree|plant|flower|rock|creature|animal|flag|marker|lamp|light|zone|land-use|lake|sea|ocean|lawn|ground-paint|cover|ecology|boundary)$/;
/** A thing's name as a place label: "region-campus-library-annex" -> "Campus library annex", "eden-library-1" -> "Library". */
export function placeLabel(name: string): string {
  const t = name.replace(/^(?:(?:region|place|land|int|eden)-)+/, '').replace(/-1$/, '').replace(/[-_]+/g, ' ').trim() || name.replace(/[-_]+/g, ' ');
  return t.charAt(0).toUpperCase() + t.slice(1);
}
let viewsCache: { key: string; views: TourViewLike[] } | null = null;
type Box = { id: string; x0: number; z0: number; x1: number; z1: number; top: number };
/** Up to 12 establishing views of what the god built: named top-level things with some size (houses, plazas, a
 *  fountain, a tower), biggest first, each seen from a seeded side at a distance that frames it (Eden's broadcast
 *  holds these when nothing is happening, and tours them when nobody is here). Cached per edit. */
export function godTourViews(layer: unknown, groundAt: (x: number, z: number) => number | null, limit = 12): TourViewLike[] {
  const m = (layer as { model?: ViewModel | null }).model; if (!m) return [];
  const key = `${m.editSeq ?? ''}:${m.entities.size}`;
  if (viewsCache?.key === key) return viewsCache.views.slice(0, limit);
  const found: { v: TourViewLike; size: number; dist: number; a: number; box: Box }[] = [], boxes: Box[] = [];
  for (const e of m.entities.values()) {
    if (e.in.parent !== 'world' || !e.name || /^flag[-:]/.test(e.name)) continue;
    // a landform-only def (hill, cutting) is ground, not a landmark; a thing that also carves (a pool's basin) still is one
    const d = m.resolvedDef(e.def); if (!d || (d.components?.landform && (!d.make || d.make.kind === 'none')) || (d.tags ?? []).some((t) => IGNORE_TAGS.test(t))) continue;
    let x0 = Infinity, z0 = Infinity, x1 = -Infinity, z1 = -Infinity, top = 0, high = -Infinity;
    try { for (const b of m.footprint(e)) { const r = Math.hypot(b.half[0], b.half[1]); x0 = Math.min(x0, b.c[0] - r); x1 = Math.max(x1, b.c[0] + r); z0 = Math.min(z0, b.c[1] - r); z1 = Math.max(z1, b.c[1] + r); top = Math.max(top, b.y1 - b.y0); high = Math.max(high, b.y1); } } catch { continue; }
    if (e.shape?.area) for (const [x, z] of e.shape.area) { x0 = Math.min(x0, x); x1 = Math.max(x1, x); z0 = Math.min(z0, z); z1 = Math.max(z1, z); }
    if (!Number.isFinite(x0)) continue;
    const size = Math.max(x1 - x0, z1 - z0, top);
    if (Math.max(x1 - x0, z1 - z0) < 3) continue;  // a landmark has some ground to it (not a lamp-post or a sign)
    if (Math.max(x1 - x0, z1 - z0) > 150) continue; // nor is it a whole region (a sea, a district outline)
    const cx = (x0 + x1) / 2, cz = (z0 + z1) / 2, g = groundAt(cx, cz) ?? 0;
    const dist = Math.max(10, Math.min(70, size * 1.9 + 6)), a = ((hashStr(e.id) % 360) / 360) * Math.PI * 2;
    const ex = cx + Math.cos(a) * dist, ez = cz + Math.sin(a) * dist, eg = groundAt(ex, ez) ?? g;
    const ty = g + Math.min(top, 8) * 0.45;
    const box: Box = { id: e.id, x0, z0, x1, z1, top: Number.isFinite(high) ? Math.max(high, g + top) : g + top }; boxes.push(box); // top: the highest collider, not one storey's height
    const v: TourViewLike = { id: `god:${e.id}`, label: placeLabel(e.name), target: [cx, ty, cz], p: [ex, Math.max(eg + 2, ty) + dist * 0.38, ez], radius: Math.min(100, Math.hypot(x1 - x0, z1 - z0) / 2 + 1.5) };
    // a one-room building (a classroom hall) is pictured from inside its room, like the "Inside: …" cards (R42)
    const rm = m as ViewModel & Partial<RoomModel>;
    if (rm.slotsOf && rm.worldPose) { try { const rooms = rm.slotsOf(e).filter((r) => r.kind === 'room' && Array.isArray(r.polygon) && r.polygon.length >= 3);
      if (rooms.length === 1 && polygonArea(rooms[0].polygon!) >= 8) { const eye = roomEye(rm.worldPose(e), rooms[0], rooms[0].polygon!, groundAt); v.inside = { p: eye.p, target: eye.target }; } } catch { /* no slots: an outside view only */ } }
    found.push({ size, dist, a, box, v });
  }
  // the cache keeps up to 120 (Explore lists them all, searchable; the broadcast tour asks for 12). A part named after a
  // bigger landmark ("Courtyard house 4 kitchen" beside "Courtyard house 4") is the same place: listed once.
  const sorted = found.sort((a, b) => b.size - a.size), kept: TourViewLike[] = [];
  for (const f of sorted) { const l = f.v.label.toLowerCase(); if (kept.some((k) => l.startsWith(k.label.toLowerCase() + ' '))) continue; kept.push(f.v); if (kept.length >= 120) break; }
  // the side a view looks from: the seeded one unless taller things stand between it and the landmark (a little café
  // behind a three-storey office); then the clearest of eight sides
  for (const v of kept) { const f = found.find((x) => x.v === v)!; const [cx, ty, cz] = v.target; let best = f.a, bestHits = Infinity;
    for (let k = 0; k < 8 && bestHits > 0; k++) { const a = f.a + (k * Math.PI) / 4, ex = cx + Math.cos(a) * f.dist, ez = cz + Math.sin(a) * f.dist, ey = (groundAt(ex, ez) ?? 0) + 2 + f.dist * 0.38;
      const bx0 = Math.min(ex, cx), bx1 = Math.max(ex, cx), bz0 = Math.min(ez, cz), bz1 = Math.max(ez, cz);
      const near = boxes.filter((b) => b !== f.box && b.x1 > bx0 && b.x0 < bx1 && b.z1 > bz0 && b.z0 < bz1);
      let hits = 0; for (let t = 0.2; t < 0.95; t += 0.1) { const x = ex + (cx - ex) * t, z = ez + (cz - ez) * t, y = ey + (ty - ey) * t; for (const b of near) if (x > b.x0 && x < b.x1 && z > b.z0 && z < b.z1 && b.top > y) hits++; }
      if (hits < bestHits) { bestHits = hits; best = a; } }
    if (best !== f.a) { const ex = cx + Math.cos(best) * f.dist, ez = cz + Math.sin(best) * f.dist, eg = groundAt(ex, ez) ?? 0; v.p = [ex, Math.max(eg + 2, ty) + f.dist * 0.38, ez]; } }
  const views = kept;
  viewsCache = { key, views };
  return views.slice(0, limit);
}
type RoomModel = ViewModel & {
  worldPose(e: unknown): { x: number; y: number; z: number; yaw?: number; s?: number };
  slotsOf(e: unknown): { id: string; kind: string; p: number[]; polygon?: [number, number][]; label?: string; floor?: number }[];
};
let roomsCache: { key: string; views: TourViewLike[] } | null = null;
/** M2 (lane M): "go inside" views for visitors — one per labelled room of a named building (Mars: the working kitchen,
 *  the dining hall, Mimos's rooms), from the rooms' own polygons: the camera stands near one end of the room at eye
 *  height and looks down its long side. Rooms under 8 m² (a shower bay) are left out; at most 16. Explore lists them
 *  after the establishing views. Cached per edit. */
export function godRoomViews(layer: unknown, groundAt: (x: number, z: number) => number | null): TourViewLike[] {
  const m = (layer as { model?: RoomModel | null }).model; if (!m || typeof m.slotsOf !== 'function') return [];
  const key = `${m.editSeq ?? ''}:${m.entities.size}`;
  if (roomsCache?.key === key) return roomsCache.views;
  const views: TourViewLike[] = [];
  const named = [...m.entities.values()].filter((e) => e.in.parent === 'world' && e.name).sort((a, b) => a.name!.localeCompare(b.name!));
  for (const e of named) {
    let slots: ReturnType<RoomModel['slotsOf']>; try { slots = m.slotsOf(e); } catch { continue; }
    const pose = m.worldPose(e);
    for (const r of slots) {
      if (r.kind !== 'room' || !Array.isArray(r.polygon) || r.polygon.length < 3 || views.length >= 16) continue;
      const poly = r.polygon, area = polygonArea(poly);
      if (area < 8) continue;
      const { p: eye, target, half } = roomEye(pose, r, poly, groundAt);
      const spoken = (t: string) => t.replace(/[-_]+/g, ' ').trim();
      const label = (r.label ? r.label.split('(')[0].trim() : '') || `${spoken(e.name!)} ${spoken(r.id)}`;
      if (views.some((v) => v.label.toLowerCase() === `inside: ${label}`.toLowerCase())) continue;
      views.push({ id: `room:${e.id}:${r.id}`, label: `Inside: ${label}`, p: eye, target, radius: Math.max(2, half) });
    }
  }
  roomsCache = { key, views };
  return views;
}
type RoomSlot = ReturnType<RoomModel['slotsOf']>[number];
/** The eye a room is seen from: near one end of its long side at eye height, looking down it towards the building's middle. */
function roomEye(pose: ReturnType<RoomModel['worldPose']>, r: Pick<RoomSlot, 'p'>, poly: [number, number][], groundAt: (x: number, z: number) => number | null) {
  const yaw = pose.yaw ?? 0, sc = pose.s ?? 1, c = Math.cos(yaw), s = Math.sin(yaw);
  const toWorld = (x: number, z: number): [number, number] => [pose.x + x * sc * c + z * sc * s, pose.z - x * sc * s + z * sc * c];
  const xs = poly.map((q) => q[0]), zs = poly.map((q) => q[1]), cx = (Math.min(...xs) + Math.max(...xs)) / 2, cz = (Math.min(...zs) + Math.max(...zs)) / 2;
  const alongX = Math.max(...xs) - Math.min(...xs) >= Math.max(...zs) - Math.min(...zs), half = (alongX ? Math.max(...xs) - Math.min(...xs) : Math.max(...zs) - Math.min(...zs)) / 2;
  const at = (k: number): [number, number] => toWorld(r.p[0] + cx + (alongX ? k * half : 0), r.p[2] + cz + (alongX ? 0 : k * half));
  // stand at the end farther from the building's origin, so the view looks in towards the building's middle
  const far = (k: number) => { const q = at(k); return Math.hypot(q[0] - pose.x, q[1] - pose.z); }, k0 = far(-0.78) >= far(0.78) ? -1 : 1;
  const [ex, ez] = at(0.78 * k0), [tx, tz] = at(-0.6 * k0), base = (groundAt(pose.x, pose.z) ?? pose.y) + (r.p[1] ?? 0) * sc;
  return { p: [ex, base + 1.65, ez] as const, target: [tx, base + 1.05, tz] as const, half };
}
function polygonArea(poly: [number, number][]) { return Math.abs(poly.reduce((a, [x0, z0], i) => { const [x1, z1] = poly[(i + 1) % poly.length]; return a + x0 * z1 - x1 * z0; }, 0)) / 2; }
function hashStr(s: string) { let h = 2166136261; for (let i = 0; i < s.length; i++) { h ^= s.charCodeAt(i); h = Math.imul(h, 16777619); } return h >>> 0; }
