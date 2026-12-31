// Stage 4 (#4176): things' state and the weather of a world the new engine runs, on the old page. The old page draws
// Eden's things from its entity layer (WorldEntityLayer: a snapshot, then `world-diff` edge messages); a door's leaf
// turns with its entity's `state.open`, a lamp lights and a fire burns with `state.on` or `state.lit`
// (gen-mesh/vocab-look.ts, world-env.ts), a basket fills with `state.fruit`: each thing's kind state fields (its
// `content/kinds` entry's, by number) are named by its entry and given to its old def by the def's own keys
// (`drawnState`: an entry's `lit` is an older def's `on`), and the sky's weather is the layer's `state.weather`
// (world-env.ts setWeatherOf). This module keeps what the v2 stream says
// of them (the reader worker's node records: a thing's kind state fields, the world node's sky fields) and, when the
// layer draws something else, makes the one `world-diff` that brings it to v2's state. Nothing here draws; the layer
// does, as it draws any diff. The world's clock (calendar fields 60, 61) already rides the chunks (bridge.ts datetime).
// A thing a Soul sets down elsewhere (B2-2: its node's parent or place changed since the stream first showed it, or,
// before the page opened, its first place is not where the captured scene has it) is moved to where v2 has it: an upsert at its world pose, which the layer eases there as it eases any moved thing. A
// thing in a body's hand is not: the bodies' adapter draws what is held, so the layer's copy is removed while it is
// held (a book picked up from a table is not also drawn on the table), and drawn again, where v2 has it, once it is
// set down. A thing the stream no longer holds (eaten, put away) is removed from the layer too.
import { TICK_US } from './takes.ts';
import { earlyIn } from './source/early-rows.ts';
import { KIND_COVER, KIND_SLOTS } from './source/kind-bounds.ts';
import type { BodyPlace } from './take-bodies.ts';
import { deckSlide, forgetText, showText } from '../gen-mesh/kits/slide.ts';
import { GROUND_PALETTES } from '@souls/ground';
import { madeOf, placeRows, withAreas } from '../gen-mesh/own-ground.ts';
import { setWeatherRule } from './weather-rule.ts';

/** The reader's node record, the fields read here (v2/web/src/source/source.ts NodeRec). */
type NodeLike = { id: string; kind: string; parent: string | null; scale?: number; origin?: string; sky?: Record<number, unknown>; fields?: Record<number, unknown>;
  tint?: [string, number][]; weathered?: number[]; slot?: number | null; pos?: [number, number, number]; rot?: [number, number, number, number]; soul?: string | null; slots?: number[][];
  texts?: Record<number, string | null>; groundPalette?: string; tiles?: unknown; far?: unknown; gone?: true;
  def?: string; defines?: string; entry?: Uint8Array; params?: unknown; outline?: unknown; line?: unknown; lineWidth?: unknown; ownColours?: unknown };
type Msg = { t: 'part'; p: { nodes: NodeLike[]; removed: string[] } } | { t: 'snapshot'; s: { nodes: NodeLike[]; removed: string[] } } | { t: string };

/** A content kind's state fields a look can read, by the entry's own name (`lit`, `on`, `open`, `fruit`): its field
 *  number `n`, its type, its default (a bool as 0 or 1; what a node that never set it holds) and an enum's values
 *  (the build's `kind-state.json` from `content/kinds`: kind-bounds.ts). */
export type KindFields = Record<string, [n: number, type: string, dflt?: number | string | null, values?: string[], slide?: number]>;
/** Without the build's table (tests, a page built before it): doors, lamps, fires and a radio. */
const FALLBACK: Record<string, KindFields> = {
  door: { open: [6, 'bool'] },
  bollard_light: { on: [28, 'bool'] }, desk_lamp: { on: [28, 'bool'] }, pendant: { on: [28, 'bool'] }, lamp_post: { on: [28, 'bool'] },
  string_lights: { on: [28, 'bool'] }, twinkle_lights: { on: [28, 'bool'] }, floor_lamp: { level: [28, 'int'] }, crank_lamp: { on: [29, 'bool'] },
  oil_lantern: { lit: [29, 'bool'] }, candle: { lit: [28, 'bool'] }, candle_stand: { lit: [28, 'bool'] }, campfire: { lit: [28, 'bool', 0] },
  // R3: a radio, on and its station (`content/kinds/music/radio.json`), which the old page's sound and dial read.
  radio: { on: [28, 'bool'], station: [29, 'enum'] },
};
/** The build's table by plain kind name (`eden:campfire` and `mars:campfire` are both `campfire`'s; the full name wins). */
const byPlain = (kinds: Record<string, KindFields>) => {
  const out: Record<string, KindFields> = {};
  for (const [k, f] of Object.entries(kinds)) { const p = k.split(':').pop()!; if (!out[p] || k.startsWith('eden:')) out[p] = f; }
  return out;
};
/** The content kinds' state fields the page names things' fields by (`setKindFields`); until they are here, FALLBACK. */
let TABLE: Record<string, KindFields> = {}, PLAIN: Record<string, KindFields> = {};
/** The build's table of each content kind's state fields, once fetched (use-v2-souls.ts). */
export function setKindFields(t: Record<string, KindFields>): void { TABLE = t; PLAIN = byPlain(t); }
/** The table in use, a new object when another has come: what was read by the old one is read again (creator-kinds.ts). */
export const kindFieldsNow = (): object => TABLE;
/** import-eden's field 27: the entry a thing borrows (a Mars chair is an `eden:chair`). */
const F_ENTRY = 27;
/** E6's weather fields (v2/web/src/sky/record.ts F): the kind, cloud, rain and wind 0 to 100, the next change (µs). */
const F_WEATHER = 75, F_CLOUD = 76, F_RAIN = 77, F_WIND = 78, F_WEATHER_NEXT = 79, F_DAY = 60, F_LIGHT = 70;
/** A world's own colours (#11569, atmosphere/mood.ts), and the fog of a creator's weather: `[0 to 100, that weather's end]`. */
const F_MOOD = 176, F_FOG = 178;
/** #3695: the creator's last lightning strike, `[x mm, z mm, world µs]` (the panel's Lightning, the agent's `strike`). */
const F_STRIKE = 69;
/** While it snows (#11832) `rain` is how much snow falls. */
const KINDS = new Set(['clear', 'cloudy', 'rain', 'wind', 'fog', 'storm', 'snow']);

const whole = (v: unknown): number | null => (typeof v === 'number' && Number.isFinite(v) ? v : typeof v === 'bigint' ? Number(v) : typeof v === 'boolean' ? (v ? 1 : 0) : null);
const plainName = (k: string) => k.split('@')[0].split(':').pop() ?? '';

/** R4 (0.134): a creator's tint as the entity's `state.tint` (gen-mesh/vocab-look.ts draws it): `#rrggbb` for the whole
 *  thing, then `<part>=#rrggbb` for each part, space-separated; '' once undone (no tint); undefined when the thing was
 *  never recoloured, so its state is left as the layer has it. */
export function tintState(rows: [string, number][] | undefined): string | undefined {
  if (!rows) return undefined;
  const hex = (c: number) => '#' + (c >>> 0).toString(16).padStart(6, '0').slice(-6);
  const whole = rows.filter(([p]) => p === 'tint:whole').map(([, c]) => hex(c));
  const parts = rows.filter(([p]) => p.startsWith('part:')).map(([p, c]) => `${p.slice(5)}=${hex(c)}`);
  return [...whole, ...parts].join(' ');
}

/** What a creator painted on a thing of any kind: its tint, and how worn and overgrown it is (#11553), in per cent, as
 *  `state.weathered`, `60 20`; '' for either once undone; null for a thing with neither, so its state is left as the layer has it. */
export function paintState(n: { tint?: [string, number][]; weathered?: number[] }): Record<string, string> | null {
  const tint = tintState(n.tint), weathered = n.weathered?.join(' ');
  return tint === undefined && weathered === undefined ? null : { ...(tint !== undefined ? { tint } : {}), ...(weathered !== undefined ? { weathered } : {}) };
}

/** A thing's kind state by its entry's names (`{lit: false}`), from its v2 fields, and a creator's paint on any thing;
 *  null for a thing with neither, or one that holds none of its fields yet (it is drawn as the layer has it). `kinds`:
 *  the content kinds' state fields by full kind name (default the build's, `setKindFields`; else a fallback for doors,
 *  lamps and fires). */
export function thingState(n: NodeLike, kinds?: Record<string, KindFields>): Record<string, boolean | number | string> | null {
  const paint = paintState(n), out = kindFields(n, kinds);
  return paint ? { ...out, ...paint } : out;
}

/** #10926: the number of the place a kind's thing goes along its line from while somebody sits there; null for a kind that has none.
 *  From the places the build reads off the whole entries: the entries the page loads have their looks and little more. */
const wheelOf = (kind: string): number | null => KIND_SLOTS[kind.split('@')[0]]?.find((p: BodyPlace) => p.line)?.row[0] ?? null;

function kindFields(n: NodeLike, kinds?: Record<string, KindFields>): Record<string, boolean | number | string> | null {
  const fields = n.fields ?? {}, entry = typeof fields[F_ENTRY] === 'string' ? (fields[F_ENTRY] as string) : n.kind;
  // by its kind or entry (`eden:campfire`, a Mars chair's `eden:chair`); a door also by a `…_door` kind (field 6 alone is
  // not one: another kind may use it)
  const full = entry.split('@')[0], name = plainName(entry), plain = kinds ? byPlain(kinds) : PLAIN;
  const pick = (t: Record<string, KindFields>, p: Record<string, KindFields>) => t[full] ?? p[name] ?? (name.endsWith('_door') ? t['eden:door'] ?? p.door : undefined);
  const defs = pick(kinds ?? TABLE, plain) ?? pick({}, FALLBACK);
  if (!defs) return null;
  // #5766: a text field the kind's faces show (the table lists only those) goes to the faces drawn for its old entity
  // #9129: of a deck (the table names the int field that says which slide), the slide shown
  if (n.origin) for (const [key, [f, type, , , slide]] of Object.entries(defs)) if (type === 'text') showText(n.origin, key, slide === undefined ? n.texts?.[f] : deckSlide(n.texts?.[f], fields[slide]));
  let out: Record<string, boolean | number | string> | null = null;
  // a field the node does not hold is its entry's default (a campfire never lit is out), where the table has one
  // #5436: an enum with an `off` value says whether the thing runs (a television's `showing`, a record player's
  // `playing`); with no power bool of its own, it is also given as `running`, which an older def's `on` draws
  const runsBy = !Object.entries(defs).some(([k, [, t]]) => t === 'bool' && POWER.includes(k));
  for (const [key, [f, type, dflt, values]] of Object.entries(defs)) {
    const held = fields[f] ?? dflt ?? undefined;
    if (type === 'enum') {
      if (typeof held !== 'string') continue;
      (out ??= {})[key] = plainName(held);
      if (runsBy && values?.includes('off')) out.running = plainName(held) !== 'off';
      continue;
    }
    const v = whole(held);
    if (v !== null) (out ??= {})[key] = type === 'bool' ? v !== 0 : v;
  }
  return out;
}

/** The state keys a thing's old def is drawn by, its parts' `when`s, lights and sounds (`state.on`, `state.open`). */
export type OldDef = { state?: Record<string, { type: string; values?: readonly string[] }> };
/** Bools that say a thing burns or runs: the entry and the old def may name the same thing differently (a campfire's
 *  entry says `lit`, today's def `on`). */
const POWER = ['on', 'lit', 'playing', 'running'];
/** A thing's kind state (its entry's names) as its old def draws it: a key the def has, as the def's type; a burning or
 *  running bool by the def's own name for it; a lamp's brightness `level` as its `on`. A key the def does not draw is
 *  left out (no redraw for it); with no def known, the state is kept as it is. A creator's paint is always kept. */
const PAINT = ['tint', 'weathered'];
export function drawnState(v2: Record<string, boolean | number | string>, def: OldDef | null | undefined): Record<string, boolean | number | string> {
  if (!def) return v2;
  const has = def.state ?? {}, out: Record<string, boolean | number | string> = {};
  for (const k of PAINT) if (v2[k] !== undefined) out[k] = v2[k];
  const put = (k: string, v: boolean | number | string) => {
    const t = has[k]?.type;
    if (t === 'bool') out[k] = typeof v === 'string' ? v !== '' : typeof v === 'number' ? v !== 0 : v;
    else if ((t === 'number' || t === 'int') && typeof v !== 'string') out[k] = Number(v);
    else if (t === 'enum' && typeof v === 'string') { const s = has[k].values?.find((x) => x === v || x === v.replace(/_/g, ' ')); if (s !== undefined) out[k] = s; }
    else if (t === 'string' && typeof v === 'string') out[k] = v;
  };
  for (const [k, v] of Object.entries(v2)) if (!PAINT.includes(k) && has[k]) put(k, v);
  const power = POWER.find((k) => typeof v2[k] === 'boolean'), drawnBy = POWER.find((k) => has[k]?.type === 'bool');
  if (drawnBy && !(drawnBy in out)) {
    if (power) put(drawnBy, v2[power]);
    else if (typeof v2.level === 'number' && !has.level) put(drawnBy, v2.level > 0);
  }
  return out;
}

/** The weather as the old page's world state holds a god's set weather (channels 0 to 1), from the world node's fields
 *  75-79; null before the world node holds its calendar. A wet kind ends at v2's next change (field 79, as a take tick). */
export type OldWeather = { kind: string; clouds: number; rain: number; wind: number; fog: number; intensity: number; until?: number; strike?: { x: number; z: number; n: number; tick: number } };
/** #11569: a creator's fog, 0 to 1, while the weather it was set with lasts (its end is the weather's next change). */
const fogOf = (v: unknown, next: number | null): number | null => (Array.isArray(v) && v.length === 2 && next !== null && whole(v[1]) === next ? Math.max(0, Math.min(1, (whole(v[0]) ?? 0) / 100)) : null);
export function weatherOf(sky: Record<number, unknown> | undefined | null): OldWeather | null {
  if (!sky || (!(F_DAY in sky) && !(F_LIGHT in sky))) return null;
  const name = typeof sky[F_WEATHER] === 'string' ? plainName(sky[F_WEATHER] as string) : 'clear';
  const level = (f: number) => Math.max(0, Math.min(1, (whole(sky[f]) ?? 0) / 100));
  const kind = KINDS.has(name) ? name : 'manual', next = whole(sky[F_WEATHER_NEXT]);
  const w: OldWeather = { kind, clouds: level(F_CLOUD), rain: level(F_RAIN), wind: level(F_WIND), fog: fogOf(sky[F_FOG], next) ?? (kind === 'fog' ? 1 : 0), intensity: 1 };
  // WEATHER-RULES: a wet setting is in force only before its `until`
  if (kind === 'rain' || kind === 'storm' || (kind === 'manual' && w.rain > 0.1)) w.until = next !== null ? Math.ceil(next / TICK_US) : Number.MAX_SAFE_INTEGER;
  // #5006 row 13: the creator's strike, as the old page draws a god's (`weather.strike`: metres, at its take tick)
  const s = Array.isArray(sky[F_STRIKE]) ? (sky[F_STRIKE] as unknown[]).map(whole) : [];
  if (s.length === 3 && s.every((v) => v !== null)) { const [x, z, us] = s as number[]; w.strike = { x: x / 1000, z: z / 1000, n: 0, tick: Math.round(us / TICK_US) }; }
  return w;
}

/** Where a moved thing is now, in the old page's world frame (the same as v2's: metres, yaw about +y). K5 (0.135): a
 *  turn that is not about +y alone (a 6 m frame carried laid flat) also has `tilt`, its turns about x and z: the layer's
 *  `r: [yaw, x, z]`, three's 'XYZ' order. */
export type Placed = { p: [number, number, number]; yaw: number; tilt?: [number, number]; /** Its size, once that has changed (#11544). */ s?: number };
type Q4 = [number, number, number, number];
const Q = 2 ** 30;
/** Vector `v` turned by unit quaternion `q` (`[w, x, y, z]`); `mul`: `a` then `b` composed (bridge.ts too). */
export const rotate = (q: Q4, v: [number, number, number]): [number, number, number] => {
  const [w, x, y, z] = q, [vx, vy, vz] = v;
  const tx = 2 * (y * vz - z * vy), ty = 2 * (z * vx - x * vz), tz = 2 * (x * vy - y * vx);
  return [vx + w * tx + (y * tz - z * ty), vy + w * ty + (z * tx - x * tz), vz + w * tz + (x * ty - y * tx)];
};
export const mul = (a: Q4, b: Q4): Q4 => [a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3], a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
  a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1], a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0]];
/** A body (bridge.ts isBody): a node with a public Soul, or one of a body kind. */
export const isBody = (n: Pick<NodeLike, 'soul' | 'kind'>) => !!n.soul || /:(humanoid|body)$/.test(n.kind.split('@')[0]);
/** A thing's own size (field 23, parts per million of its kind's), one with none as large as its kind. */
const WHOLE = 1_000_000, sizeOf = (n: NodeLike) => (n.scale ?? WHOLE) / WHOLE;
const placeOf = (n: NodeLike) => JSON.stringify([n.parent, n.slot ?? null, n.pos, n.rot, n.scale ?? WHOLE]);
/** Whether two records of a node have it in the same place (as `placeOf`, asked of every changed record). */
const stays = (a: NodeLike, b: NodeLike) => a.parent === b.parent && (a.slot ?? null) === (b.slot ?? null) && !!a.pos === !!b.pos && !!a.rot === !!b.rot && (a.scale ?? WHOLE) === (b.scale ?? WHOLE)
  && (!a.pos || a.pos.every((v, i) => v === b.pos![i])) && (!a.rot || a.rot.every((v, i) => v === b.rot![i]));
/** Whether two records of a node make another picture: what it was made from, its params, its outline or its line. */
const MAKE = ['def', 'params', 'outline', 'line', 'lineWidth'] as const;
const remade = (a: NodeLike, b: NodeLike) => MAKE.some((k) => a[k] !== b[k] && JSON.stringify(a[k]) !== JSON.stringify(b[k]));
const VIEW_M = 6; // round a thing whose definition names no box, and round a line
const FINE_M = 0.0015; // the records are in whole mm
/** A thing of a captured scene as the world's record has it now. What the record says wins: its def, its params, its line or
 *  outline and their width. What it leaves out stays the scene's: a world that came over from the old engine keeps the looks
 *  its records do not carry. The same object where both say one thing. */
export function toldNow(e: EntityLike, n: NodeLike): EntityLike {
  const was = e.shape as { path?: number[][]; area?: number[][]; width?: number } | undefined, to: EntityLike = { ...e };
  if (n.def && n.def !== e.def && !e.def?.startsWith('v2-')) to.def = n.def; // `v2-`: a picture made of its kind here (creator-kinds.ts)
  if (n.params) { if (JSON.stringify(n.params) !== JSON.stringify(e.params)) to.params = n.params; }
  else if (to.def?.split('@')[0] !== e.def?.split('@')[0]) delete to.params; // another thing's
  const key = was?.path ? 'path' : 'area', had = was?.[key], line = (key === 'path' ? n.line : n.outline) as number[][] | undefined;
  if (had && line && line.length >= (key === 'path' ? 2 : 3)) {
    const now = line.map((p) => p.map((v) => v / 1000));
    if (had.length !== now.length || now.some((p, i) => p.some((v, k) => Math.abs(v - had[i][k]) > FINE_M))) to.shape = { ...was, [key]: now };
    const width = key === 'path' && n.lineWidth ? (n.lineWidth as number) / 1000 : undefined, params = to.params as { width?: number } | undefined;
    if (width && !n.params && params?.width !== width) to.params = { ...params, width };
  }
  return (['def', 'params', 'shape'] as const).some((k) => to[k] !== e[k]) ? to : e;
}
/** Whether a node is in a hand: a frame it rides in, at any depth, is a body. */
export function inHand(nodes: ReadonlyMap<string, NodeLike>, id: string): boolean {
  let n = nodes.get(id);
  for (let depth = 0; n?.parent != null && depth <= 32; depth++) { n = nodes.get(n.parent); if (n && isBody(n)) return true; }
  return false;
}

/** Whether two records of a node say the same: field by field, the very same values (a frame's record is made anew at
 *  each step of the page, mostly of what it had). creator-kinds.ts asks it too. */
export const alike = (a: object | undefined, b: object): boolean => {
  if (a === b) return true;
  const keys = Object.keys(b) as (keyof typeof b)[];
  return !!a && Object.keys(a).length === keys.length && keys.every((k) => a[k as keyof typeof a] === b[k]);
};

/** #8850: whether a node is one of `ids` or in or on one, at any depth. */
export function within(nodes: ReadonlyMap<string, NodeLike>, id: string, ids: ReadonlySet<string>): boolean {
  for (let at: string | null | undefined = id, depth = 0; at != null && depth <= 32; depth++) { if (ids.has(at)) return true; at = nodes.get(at)?.parent; }
  return false;
}

/** A node's world pose from its chain of frames (positions µm, a slot adds its point, as bridge.ts V2Bridge.world), or
 *  null when a frame is not in the copy or one is a body (a thing in a hand). */
export function placedOf(nodes: ReadonlyMap<string, NodeLike>, id: string): Placed | null {
  let p: [number, number, number] = [0, 0, 0], q: Q4 = [1, 0, 0, 0];
  for (let n = nodes.get(id), depth = 0; ; depth++) {
    if (!n || !n.pos || !n.rot || depth > 32 || isBody(n)) return null;
    // this frame's pose in its parent's, then the parent's slot point, composed from the inside out
    const nq: Q4 = [n.rot[0] / Q, n.rot[1] / Q, n.rot[2] / Q, n.rot[3] / Q], r0 = rotate(nq, p);
    p = [n.pos[0] + r0[0], n.pos[1] + r0[1], n.pos[2] + r0[2]]; q = mul(nq, q);
    if (n.parent === null) break;
    const up = nodes.get(n.parent), slot = n.slot, s = slot != null ? up?.slots?.find((x) => x[0] === slot) : undefined;
    if (s) p = [p[0] + s[1] * 1000, p[1] + s[2] * 1000, p[2] + s[3] * 1000];
    n = up;
  }
  const at: [number, number, number] = [p[0] / 1e6, p[1] / 1e6, p[2] / 1e6];
  return Math.abs(q[1]) < 1e-6 && Math.abs(q[3]) < 1e-6 ? { p: at, yaw: 2 * Math.atan2(q[2], q[0]) } : { p: at, ...eulerOf(q) };
}

/** A turn as three's Euler angles in 'XYZ' order (Euler.setFromQuaternion): `yaw` its y, `tilt` its x and z. */
export function eulerOf([w, x, y, z]: Q4): { yaw: number; tilt: [number, number] } {
  const m11 = 1 - 2 * (y * y + z * z), m12 = 2 * (x * y - w * z), m13 = 2 * (x * z + w * y);
  const m22 = 1 - 2 * (x * x + z * z), m23 = 2 * (y * z - w * x), m32 = 2 * (y * z + w * x), m33 = 1 - 2 * (x * x + y * y);
  const yaw = Math.asin(Math.max(-1, Math.min(1, m13)));
  return Math.abs(m13) < 0.9999999 ? { yaw, tilt: [Math.atan2(-m23, m33), Math.atan2(-m12, m11)] } : { yaw, tilt: [Math.atan2(m32, m22), 0] };
}

/** The layer's `r` for a placed thing: its yaw, or `[yaw, x, z]` when it is tilted or `was` (it was drawn tilted, so its
 *  tilt goes back to none). */
export const turnOf = (to: Placed, was: boolean): number | number[] => (to.tilt || was ? [to.yaw, ...(to.tilt ?? [0, 0])] : to.yaw);

/** The entity layer, the parts read here (WorldEntityLayer's model and diff sequence, private there, read as world-env.ts
 *  reads them). */
type EntityLike = { id: string; def?: string; params?: unknown; shape?: unknown; state?: Record<string, unknown>; in?: { parent: string; slot?: string }; p?: number[]; r?: number | number[]; s?: number };
export type LayerLike = { seq?: unknown; fromStream?: unknown; viewer?: { frustum: { intersectsSphere(s: { center: { x: number; y: number; z: number }; radius: number }): boolean } } | null; model?: { entities: Map<string, EntityLike>; state?: { weather?: unknown; ground?: { palette?: string }; sky?: { palette?: string; mood?: unknown } }; resolvedDef?(ref: string): OldDef | undefined;
  worldPose?(e: EntityLike): { x: number; y: number; z: number; yaw: number; s: number }; readPass?<T>(fn: () => T): T; readonly terrain?: { sample(x: number, z: number): number } } | null };
export type WorldDiff = { type: 'edge'; kind: 'world-diff'; seq: number; at: number; by: 'engine'; tick?: number; handed?: string[]; glides?: string[];
  diff: { upserts: unknown[]; removes: string[]; defs: unknown[]; tiles: string[]; world?: { weather?: OldWeather; ground?: { palette?: string }; sky?: { palette?: string; mood?: unknown } } } };

/** #8148: the open ground's palette as the layer's `state.ground.palette` names it (import-eden's field 103,
 *  `souls:<palette>`, a creator's edit may set): one of the one list, or null for none (the layer's default). */
export const groundPaletteOf = (n: { groundPalette?: string }): string | null => {
  const p = n.groundPalette?.split(':').pop(), made = madeOf(p);
  return p && (GROUND_PALETTES.includes(made!) || (made === '' && p !== '')) ? p : null;
};
/** The open ground (a world's `*:ground`, the node holding its tiles), whose palette the page colours its ground by. */
const isOpenGround = (n: NodeLike) => /:ground$/.test(n.kind.split('@')[0]) && (n.tiles !== undefined || n.far !== undefined);

/** Whether the layer draws a thing at a place already: at the world's root there, to the millimetre and the milliradian. */
const turnBetween = (a: number, b: number) => Math.abs(((a - b) % (2 * Math.PI) + 3 * Math.PI) % (2 * Math.PI) - Math.PI);
const placedAt = (e: EntityLike, to: Placed) => {
  const p = e.p, yaw = Array.isArray(e.r) ? e.r[0] : e.r ?? 0;
  return e.in?.parent === 'world' && p?.length === 3 && p.every((v, k) => Math.abs(v - to.p[k]) < 1e-3) && turnBetween(yaw, to.yaw) < 1e-3;
};
/** How far a first place may be from the captured scene's and still be the same place: import-eden rounds to the
 *  millimetre and the millidegree; a thing a Soul has set down elsewhere is further. */
const SAME_M = 0.02, SAME_RAD = 0.02;

const sameWeather = (a: unknown, b: OldWeather) => {
  const o = a as Partial<OldWeather> | null | undefined;
  const same = (k: keyof OldWeather) => (k === 'strike' ? o?.strike?.tick === b.strike?.tick && o?.strike?.x === b.strike?.x && o?.strike?.z === b.strike?.z : o?.[k] === b[k]);
  return !!o && (Object.keys(b) as (keyof OldWeather)[]).every(same) && (o.until === undefined) === (b.until === undefined);
};

/** Each thing's kind state as its old def draws it, kept while neither changes (worldDiff runs five times a second). */
const translated = new WeakMap<object, { def: unknown; out: Record<string, boolean | number | string> }>();
function asDrawn(want: Record<string, boolean | number | string> | undefined, e: EntityLike, m: NonNullable<LayerLike['model']>) {
  if (!want) return undefined;
  const def = e.def && m.resolvedDef ? m.resolvedDef(e.def) : undefined, was = translated.get(want);
  if (was && was.def === def) return was.out;
  const out = drawnState(want, def);
  translated.set(want, { def, out });
  return out;
}

/** The one diff that brings the layer to v2's state (next in its sequence), or null when it draws it already (or has no
 *  model yet). A thing whose entity the layer does not hold is left out. `ticks`: the take tick each thing's state (and,
 *  under '', the weather) was read at; the diff carries the latest, so the layer draws a door's or lamp's change when the
 *  page's picture reaches it (light-diff-clock.ts), not seconds before the bodies around it. `only`: nothing but these things.
 *  `look` (#9660): of the things and places, these alone (the rest are drawn already); the diff is the same as from all of them. */
export function worldDiff(layer: LayerLike | null | undefined, things: ReadonlyMap<string, Record<string, boolean | number | string>>, weather: OldWeather | null, at: number,
  ticks: ReadonlyMap<string, number> = new Map(), moved: ReadonlyMap<string, Placed> = new Map(), tilted: Set<string> = new Set(),
  hidden: ReadonlyMap<string, number> = new Map(), stash: Map<string, EntityLike> = new Map(), ground?: string | null,
  holding: ReadonlySet<string> = new Set(), handOut: Set<string> = new Set(), only?: ReadonlySet<string>, removing: (id: string, after: number) => boolean = () => false,
  look: ReadonlySet<string> | undefined = only, palette?: string, mood?: unknown[] | null): WorldDiff | null {
  const m = layer?.model, seq = layer?.seq;
  if (!m || typeof seq !== 'number') return null;
  const upserts: unknown[] = [], removes: string[] = [], handed: string[] = [];
  let tick = 0;
  // a thing in a hand or gone is removed from the layer, its entity kept (`stash`) to draw it again once it is set down
  for (const [id, at] of hidden) {
    const e = m.entities.get(id);
    if (!e || (only && !only.has(id))) continue;
    stash.set(id, e); removes.push(id); tick = Math.max(tick, at);
    // #8364: one taken into a hand leaves the layer at once, as the hand has it (and is drawn at once where it is set down)
    if (holding.has(id)) { handed.push(id); handOut.add(id); }
  }
  // #8850, #8874: one drawn again is kept, as the layer now draws it, while a removal in the page's log (this one's, or the
  // creators' kinds') may yet take it out: it is drawn again from here. Then it is dropped. (One out of the layer keeps it.)
  for (const id of stash.keys()) {
    const e = m.entities.get(id);
    if (!e || hidden.has(id)) continue;
    if (handOut.has(id) || removing(id, seq)) stash.set(id, e); else stash.delete(id);
  }
  const found = new Map<string, EntityLike>();
  for (const id of look ? new Set([...look, ...stash.keys()]) : new Set([...things.keys(), ...moved.keys(), ...stash.keys()])) {
    if (hidden.has(id) || (only && !only.has(id)) || (look && !things.has(id) && !moved.has(id) && !stash.has(id))) continue;
    const back = !m.entities.has(id), e = m.entities.get(id) ?? stash.get(id), to = moved.get(id);
    if (!e || (back && !e.p && !('shape' in e) && !to)) continue; // #10185: one known from a hand has no place before it is set down
    const want = asDrawn(things.get(id), e, m);
    let next: EntityLike = e;
    if (want && !Object.entries(want).every(([k, v]) => e.state?.[k] === v)) next = { ...next, state: { ...e.state, ...want } };
    // K5: a thing v2 turns off its feet (carried laid flat) is drawn so, and stood up again when it is set down so
    const drawn = Array.isArray(e.r) ? e.r.slice(1).map(Number) : [];
    if (!to?.tilt && !drawn.some((v) => Math.abs(v) > 1e-3)) tilted.delete(id);
    const tiltMoved = !!to && (to.tilt ? !(drawn.length === 2 && to.tilt.every((v, k) => turnBetween(drawn[k], v) < 1e-3)) : tilted.has(id));
    const large = !to || to.s === undefined ? undefined : e.in?.parent !== 'world' && m.worldPose ? m.worldPose(e).s : e.s ?? 1;
    if (to && (!placedAt(e, to) || tiltMoved || (large !== undefined && Math.abs(large - to.s!) > 1e-4))) {
      // at the root of the world, where v2 has it: the layer's world pose of a root thing is its own (WorldModel.worldPose)
      const tilt = Array.isArray(e.r) ? e.r.slice(1) : [], s = to.s ?? (e.in?.parent !== 'world' && m.worldPose ? m.worldPose(e).s : e.s);
      const r = to.tilt || tilted.has(id) ? turnOf(to, true) : tilt.length ? [to.yaw, ...tilt] : to.yaw;
      if (to.tilt) tilted.add(id);
      next = { ...next, in: { parent: 'world' }, p: [...to.p], r, ...(s !== undefined ? { s } : {}) };
    }
    if (next !== e || back) found.set(id, next);
  }
  // in the order of all things and places, also when only some were looked at
  const put = (id: string) => {
    const next = found.get(id);
    if (!next) return;
    found.delete(id); upserts.push(next);
    if (!m.entities.has(id) && handOut.delete(id)) handed.push(id);
    tick = Math.max(tick, ticks.get(id) ?? 0);
  };
  if (look && found.size > 1) for (const all of [things, moved, stash]) for (const id of all.keys()) put(id);
  else for (const id of [...found.keys()]) put(id);
  const sky = !only && weather && !sameWeather(m.state?.weather, weather);
  if (sky) tick = Math.max(tick, ticks.get('') ?? 0);
  // #8148: the open ground's palette, once the stream has shown the ground; the layer redraws its ground when it changes
  const floor = !only && ground !== undefined && (m.state?.ground?.palette ?? null) !== ground;
  if (floor) tick = Math.max(tick, ticks.get(GROUND) ?? 0);
  // #11318: the sky's palette, as the ground's: a creator's is seen on a page that is open
  const hue = palette && (m.state?.sky?.palette ?? NO_PALETTE) !== palette;
  const tone = mood !== undefined && JSON.stringify(m.state?.sky?.mood ?? null) !== JSON.stringify(mood); // #11569: and the world's own colours
  if (hue || tone) tick = Math.max(tick, ticks.get('') ?? 0); // read with the weather, off the same record
  const world = sky || floor || hue || tone ? { ...(sky ? { weather: weather! } : {}), ...(floor ? { ground: ground ? { palette: ground } : {} } : {}), ...(hue || tone ? { sky: { ...m.state?.sky, ...(hue ? { palette } : {}), ...(tone ? { mood } : {}) } } : {}) } : undefined;
  if (!upserts.length && !removes.length && !world) return null;
  return { type: 'edge', kind: 'world-diff', seq: seq + 1, at, by: 'engine', ...(tick > 0 ? { tick } : {}), ...(handed.length ? { handed } : {}), diff: { upserts, removes, defs: [], tiles: [], ...(world ? { world } : {}) } };
}

/** The key of the open ground's palette in WorldState's ticks. */
const GROUND = ':ground';
/** The sky's palette of a world that names none (source/stream-scene.ts `stateOf`). */
const NO_PALETTE = 'clear-day';

/** What the v2 stream says of things' state and the weather, kept from the reader worker's messages. */
export class WorldState {
  /** Old entity id (a node's `origin`) → its door or lamp state. */
  readonly things = new Map<string, Record<string, boolean | number | string>>();
  private readonly origins = new Map<string, string>();
  /** Every node the stream holds (the frames a moved thing's world pose is composed through). */
  private readonly nodes = new Map<string, NodeLike>();
  /** Each thing's place (parent, slot, position, turn) when the stream first showed it: the captured world's. */
  private readonly first = new Map<string, string>();
  /** #11544: the things of the captured world whose size has changed: drawn at the stream's from then on. */
  private readonly sized = new Set<string>();
  /** #8874: things back in the world since they left, not yet placed again (one in a hand is, once set down). */
  private readonly returned = new Set<string>();
  /** Things first shown and not yet compared with the captured scene (the layer's world pose of their entity). */
  private readonly unchecked = new Set<string>();
  /** Whether the stream has shown the whole world once (`receive`), and whether a captured scene has since been asked what of it is gone. */
  private whole = false;
  private asked = false;
  /** Of those, by old entity id, the ones not taken out yet: nobody is to see a thing go that has long been away. They go while
   *  the page has not shown the world yet (`covered`), or once they are out of the camera's view. */
  private readonly absent = new Set<string>();
  /** Whether the page still covers the world (its first picture is not shown). */
  covered: () => boolean = () => true;
  /** What a captured scene had of the things drawn otherwise since, by old entity id: an edit that is undone gives its own looks
   *  back. With each its node, and the layer's entity that was last found to be as its record says: the layer may load that scene
   *  again (`resync`), and they are drawn otherwise again. */
  private readonly had = new Map<string, { id: string; own: Pick<EntityLike, 'def' | 'params' | 'shape'>; seen?: EntityLike }>();
  /** Old entity id → where v2 has a thing that has moved since, while it is not in a hand. */
  readonly moved = new Map<string, Placed>();
  /** K5: the things this has drawn tilted (worldDiff stands them up again when v2 does). */
  private readonly tilted = new Set<string>();
  /** Old entity id → the take tick from which it is in a hand or gone from the stream: not drawn by the layer. */
  readonly hidden = new Map<string, number>();
  /** The layer's entities of hidden things, to draw them again once set down (worldDiff). */
  private readonly stash = new Map<string, EntityLike>();
  /** #8364: the hidden things that are in a hand (not gone from the stream), and those the layer let go of so. */
  private readonly holding = new Set<string>();
  private readonly handOut = new Set<string>();
  /** #8850: whether a thing that leaves the world still has changes the picture has not reached (take-parts.ts): it stays
   *  until they and its leaving are drawn (`hand`). */
  keeps: (id: string) => boolean = () => false;
  /** #8874: whether a diff in the page's log after sequence `after` removes entity `id` (EdgeLog.removes): the layer may still
   *  apply it. */
  removing: (id: string, after: number) => boolean = () => false;
  /** The world's own things that came after the page's first picture, by node, until the layer has them: a street laid on new
   *  land, a tree an undo puts back that was gone when the page opened. Their pictures are made as the first scene's are; so are
   *  those of its things that are made from something else since (`remade`): the far land beyond a town that was added. */
  private readonly later = new Set<string>();
  /** The take tick from which each of them is so, by old entity id: in a captured scene it is not drawn before. */
  private readonly remadeAt = new Map<string, number>();
  makes: ((ids: ReadonlySet<string>, nodes: ReadonlyMap<string, NodeLike>) => { entities: readonly EntityLike[]; defs: readonly { ref: string }[] }) | null = null;
  /** Node id → its old entity id, for every thing of the captured world the stream has shown. */
  private readonly captured = new Map<string, string>();
  /** The things of the captured world that are to leave once the picture is there (`keeps`), by node, and the nodes that are
   *  such a thing next, in the order they came: a creator moves a thing by removing it and placing it anew under its
   *  origin. The entity stays the old node's until that has left, and is the next one's from then on. */
  private readonly leaving = new Map<string, string>();
  private readonly awaiting = new Map<string, string>();
  /** The take tick each state was read at (a part's end; 0 from a snapshot); '' is the weather's. */
  private readonly ticks = new Map<string, number>();
  /** The sequence number of the last diff handed to the page: each is sent once (the layer applies the first of a seq). */
  private sent: number | null = null;
  weather: OldWeather | null = null;
  /** #11318: the sky's palette, once the world's node has named one. */
  palette?: string;
  /** #11569: the world's own colours (null: none any more), once its node has named some. */
  mood?: unknown[] | null;
  /** #11569: the places with ground colours of their own, by node. */
  private readonly coloured = new Map<string, { outline?: unknown; rows: unknown }>();
  /** #8148: the open ground's palette (null: none), once the stream has shown the open ground. */
  ground: string | null | undefined = undefined;
  /** #8295: the palette the layer's captured scene came with (null: none), read once, before any diff; the ground keeps
   *  it while the stream names none. A scene built from the stream holds the stream's own palette: nothing captured. */
  private capturedGround: string | null | undefined = undefined;

  /** #9778: the things and frames whose place has changed since the stream first showed them, and the things of the captured world in
   *  or on them, at any depth. The stream names only what has a new record: a bowl's says that it is on its table, also when
   *  the table is carried off. In a scene made from the stream each thing is at the world's root, so the layer does not take
   *  the bowl along either: it is placed here. */
  private readonly carriers = new Set<string>();
  private readonly riders = new Set<string>();
  /** The nodes with a new record since things were last placed (`place`). */
  private readonly changed = new Set<string>();
  /** #9660: the layer's maps as the last look read them; null: every thing is looked at next. */
  private quiet: { entities: unknown; defs: unknown } | null = null;
  /** The things to look at again: their state or place, or whether they are in a hand, has changed since they were looked at,
   *  or the last look had something to say of them. */
  private readonly again = new Set<string>();
  /** What the world itself has moved since the look before: things in or on a frame that is carried (`frames`). */
  private borne: ReadonlySet<string> = new Set();
  /** What was drawn before its part and is the parts' again, until the next look: where they have it elsewhere, it glides too. */
  private readonly confirmed = new Set<string>();
  /** The layer's entity of each thing with a state or a new place, as the last look read it. */
  private readonly seen = new Map<string, EntityLike | undefined>();

  /** #10974: the kinds this world defines itself, by their full names. */
  private readonly own = new Set<string>();
  /** #10926: whoever sits where their thing is driven from, and that thing: it is drawn `driven`, its headlamps lit. */
  private readonly drivers = new Map<string, string>();

  /** A thing's state as its fields have it (`thingState`), and whether somebody drives it, for one that is driven. Of one drawn by
   *  the world's own definition of its kind, its paint alone: its fields are read by that definition (creator-kinds.ts `look`), never
   *  by the library's kind of the same short name: the two would set each other right without end. */
  private stateOf(n: NodeLike): Record<string, boolean | number | string> | null {
    const s = n.def || !this.own.has(n.kind) ? thingState(n) : paintState(n);
    return wheelOf(n.kind) === null ? s : { ...s, driven: [...this.drivers.values()].includes(n.id) };
  }
  /** Body `id` sits where `thing` is driven from, or no longer in any such place: the things that changes are drawn so from `tick`. */
  private drives(id: string, thing: string | undefined, tick: number): void {
    const was = this.drivers.get(id);
    if (was === thing) return;
    if (thing === undefined) this.drivers.delete(id); else this.drivers.set(id, thing);
    for (const t of [was, thing]) {
      const n = t === undefined ? undefined : this.nodes.get(t);
      if (n?.origin) { this.again.add(n.origin); this.things.set(n.origin, this.stateOf(n)!); this.ticks.set(n.origin, tick); this.origins.set(n.id, n.origin); }
    }
  }
  /** Where body `n` sits now (`drives`). */
  private sits(n: NodeLike, tick: number): void {
    const on = n.parent !== null && n.slot ? this.nodes.get(n.parent) : undefined;
    this.drives(n.id, on && wheelOf(on.kind) === n.slot ? on.id : undefined, tick);
  }

  /** Listens to the reader worker beside the bridge (which takes its `onmessage`); returns it. */
  watch<W extends { addEventListener(type: 'message', fn: (e: MessageEvent) => void): void }>(w: W): W {
    w.addEventListener('message', (e: MessageEvent) => this.receive(e.data as Msg));
    return w;
  }

  receive(m: Msg): void {
    this.take(m);
    // the reader posts a `snapshot` only of the whole public copy, once its baseline's hash is right (worker.ts `showAll`). Not
    // so an edit's early rows, which are taken as one below, nor a part
    if (m.t === 'snapshot' && (m as { s: { nodes: NodeLike[] } }).s.nodes.some((n) => n.parent === null)) this.whole = true;
    const e = earlyIn(m); // after what the part says: it is from before that edit (source/early-rows.ts)
    if (e) this.take({ t: 'snapshot', s: e } as Msg);
    for (const id of e?.settled ?? []) this.confirmed.add(id);
  }
  private take(m: Msg): void {
    const c = m.t === 'part' ? (m as { p: { nodes: NodeLike[]; removed: string[]; to?: number } }).p : m.t === 'snapshot' ? (m as { s: { nodes: NodeLike[]; removed: string[] } }).s : null;
    if (!c) return;
    // a node record does not say when in its part it changed: its end, so a change is never drawn before it happened
    const tick = 'to' in c && typeof c.to === 'number' ? Math.ceil(c.to / TICK_US) : 0;
    for (const id of c.removed) {
      const o = this.captured.get(id) ?? this.awaiting.get(id); // one that waits may go again before its turn
      if (!this.keeps(id)) this.remove(id, tick); else if (o) this.leaving.set(id, o);
    }
    for (const n of c.nodes) if (n.defines && n.entry?.length) this.own.add(n.defines);
    let moves = false, wheel = false;
    const shifted: string[] = [], fresh: string[] = [], begun = this.nodes.size > 0;
    // #8874: back in the world after it left: drawn where the world has it now (`place`), also at its first place, never
    // where the layer last had it
    for (const n of c.nodes) if (!this.nodes.has(n.id) && this.first.has(n.id)) this.returned.add(n.id);
    for (const n of c.nodes) {
      if (this.leaving.size) {
        this.leaving.delete(n.id); // back before it had left
        // it waits for the one drawn now, not for others that wait themselves
        if (n.origin && [...this.leaving].some(([id, o]) => o === n.origin && this.captured.has(id))) { this.nodes.set(n.id, n); this.awaiting.set(n.id, n.origin); continue; }
      }
      if (n.origin && n.pos && !n.origin.includes('/')) this.captured.set(n.id, n.origin);
      const before = this.nodes.get(n.id);
      if (n.origin && before && sizeOf(before) !== sizeOf(n)) this.sized.add(n.id);
      if (begun && this.captured.has(n.id) && (!before || remade(before, n))) { this.later.add(n.id); this.remadeAt.set(n.origin!, tick); }
      if ((before ? !stays(before, n) : this.returned.has(n.id)) && !isBody(n)) shifted.push(n.id);
      this.nodes.set(n.id, n); this.changed.add(n.id);
      wheel ||= !before && wheelOf(n.kind) !== null;
      if (n.parent === null && n.sky) { const w = weatherOf(n.sky); if (w) { this.weather = w; this.ticks.set('', tick); } }
      if (n.parent === null) setWeatherRule(n.sky);
      if (n.parent === null && n.sky && (n.sky[89] || this.palette)) this.palette = String(n.sky[89] ?? '').split(':').pop() || NO_PALETTE; // an undone one is an empty list
      if (n.parent === null && n.sky && (n.sky[F_MOOD] || this.mood)) this.mood = Array.isArray(n.sky[F_MOOD]) && (n.sky[F_MOOD] as unknown[]).length ? (n.sky[F_MOOD] as unknown[]) : null;
      if (isOpenGround(n)) { this.ground = groundPaletteOf(n); this.ticks.set(GROUND, tick); }
      else {
        const rows = placeRows(n.ownColours, KIND_COVER[n.kind.split('@')[0]]);
        if (rows) { this.coloured.set(n.id, { outline: n.outline, rows }); this.ticks.set(GROUND, tick); } else if (this.coloured.delete(n.id)) this.ticks.set(GROUND, tick);
      }
      if (!n.origin) continue;
      this.absent.delete(n.origin); // back before it was taken out
      const s = this.stateOf(n);
      if (s) { this.again.add(n.origin); this.things.set(n.origin, s); this.ticks.set(n.origin, tick); this.origins.set(n.id, n.origin); }
      // a thing of the captured world (an old entity id, not a building's room or floor) whose place has changed
      if (!n.pos || n.origin.includes('/')) continue;
      const at = placeOf(n), was = this.first.get(n.id);
      if (was === undefined) { this.first.set(n.id, at); this.unchecked.add(n.id); fresh.push(n.id); }
      else if (was !== at || this.moved.has(n.origin) || this.returned.has(n.id)) { this.origins.set(n.id, n.origin); this.ticks.set(n.origin, tick); moves = true; }
    }
    // whoever sits in a thing may have come to the page before the thing did
    for (const n of wheel ? this.nodes.values() : c.nodes) if (isBody(n)) this.sits(n, tick);
    // once every frame of this message is in: a thing of the captured world in a hand is not drawn by the layer
    const on = this.ridersOf(shifted, fresh);
    for (const n of on) this.ticks.set(n.origin!, tick);
    this.hands([...c.nodes, ...on], tick);
    if (moves || on.length) this.place();
  }

  /** The things in or on these nodes, whose place has just changed (`fresh`: things the stream has just shown). The whole world
   *  is searched for them only the first time a node's place changes. */
  private ridersOf(shifted: readonly string[], fresh: readonly string[] = []): NodeLike[] {
    const ride = (id: string) => { this.riders.add(id); this.origins.set(id, this.captured.get(id)!); };
    const on = (id: string, of: ReadonlySet<string>) => { const up = this.nodes.get(id)?.parent; return up != null && within(this.nodes, up, of); };
    // one put on something, back in the world, or new on what has moved, goes with it the next time
    for (const id of shifted) if (this.captured.has(id)) ride(id);
    if (this.carriers.size) for (const id of fresh) if (this.captured.has(id) && on(id, this.carriers)) ride(id);
    const now = new Set(shifted), first = new Set(shifted.filter((id) => !this.carriers.has(id)));
    if (first.size) {
      for (const id of first) this.carriers.add(id);
      for (const id of this.captured.keys()) if (!this.riders.has(id) && on(id, first)) ride(id);
    }
    return now.size ? [...this.riders].filter((id) => !now.has(id) && on(id, now)).map((id) => this.nodes.get(id)!) : [];
  }

  /** A node gone from the stream: its thing is not drawn by the layer from `tick`. */
  private remove(id: string, tick: number): void {
    this.drives(id, undefined, tick);
    if (this.coloured.delete(id)) this.ticks.set(GROUND, tick);
    this.nodes.delete(id); this.changed.delete(id); this.riders.delete(id); this.carriers.delete(id);
    const o = this.origins.get(id); if (o) { forgetText(o); this.again.delete(o); this.seen.delete(o); this.things.delete(o); this.moved.delete(o); this.ticks.delete(o); this.origins.delete(id); }
    const was = this.captured.get(id); if (was) { this.seen.delete(was); this.hidden.set(was, tick); this.holding.delete(was); this.captured.delete(id); }
    this.leaving.delete(id); this.awaiting.delete(id); this.later.delete(id);
    // as if it came now: a thing gone and back under its origin
    for (const [then, origin] of this.awaiting) if (origin === was) {
      const n = this.nodes.get(then)!, leaves = this.leaving.has(then); this.awaiting.delete(then); this.nodes.delete(then); this.leaving.delete(then);
      this.receive({ t: 'part', p: { nodes: [n], removed: [], to: tick * TICK_US } } as never);
      if (leaves) this.leaving.set(then, origin); // it has gone too, and leaves once the picture is there
      break;
    }
  }

  /** Which of these things of the captured world are in a hand (not drawn by the layer), from `tick`. */
  private hands(nodes: readonly NodeLike[], tick: number): void {
    for (const n of nodes) {
      const o = this.captured.get(n.id);
      if (!o) continue;
      if (n.gone) { this.hidden.set(o, tick); this.holding.delete(o); } // #8850: out of the world for now (take-parts.ts)
      else if (inHand(this.nodes, n.id)) { if (!this.hidden.has(o)) this.hidden.set(o, tick); this.holding.add(o); }
      else { if (this.hidden.delete(o)) this.again.add(o); this.holding.delete(o); }
    }
  }

  /** #10185: the things in a hand in the scene made from the stream: the layer draws none of them, and they are kept as any
   *  other in a hand is, to be drawn where the world has them once they are set down. */
  knows(held: readonly EntityLike[]): void {
    for (const e of held) { this.stash.set(e.id, e); if (this.holding.has(e.id)) this.handOut.add(e.id); }
  }

  /** #12270: what the layer takes out before its first build, not by a diff of this: its record is kept all the same (`stash`). */
  leaves(layer: LayerLike, ids: readonly string[]): void {
    for (const id of ids) { const e = layer.model?.entities.get(id); if (e && this.hidden.has(id)) this.stash.set(id, e); }
  }

  /** Every thing's state read again from its fields (the kinds' state table has arrived: `setKindFields`). */
  restate(): void {
    this.quiet = null;
    for (const n of this.nodes.values()) {
      if (!n.origin) continue;
      const s = this.stateOf(n);
      if (s) { this.things.set(n.origin, s); this.origins.set(n.id, n.origin); if (!this.ticks.has(n.origin)) this.ticks.set(n.origin, 0); }
    }
  }

  /** A moved thing's world pose, again with every part that moves one (its frame may be what moved); while it is in a
   *  hand it is left where it was last at rest. One neither in nor on a node that has changed since the last time is
   *  where it was. */
  private place(): void {
    if (!this.changed.size) return;
    for (const [id, o] of this.origins) {
      if (!within(this.nodes, id, this.changed)) continue;
      const n = this.nodes.get(id);
      if (!n?.pos || (!this.returned.has(id) && !this.moved.has(o) && !this.riders.has(id) && this.first.get(id) === placeOf(n))) continue;
      const w = placedOf(this.nodes, id);
      if (w) { this.again.add(o); this.moved.set(o, this.sized.has(id) ? { ...w, s: sizeOf(n) } : w); this.returned.delete(id); }
    }
    this.changed.clear();
  }

  /** Things moved before the page opened: a resting thing whose first place in the stream is not where the layer's
   *  captured scene has it. Each is compared once, when the layer has its model. */
  private check(layer: LayerLike | null | undefined): void {
    const m = layer?.model;
    if (!m?.worldPose) return;
    const captured = !layer!.fromStream;
    if (captured && this.whole && !this.asked) { this.asked = true; this.gone(m.entities); }
    if (this.absent.size) {
      const covered = this.covered();
      for (const id of this.absent) if (covered || !this.inView(layer!, id)) { this.absent.delete(id); this.hidden.set(id, 0); }
    }
    if (!this.unchecked.size) return;
    const pass = () => {
      for (const id of this.unchecked) {
        if (inHand(this.nodes, id)) continue; // once it is set down
        this.unchecked.delete(id);
        // a thing removed and placed again under its origin in a later part: its entity is stashed, not in the layer
        const n = this.nodes.get(id), e = n?.origin ? m.entities.get(n.origin) ?? this.stash.get(n.origin) : undefined;
        if (!n?.origin || !e) continue;
        if (captured && toldNow(e, n) !== e) this.later.add(id); // made from something else since that scene
        // a path or an area is world-frame geometry, not a thing set down
        if (e.shape) continue;
        let was: ReturnType<NonNullable<typeof m.worldPose>>;
        try { was = m.worldPose!(e); } catch { continue; }
        const w = placedOf(this.nodes, id);
        const resized = Math.abs(sizeOf(n) - was.s) > 0.002; // made larger or smaller before the page opened
        if (!w || (!resized && Math.hypot(w.p[0] - was.x, w.p[1] - was.y, w.p[2] - was.z) < SAME_M && turnBetween(w.yaw, was.yaw) < SAME_RAD)) continue;
        if (resized) this.sized.add(id);
        this.again.add(n.origin); this.moved.set(n.origin, resized ? { ...w, s: sizeOf(n) } : w); this.origins.set(id, n.origin);
      }
    };
    if (m.readPass) m.readPass(pass); else pass();
  }

  /** The things of a captured scene that the world has no record of: taken away since, so not drawn. Not a body (the bodies'
   *  adapter draws those), nor what the layer has from the stream already. One that comes back is drawn again (`hands`). */
  private gone(entities: ReadonlyMap<string, EntityLike & { by?: unknown }>): void {
    const told = new Set<string>();
    for (const n of this.nodes.values()) if (n.origin) told.add(n.origin);
    for (const [id, e] of entities) if (/^e_/.test(id) && e.by !== 'v2' && !told.has(id)) this.absent.add(id);
  }
  /** Whether the camera may see one of the layer's things, by balls round it: its definition's box, each stretch of a line,
   *  the whole of an outline. A shaped thing has no height of its own: it lies on the ground. */
  private inView(layer: LayerLike, id: string): boolean {
    const m = layer.model!, e = m.entities.get(id), view = layer.viewer?.frustum;
    if (!e) return false;
    if (!view) return true; // the page has not said where it looks (a phone, until its people are loaded)
    const { area, ...lines } = (e.shape ?? {}) as Record<string, unknown> & { area?: number[][] }, line = Object.values(lines).find(Array.isArray) as number[][] | undefined;
    const ball = (x0: number, z0: number, x1: number, z1: number) => { const x = (x0 + x1) / 2, z = (z0 + z1) / 2;
      return view.intersectsSphere({ center: { x, y: m.terrain?.sample(x, z) ?? 0, z }, radius: Math.hypot(x1 - x0, z1 - z0) / 2 + VIEW_M }); };
    if (area) { const xs = area.map((p) => p[0]), zs = area.map((p) => p[1]); return ball(Math.min(...xs), Math.min(...zs), Math.max(...xs), Math.max(...zs)); }
    if (line) return line.some((p, i) => { const q = line[i + 1] ?? p; return ball(p[0], p[1], q[0], q[1]); });
    const at = m.worldPose!(e), box = (m.resolvedDef?.(e.def!) as { size?: { box?: number[] } } | undefined)?.size?.box, by = Math.abs(at.s) || 1;
    return view.intersectsSphere(box ? { center: { x: at.x, y: at.y + box[1] * by / 2, z: at.z }, radius: Math.hypot(...box) * by / 2 + 0.5 } : { center: at, radius: VIEW_M });
  }

  /** The diff for the page's entity layer now, or null (see worldDiff). */
  diff(layer: LayerLike | null | undefined, at: number): WorldDiff | null {
    const d = this.changes(layer, at), made = this.newcomers(layer);
    if (!made) return d;
    const to = d ?? { type: 'edge', kind: 'world-diff', seq: (layer!.seq as number) + 1, at, by: 'engine', diff: { upserts: [], removes: [], defs: [], tiles: [] } } satisfies WorldDiff;
    to.diff.upserts.push(...made.entities); to.diff.defs.push(...made.defs);
    if (made.tick > (to.tick ?? 0)) to.tick = made.tick;
    return to;
  }

  /** The pictures of the things of `later` that the layer is to draw now, with the defs it does not hold; null: none. In a
   *  captured scene only of things it has, and only what their records say (`toldNow`): it says itself what else is in it. */
  private newcomers(layer: LayerLike | null | undefined): { entities: readonly EntityLike[]; defs: readonly { ref: string }[]; tick: number } | null {
    const m = layer?.model;
    if (m && !layer!.fromStream) for (const [o, h] of this.had) { const e = m.entities.get(o); if (e && e !== h.seen) this.later.add(h.id); }
    if (!this.later.size || !this.makes || !layer || !m || typeof layer.seq !== 'number' || layer.seq + 1 === this.sent) return null;
    const ids = new Set<string>();
    for (const id of this.later) {
      const o = this.captured.get(id);
      if (!o) this.later.delete(id); else if (!this.hidden.has(o)) ids.add(id); // one in a hand: once it is set down
    }
    if (!ids.size) return null;
    const made = this.makes(ids, this.nodes), drawn = new Map(made.entities.map((e) => [e.id, e])), held = (m as { defs?: { has(ref: string): boolean } }).defs, entities: EntityLike[] = [];
    let tick = 0, looks = !!layer.fromStream; // the defs go with a thing that has another now, or other params, which may name some
    for (const id of ids) {
      const o = this.captured.get(id)!, kept = this.stash.get(o), had = m.entities.get(o) ?? kept, e = layer.fromStream ? drawn.get(o) : had && this.told(o, had, this.nodes.get(id)!);
      if (!e) { this.later.delete(id); continue; } // nothing draws it, as in the first scene
      if (!had) { entities.push(e); continue; }
      // one the layer has: where it is and how it is stay as they are drawn, what it is made from changes
      const now = { ...had }; for (const k of ['def', 'params', 'shape'] as const) if (e[k] === undefined) delete now[k]; else (now as Record<string, unknown>)[k] = e[k];
      if (!(['def', 'params', 'shape'] as const).some((k) => JSON.stringify(had[k]) !== JSON.stringify(now[k]))) { this.later.delete(id); const h = this.had.get(o); if (h) h.seen = had; continue; }
      if (!layer.fromStream) { tick = Math.max(tick, this.remadeAt.get(o) ?? 0); looks ||= had.def !== now.def || had.params !== now.params; }
      if (m.entities.has(o)) entities.push(now); else this.stash.set(o, now); // kept to be drawn again (worldDiff)
    }
    return entities.length ? { entities, defs: looks ? made.defs.filter((d) => !held?.has(d.ref)) : [], tick } : null;
  }

  /** A thing of a captured scene by that scene and its record of now. */
  private told(o: string, e: EntityLike, n: NodeLike): EntityLike {
    let h = this.had.get(o);
    if (!h) this.had.set(o, h = { id: n.id, own: { def: e.def, params: e.params, shape: e.shape } });
    h.id = n.id;
    return toldNow({ ...e, ...h.own }, n);
  }

  private changes(layer: LayerLike | null | undefined, at: number): WorldDiff | null {
    this.check(layer);
    if (layer?.model && this.capturedGround === undefined) this.capturedGround = layer.fromStream ? null : layer.model.state?.ground?.palette ?? null;
    // colours of its own on a ground that names no palette: over the captured one's (`~` ends the palette's name, own-ground.ts)
    const open = this.ground === null ? this.capturedGround : this.ground?.startsWith('~') ? `${madeOf(this.capturedGround ?? 'grass')}${this.ground}` : this.ground;
    const ground = this.coloured.size && open !== undefined ? withAreas(open ?? 'grass', this.coloured.values()) : open;
    // #9660: asked five times a second, and in a crowd something has nearly always changed since the last time, but only a few
    // things: those are looked at, and those the layer holds another record of. The model's maps have a new `revision` with
    // each edit (world-compiler ModelMap); records are never changed in place.
    const m = layer?.model, entities = (m?.entities as { revision?: object } | undefined)?.revision, defs = (m as { defs?: { revision?: object } } | null | undefined)?.defs?.revision;
    const q = this.quiet, look = q && m && q.defs === defs ? this.again : undefined;
    if (look && q!.entities !== entities) for (const known of [this.things, this.moved]) for (const id of known.keys()) if (m!.entities.get(id) !== this.seen.get(id)) look.add(id);
    const d = worldDiff(layer, this.things, this.weather, at, this.ticks, this.moved, this.tilted, this.hidden, this.stash, ground, this.holding, this.handOut, undefined, this.removing, look, this.palette, this.mood);
    this.quiet = m && typeof layer?.seq === 'number' && entities && defs ? { entities, defs } : null;
    if (!this.quiet) return d;
    if (look) for (const id of look) this.seen.set(id, m!.entities.get(id));
    else { this.seen.clear(); for (const known of [this.things, this.moved]) for (const id of known.keys()) this.seen.set(id, m!.entities.get(id)); }
    this.again.clear();
    for (const e of (d?.diff.upserts ?? []) as EntityLike[]) this.again.add(e.id); // the layer may not have it yet at the next look
    return d;
  }

  /** #8850: these things as the picture has them now, and those gone from the world by now: the diff that puts them, and what
   *  is in or on them, right in the layer; null when they are. Nothing else is in it. */
  hand(layer: LayerLike | null | undefined, nodes: readonly NodeLike[], removed: readonly string[]): WorldDiff | null {
    const ids = new Set([...nodes.map((n) => n.id), ...removed]), only = new Set<string>();
    for (const [id, o] of this.captured) if (within(this.nodes, id, ids)) only.add(o);
    this.frames(nodes);
    for (const id of removed) this.remove(id, 0);
    this.check(layer); // what came in for one that left, or was set down first, stands where the world has it, not where it was last
    return only.size ? worldDiff(layer, this.things, this.weather, 0, this.ticks, this.moved, this.tilted, this.hidden, this.stash, undefined, this.holding, this.handOut, only, this.removing) : null;
  }

  /** K5 (0.135): the moving frames as they stand at the time the page draws (take-parts.ts CarriedParts.frames): a
   *  carry's node where its samples have it, a load lifted or set down only once the picture reaches it. A thing of the
   *  captured world carried in one is moved with it, not left where it was lifted until it is set down. Gives the frames that
   *  have moved: what is in or on them glides to its new place until the next look (WorldEntityLayer.ts), as nobody put it there. */
  frames(nodes: readonly NodeLike[]): ReadonlySet<string> {
    let moves = false;
    const shifted: string[] = [];
    for (const n of nodes) {
      const was = this.nodes.get(n.id);
      if (!was) continue;
      moves = true;
      const now: NodeLike = { ...was, ...n, origin: was.origin };
      if (!n.gone) delete now.gone; // back: what stands on others is read from here again when they move (`hands`)
      if (alike(was, now)) continue; // a frame that stands still is handed on at each step
      if (!stays(was, now) && !isBody(now)) shifted.push(n.id);
      this.changed.add(n.id);
      this.nodes.set(n.id, now);
      // #8850: a place it has only for a moment, which no part's record names
      if (was.origin && !was.origin.includes('/') && now.pos && this.first.has(n.id) && this.first.get(n.id) !== placeOf(now)) this.origins.set(n.id, was.origin);
    }
    // #8364: a thing taken into a hand or set down from one is in it as the picture has it (CarriedParts: until the
    // world's time of the take or put)
    const on = this.ridersOf(shifted);
    this.hands([...nodes, ...on], 0);
    if (moves) this.place();
    this.borne = new Set([...shifted.map((id) => this.captured.get(id)), ...on.map((n) => n.origin)].filter((o) => o !== undefined));
    return new Set(shifted);
  }

  /** The diff to append to the page's edge log now, or null: once per sequence number (while the layer has not applied
   *  it, the same seq is not sent again; whatever is still unlike v2 after it goes in the next). */
  next(layer: LayerLike | null | undefined, at: number): WorldDiff | null {
    const d = this.diff(layer, at);
    if (!d || d.seq === this.sent) { if (!d) this.confirmed.clear(); return null; }
    this.sent = d.seq;
    const back = new Set<string>();
    if (this.confirmed.size) for (const [id, o] of this.origins) if (within(this.nodes, id, this.confirmed)) back.add(o);
    this.confirmed.clear();
    const glides = (d.diff.upserts as EntityLike[]).flatMap((e) => (this.borne.has(e.id) || back.has(e.id) ? [e.id] : []));
    return glides.length ? { ...d, glides } : d;
  }
}

/** The page's edge log with one message appended, kept as the old socket keeps it (useSouls.ts: the last 300). */
export function appendEdge<T>(log: readonly T[], m: T): T[] { return [...log, m].slice(-300);
}

/** B2-4: the page's one edge log on a v2 world: what the Souls said aloud (the bridge's speech, replaced whole as it
 *  grows) and the world diffs (appended), together. A diff stays in it until it falls out of the last 300, however
 *  often the speech changes: the layer may hold one until the picture reaches its tick (applyEdge), and it is sent once. */
export class EdgeLog<T = unknown> {
  private world: T[] = [];
  private speech: readonly T[] | null = null;
  edge: readonly T[] = [];
  step(speech: readonly T[], diff: T | null): readonly T[] {
    if (diff) this.world = appendEdge(this.world, diff);
    if (diff || speech !== this.speech) { this.speech = speech; this.edge = [...speech, ...this.world]; }
    return this.edge;
  }
  /** #8874: whether a diff in it after sequence `after` removes entity `id` (the layer applies none at or before its own). */
  removes(id: string, after: number): boolean {
    return this.world.some((d) => { const w = d as { seq?: number; diff?: { removes?: readonly string[] } }; return (w.seq ?? 0) > after && !!w.diff?.removes?.includes(id); });
  }
}
