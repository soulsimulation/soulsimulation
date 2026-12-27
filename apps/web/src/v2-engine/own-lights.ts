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
/** Glowing shapes nearer than this (metres) light the ground as one. */
const TOGETHER = 1.2;
/** A light that would reach less than this (metres) lights nothing worth a pool; none reaches further than a tall lamp's. */
const LEAST = 2.5, FURTHEST = 14;
/** A flame's light, whatever the logs under it are painted. */
const FIRE = '#ff9448';
const HEX = /^#[0-9a-f]{6}$/i;
const nums = (v: unknown): number[] => (Array.isArray(v) ? v.filter((x): x is number => typeof x === 'number' && Number.isFinite(x)) : typeof v === 'number' && Number.isFinite(v) ? [v] : []);

/** The two longest sides of a shape, as one length: a tube of light counts by its area, not by its length alone. */
function across(s: Shape): number {
  const path = Array.isArray(s.path) ? (s.path as unknown[]).map(nums) : [], long = path.slice(1).reduce((d, p, i) => d + Math.hypot(...p.map((x, k) => x - (path[i][k] ?? 0))), 0);
  const r = Math.max(0, ...nums(s.r)), ring = s.kind === 'torus' ? 2 * r : 0;
  const sides = [...nums(s.size), ...(ring ? [ring, ring] : r ? [2 * r, 2 * r] : []), ...nums(s.h), ...(long ? [long] : [])].sort((a, b) => b - a);
  const scale = nums(s.scale), k = scale.length ? Math.max(...scale.map(Math.abs)) : 1;
  return Math.sqrt((sides[0] ?? 0) * (sides[1] ?? sides[0] ?? 0)) * k;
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
    const weight = across(s) * glow;
    if (weight > 0) found.push({ at: at as [number, number, number], rgb: [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16)), weight, part: typeof s.role === 'string' ? s.role : null });
  }
  found.sort((a, b) => b.weight - a.weight);
  const near: (typeof found)[] = [];
  for (const f of found) {
    const group = near.find((g) => Math.hypot(g[0].at[0] - f.at[0], g[0].at[2] - f.at[2]) < TOGETHER);
    if (group) group.push(f); else near.push([f]);
  }
  const lights = near.flatMap((g): (Light & { parts: (string | null)[] })[] => {
    const sum = g.reduce((n, f) => n + f.weight, 0), mean = (pick: (f: (typeof g)[number]) => number) => g.reduce((n, f) => n + pick(f) * f.weight, 0) / sum;
    const range = Math.min(FURTHEST, 13 * Math.sqrt(sum));
    if (range < LEAST) return [];
    // a dim colour is still a light: its strength is in the reach, so its brightest channel is full
    const rgb = [0, 1, 2].map((i) => mean((f) => f.rgb[i])), top = Math.max(1, ...rgb);
    return [{ color: `#${rgb.map((v) => Math.round((v / top) * 255).toString(16).padStart(2, '0')).join('')}`, range: Math.round(range * 100) / 100, at: [0, 1, 2].map((i) => Math.round(mean((f) => f.at[i]) * 1000) / 1000) as [number, number, number], parts: g.map((f) => f.part) }];
  }).sort((a, b) => b.range - a.range).slice(0, MOST);
  return lights.length ? { lights: lights.map(({ parts: _p, ...l }) => l), parts: [...new Set(lights.flatMap((l) => l.parts))] } : null;
}

/** Whether any of the parts that shine does in this state, as the kind's looks table draws them. */
export function shines(parts: readonly (string | null)[], table: unknown, state: Record<string, unknown>, units: Record<string, string> = {}): boolean {
  if (!Array.isArray(table) || !table.length || parts.includes(null)) return true;
  const placed = looks({ table: table as LookRow[], state: declaredState(state, units) });
  return parts.some((p) => { const at = placed[p!]; return !at || (at.show !== false && at.glow_permille !== 0 && at.flame_permille !== 0); });
}
