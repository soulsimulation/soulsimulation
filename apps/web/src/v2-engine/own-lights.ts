// The light a creator's own glowing shapes throw on what stands round them, worked out of the shapes themselves: a lantern
// lights the path, a neon sign colours the wall's foot, a pinprick lights nothing. They become the lights a library lamp
// names in its def, so the night draws both the same way.
import * as THREE from 'three';
import type { LookRow } from '../../../../packages/form-rules/src/looks.ts';
import { declaredState, looks } from '../../../../packages/form-rules/src/looks.ts';

type Shape = Record<string, unknown> & { at?: unknown };
type Light = { color: string; range: number; at: [number, number, number] };
export type OwnLights = { /** How much stronger its glow is drawn than its paint alone would (kit.mesh.ts `glow_gain`): 1, 2, 4 or 8. */ gain: number; lights: Light[]; /** The parts that shine: each its role, or null for a fixed one that always does. */ parts: (string | null)[] };

/** As many lights as a def may name. */
const MOST = 8;
/** Glowing shapes nearer than this (metres) light the ground as one, whatever their reach. */
const TOGETHER = 1.2;
/** The shining side of a lamp's bulb (square metres, at full glow): this much and more lights the ground at full strength. */
const BULB = 0.12;
/** A light that would reach less than this (metres) lights nothing worth a pool; none reaches further than a tall lamp's. */
const LEAST = 2.5, FURTHEST = 14;
/** A flame lights what stands round it however small it is: one on a wick reaches this far (metres) and half as far again as
 *  its size alone says, is this strong (a street lamp is 1), and paler than a fire: with a fire's
 *  tone the wood and the skin beside it are orange, with a street lamp's the grass is lime. A larger one's size says more. */
const WICK = 2.2, WICK_STRENGTH = 0.65, WICK_TONE = [255, 207, 146];
/** A flame's light, whatever the logs under it are painted; and how much of the shape it plays in shines, so that a fire
 *  reaches as far as the library's do. */
const FIRE = '#ff9448', FLAMES = 0.25;
const HEX = /^#[0-9a-f]{6}$/i;
const nums = (v: unknown): number[] => (Array.isArray(v) ? v.filter((x): x is number => typeof x === 'number' && Number.isFinite(x)) : typeof v === 'number' && Number.isFinite(v) ? [v] : []);

const pathOf = (s: Shape): number[][] => (Array.isArray(s.path) ? (s.path as unknown[]).map(nums).filter((p) => p.length === 3) : []);
/** A shape's shining side in square metres: its two longest sides, or the length of its path by its thickness. */
function area(s: Shape): number {
  const path = pathOf(s), long = path.slice(1).reduce((d, p, i) => d + Math.hypot(p[0] - path[i][0], p[1] - path[i][1], p[2] - path[i][2]), 0);
  const across = 2 * Math.max(0, ...nums(s.r), ...nums(s.r2)), scale = nums(s.scale), k = scale.length ? Math.max(...scale.map(Math.abs)) : 1;
  const outline = (['profile', 'polygon'] as const).flatMap((n) => (Array.isArray(s[n]) ? (s[n] as unknown[]).map(nums).filter((p) => p.length === 2) : [])), wide = [0, 1].map((i) => outline.length ? Math.max(...outline.map((p) => p[i])) - Math.min(...outline.map((p) => p[i])) : 0);
  // a hoop shines with its tube, not with the hole in it
  if (s.kind === 'torus' || s.kind === 'ring') return Math.PI * 2 * Math.max(0, ...nums(s.r)) * 2 * (nums(s.r2)[0] ?? 0.1) * k * k;
  if (long) return long * (across || Math.max(...wide) || 0.05) * k * k;
  const sides = [...nums(s.size), ...(across ? [across, across] : []), ...nums(s.h), ...wide].sort((x, y) => y - x);
  return (sides[0] ?? 0) * (sides[1] ?? 0) * k * k;
}
/** A point of the shape that shines: the middle of its path, a hoop's rim, else the shape's own place. Its halo is drawn there. */
function shiningAt(s: Shape, at: number[]): [number, number, number] {
  const path = pathOf(s), r = nums(s.r)[0] ?? 0.5, [pitch, yaw, roll] = [s.pitch, s.yaw, s.roll].map((v) => nums(v)[0] ?? 0), k = nums(s.scale);
  const p = path.length ? path[Math.floor(path.length / 2)] : s.kind === 'torus' ? [0, -r, 0] : s.kind === 'ring' ? [r, 0, 0] : [0, 0, 0];
  return new THREE.Vector3(p[0] * (k[0] ?? 1), p[1] * (k[1] ?? 1), p[2] * (k[2] ?? 1)).applyEuler(new THREE.Euler(pitch, yaw, roll, 'YXZ')).add(new THREE.Vector3(at[0], at[1], at[2])).toArray();
}
/** How bright a painted colour is, 0 to 1, by its brightest channel as light: a dark green strand shines far less than a white one. */
const bright = (rgb: readonly number[]) => (Math.max(...rgb) / 255) ** 2.2;

export function ownLights(shapes: readonly unknown[], palette: Readonly<Record<string, string>> = {}, table: unknown = null): OwnLights | null {
  const rows = Array.isArray(table) ? (table as LookRow[]) : [], burns = new Set(rows.filter((r) => r?.do === 'flame').map((r) => r.part));
  // a lamp whose bulb its table alone makes glow; under a flame it is the embers
  const lamp = !burns.size && rows.some((r) => r?.do === 'glow' && r.part === 'light');
  const found: { at: [number, number, number]; rgb: number[]; side: number; weight: number; fire: boolean; part: string | null }[] = [];
  for (const s of shapes as readonly Shape[]) {
    const fire = s.role === 'flame' || (typeof s.role === 'string' && burns.has(s.role)), at = nums(s.at);
    const glow = fire ? 1 : typeof s.glow === 'number' ? s.glow : s.material === 'emissive' || (lamp && s.role === 'light') ? 1 : 0;
    if (glow <= 0 || at.length !== 3 || s.when !== undefined) continue;
    const named = typeof s.tint === 'string' ? palette[s.tint] : undefined, own = typeof s.color === 'string' ? s.color : undefined;
    const c = fire ? FIRE : [named, own].find((x) => x && HEX.test(x)) ?? '#ffe9c4';
    const rgb = [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16)), side = area(s) * (fire ? FLAMES : 1), weight = side * glow * bright(rgb);
    if (weight > 0) found.push({ at: shiningAt(s, at), rgb, side, weight, fire, part: typeof s.role === 'string' ? s.role : null });
  }
  if (!found.length) return null;
  // what lights the grass is the brightest thing there: a glow of a dark paint shines stronger, in steps (each is a
  // material of its own)
  const lit = found.filter((f) => !f.fire), much = lit.reduce((n, f) => n + f.side, 0), pale = much ? lit.reduce((n, f) => n + f.side * bright(f.rgb), 0) / much : 1;
  const gain = pale < 0.1 ? 8 : pale < 0.2 ? 4 : pale < 0.45 ? 2 : 1;
  found.sort((a, b) => b.weight - a.weight);
  const reach = (weight: number) => Math.min(FURTHEST, 13 * Math.sqrt(Math.sqrt(weight)));
  // the strongest first; what shines in about the same colour within a good part of a light's own reach adds to it and makes
  // no pool of its own; another colour does, or a neon sign of three would throw one white light
  const alike = (a: number[], b: number[]) => { const [m, n] = [a, b].map((c) => Math.max(1, ...c)); return a.every((x, i) => Math.abs(x / m - b[i] / n) < 0.35); };
  const near: { of: typeof found; sum: number }[] = [];
  for (const f of found) {
    const group = near.find((g) => alike(g.of[0].rgb, f.rgb) && Math.hypot(g.of[0].at[0] - f.at[0], g.of[0].at[2] - f.at[2]) < Math.max(TOGETHER, 0.35 * reach(g.sum)));
    if (group) { group.of.push(f); group.sum += f.weight; } else near.push({ of: [f], sum: f.weight });
  }
  const lights = near.flatMap(({ of, sum }): (Light & { parts: (string | null)[] })[] => {
    const flame = of.some((f) => f.fire), range = flame ? Math.max(reach(sum), WICK + 0.5 * reach(sum)) : reach(sum), mean = (pick: (f: (typeof found)[number]) => number) => of.reduce((n, f) => n + pick(f) * f.weight, 0) / sum;
    if (range < LEAST) return [];
    // its colour says how strong it is as well: the brightest channel is full for a lamp's bulb and more, less for beads, and
    // less for what shines faintly however large it is
    const size = Math.min(1, Math.sqrt(sum / BULB)) * Math.min(1, Math.sqrt(sum / of.reduce((n, f) => n + f.side, 0))), wick = flame && size < WICK_STRENGTH;
    const rgb = wick ? WICK_TONE : [0, 1, 2].map((i) => mean((f) => f.rgb[i])), top = Math.max(1, ...rgb), strength = wick ? WICK_STRENGTH : size;
    // it stands at the shape nearest the middle of them, so that its halo is on something that shines
    const heart = [0, 1, 2].map((i) => mean((f) => f.at[i])), off = (f: (typeof found)[number]) => Math.hypot(...f.at.map((x, i) => x - heart[i])), at = of.reduce((a, f) => (off(f) < off(a) ? f : a)).at;
    return [{ color: `#${rgb.map((v) => Math.round((v / top) * strength * 255).toString(16).padStart(2, '0')).join('')}`, range: Math.round(range * 100) / 100, at: at.map((x) => Math.round(x * 1000) / 1000) as [number, number, number], parts: of.map((f) => f.part) }];
  }).sort((a, b) => b.range - a.range).slice(0, MOST);
  return { gain, lights: lights.map(({ parts: _p, ...l }) => l), parts: [...new Set(lights.flatMap((l) => l.parts))] };
}

/** #12091: many small lamps give one spot no more than `most`, less than a street lamp's peak: however many stand on a table they light
 *  the table, not the street. Each gives way by the fullest spot among its own and its near neighbours', on its own storey. */
export function shareSpots(pools: readonly { x: number; z: number; base?: number; radius: number; intensity: number; color: string }[], most: number): void {
  const by = [...pools].sort((a, b) => a.x - b.x), wide = 2 * Math.max(0, ...by.map((p) => p.radius)), c = new THREE.Color();
  const own = by.map((p) => { c.set(p.color); return p.intensity * Math.max(c.r, c.g, c.b); }), sum = [...own], near: [number, number][] = [];
  for (let i = 0; i < by.length; i++) for (let j = i + 1; j < by.length && by[j].x - by[i].x < wide; j++) {
    const a = by[i], b = by[j], d2 = (a.x - b.x) ** 2 + (a.z - b.z) ** 2;
    if (d2 > wide * wide || Math.abs((a.base ?? 0) - (b.base ?? 0)) > 0.5) continue;
    sum[i] += own[j] * Math.exp(-d2 / b.radius ** 2); sum[j] += own[i] * Math.exp(-d2 / a.radius ** 2); near.push([i, j]);
  }
  const full = [...sum]; for (const [i, j] of near) { full[i] = Math.max(full[i], sum[j]); full[j] = Math.max(full[j], sum[i]); }
  by.forEach((p, i) => { if (full[i] > most) p.intensity *= most / full[i]; });
}

type Def = { components?: { light?: unknown; lights?: unknown }; make?: unknown; palette?: unknown };
const given = new WeakMap<object, OwnLights | null>();
/** The light of a thing whose def names none: of its flames and its lamp's bulb (`light`), by its shapes and its looks table.
 *  Worked out once for each def. What else shines on it, a screen or a button, is seen and lights nothing. */
export function lampLights(def: Def): OwnLights | null {
  if (def.components?.light || def.components?.lights) return null;
  let has = given.get(def);
  if (has === undefined) {
    const args = (def.make as { args?: { shapes?: Shape[]; looks_table?: LookRow[] } } | undefined)?.args, table = args?.looks_table;
    const own = (s: Shape) => s?.role === 'flame' || s?.role === 'light' || !!table?.some((r) => r.do === 'flame' && r.part === s?.role);
    const all = args?.shapes?.some(own) ? ownLights(args.shapes.filter(own), (def.palette ?? {}) as Record<string, string>, table) : null;
    given.set(def, has = all?.lights.length ? all : null);
  }
  return has;
}
/** Whether they shine in a thing's state (what it does not say is as its def has it). */
export function lampLit(def: Def & { state?: unknown }, { parts }: OwnLights, state: Record<string, unknown> = {}): boolean {
  const args = (def.make as { args?: { looks_table?: unknown; looks_units?: Record<string, string> } }).args;
  return shines(parts, args?.looks_table, { ...Object.fromEntries(Object.entries(def.state ?? {}).map(([k, f]) => [k, (f as { default?: unknown }).default])), ...state }, args?.looks_units);
}

/** Whether any of the parts that shine does in this state, as the kind's looks table draws them. */
export function shines(parts: readonly (string | null)[], table: unknown, state: Record<string, unknown>, units: Record<string, string> = {}): boolean {
  if (!Array.isArray(table) || !table.length || parts.includes(null)) return true;
  const placed = looks({ table: table as LookRow[], state: declaredState(state, units) });
  return parts.some((p) => { const at = placed[p!]; return !at || (at.show !== false && at.glow_permille !== 0 && at.flame_permille !== 0); });
}

/** The lights a record names for its uploaded model (`looks.lights`: `at` in the model's own frame and `reach_mm`, whole
 *  millimetres, and a colour), as its def's: a model's glow is known only once its file has come. A malformed one is left out. */
export function saidLights(said: unknown): Light[] {
  const lights = (Array.isArray(said) ? said : []).flatMap((v): Light[] => {
    const l = v as { at?: unknown; reach_mm?: unknown; color?: unknown } | null, at = nums(l?.at);
    if (at.length !== 3 || typeof l!.reach_mm !== 'number' || !(l!.reach_mm > 0)) return [];
    return [{ at: at.map((x) => x / 1000) as [number, number, number], range: Math.min(FURTHEST, Math.max(LEAST, l!.reach_mm / 1000)), color: typeof l!.color === 'string' && HEX.test(l!.color) ? l!.color.toLowerCase() : '#ffe9c4' }];
  });
  return lights.slice(0, MOST);
}
