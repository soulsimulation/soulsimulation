// The light a creator's own glowing shapes throw on what stands round them, worked out of the shapes themselves: a lantern
// lights the path, a neon sign colours the wall's foot, a pinprick lights nothing. They become the lights a library lamp
// names in its def, so the night draws both the same way.
import type { LookRow } from '../../../../packages/form-rules/src/looks.ts';
import { declaredState, looks } from '../../../../packages/form-rules/src/looks.ts';

type Shape = Record<string, unknown> & { at?: unknown };
type Light = { color: string; range: number; at: [number, number, number] };
export type OwnLights = { lights: Light[]; /** The parts that shine: each its role, or null for a fixed one that always does. */ parts: (string | null)[] };

/** As many lights as a def may name. */
const MOST = 8;
/** Glowing shapes nearer than this (metres) light the ground as one, whatever their reach. */
const TOGETHER = 1.2;
/** The shining side of a lamp's bulb (square metres, at full glow): this much and more lights the ground at full strength. */
const BULB = 0.12;
/** A light that would reach less than this (metres) lights nothing worth a pool; none reaches further than a tall lamp's. */
const LEAST = 2.5, FURTHEST = 14;
/** A flame's light, whatever the logs under it are painted. */
const FIRE = '#ff9448';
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
/** Where a shape shines from: a path's middle, else the shape's own place. */
function middle(s: Shape, at: number[]): [number, number, number] {
  const path = pathOf(s), n = path.length || 1;
  return [0, 1, 2].map((i) => at[i] + path.reduce((d, p) => d + p[i], 0) / n) as [number, number, number];
}

export function ownLights(shapes: readonly unknown[], palette: Readonly<Record<string, string>> = {}, table: unknown = null): OwnLights | null {
  const burns = new Set((Array.isArray(table) ? (table as LookRow[]) : []).filter((r) => r?.do === 'flame').map((r) => r.part));
  const found: { at: [number, number, number]; rgb: number[]; weight: number; part: string | null }[] = [];
  for (const s of shapes as readonly Shape[]) {
    const fire = typeof s.role === 'string' && burns.has(s.role), at = nums(s.at);
    const glow = typeof s.glow === 'number' ? s.glow : fire || s.material === 'emissive' ? 1 : 0;
    if (glow <= 0 || at.length !== 3 || s.when !== undefined) continue;
    const named = typeof s.tint === 'string' ? palette[s.tint] : undefined, own = typeof s.color === 'string' ? s.color : undefined;
    const c = fire ? FIRE : [named, own].find((x) => x && HEX.test(x)) ?? '#ffe9c4';
    const weight = area(s) * glow;
    if (weight > 0) found.push({ at: middle(s, at), rgb: [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16)), weight, part: typeof s.role === 'string' ? s.role : null });
  }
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
    const range = reach(sum), mean = (pick: (f: (typeof found)[number]) => number) => of.reduce((n, f) => n + pick(f) * f.weight, 0) / sum;
    if (range < LEAST) return [];
    // its colour says how strong it is as well: the brightest channel is full for a lamp's bulb and more, less for beads
    const rgb = [0, 1, 2].map((i) => mean((f) => f.rgb[i])), top = Math.max(1, ...rgb), strength = Math.min(1, Math.sqrt(sum / BULB));
    return [{ color: `#${rgb.map((v) => Math.round((v / top) * strength * 255).toString(16).padStart(2, '0')).join('')}`, range: Math.round(range * 100) / 100, at: [0, 1, 2].map((i) => Math.round(mean((f) => f.at[i]) * 1000) / 1000) as [number, number, number], parts: of.map((f) => f.part) }];
  }).sort((a, b) => b.range - a.range).slice(0, MOST);
  return lights.length ? { lights: lights.map(({ parts: _p, ...l }) => l), parts: [...new Set(lights.flatMap((l) => l.parts))] } : null;
}

/** Whether any of the parts that shine does in this state, as the kind's looks table draws them. */
export function shines(parts: readonly (string | null)[], table: unknown, state: Record<string, unknown>, units: Record<string, string> = {}): boolean {
  if (!Array.isArray(table) || !table.length || parts.includes(null)) return true;
  const placed = looks({ table: table as LookRow[], state: declaredState(state, units) });
  return parts.some((p) => { const at = placed[p!]; return !at || (at.show !== false && at.glow_permille !== 0 && at.flame_permille !== 0); });
}
