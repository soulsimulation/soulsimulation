// #11040: the rule of its creator's a world's weather comes from (#10895), for the time panel's line. The world writes it
// on its own node (`replica::addons::F_ADDONS`, sky-record.ts `rules`): `{1: {1: ["rule:" and its name, module]}, 2: since}`,
// the inner map empty once the weather is the engine's own again. A tiny store, as world-zone.ts is.
import { F } from './source/sky-record.ts';

/** Its name as its maker wrote it, and the world time, µs, since when the weather goes by it. */
export type WeatherRule = { name: string; since: number };

/** The rule the world node's sky fields name, or null: none, or no name a rule can have. */
export function ruleOf(sky: Partial<Record<number, unknown>> | null | undefined): WeatherRule | null {
  const field = sky?.[F.rules], rules = field instanceof Map ? field.get(1) : null, row = rules instanceof Map ? rules.get(1) : null;
  const name = Array.isArray(row) && typeof row[0] === 'string' ? /^rule:([a-z][a-z0-9_-]{0,39})$/.exec(row[0])?.[1] : undefined;
  return name === undefined ? null : { name, since: Number((field as Map<number, unknown>).get(2) ?? 0) };
}

/** The panel's line for a moment at world time `at`, µs (null: now); null when no rule held then. */
export function ruleLine(rule: WeatherRule | null, at: number | null): string | null {
  if (!rule || (at !== null && !(at >= rule.since))) return null;
  return `The weather here comes from a rule of this world's creator: ${rule.name.replace(/[_-]+/g, ' ').trim()}.`;
}

let held: WeatherRule | null = null;
const listeners = new Set<() => void>();
export const weatherRule = (): WeatherRule | null => held;
/** The world node's sky fields, as the stream last gave them (world-state.ts). */
export function setWeatherRule(sky: Partial<Record<number, unknown>> | undefined): void {
  const next = ruleOf(sky);
  if (next?.name === held?.name && next?.since === held?.since) return;
  held = next;
  for (const f of listeners) f();
}
export function subscribeWeatherRule(f: () => void) { listeners.add(f); return () => { listeners.delete(f); }; }
