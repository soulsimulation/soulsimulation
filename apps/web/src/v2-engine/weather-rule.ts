// #11040: the rule of its creator's a world's weather comes from (#10895), for the time panel's line, and every rule of its
// own a world goes by, for the line under Explore's heading. The world writes them on its own node
// (`replica::addons::F_ADDONS`, sky-record.ts `rules`): `{1: {1: the weather's row, 2: the pace's, 3: an act's}, 2: since}`. The
// weather's row is `["rule:" and its name, module]` and its time the outer `since`; another's is `["rule:" and its name,
// module, since]`. The inner map is empty once the world goes by the engine's own again. A tiny store, as world-zone.ts is.
import { F } from './source/sky-record.ts';

/** Its name as its maker wrote it, and the world time, µs, since when the weather goes by it. */
export type WeatherRule = { name: string; since: number };

/** What a rule answers, by its number in the record; one this page doesn't know is passed over. */
const ASKED = { 1: 'the weather', 2: 'how fast everybody goes', 3: 'what may be done' } as const;
export type WorldRule = WeatherRule & { on: keyof typeof ASKED };

/** The rules of its own that the world node's sky fields name; one with no name a rule can have is left out. */
export function rulesOf(sky: Partial<Record<number, unknown>> | null | undefined): WorldRule[] {
  const field = sky?.[F.rules], rows = field instanceof Map ? field.get(1) : null;
  if (!(rows instanceof Map)) return [];
  return ([1, 2, 3] as const).flatMap((on) => {
    const row = rows.get(on), name = Array.isArray(row) && typeof row[0] === 'string' ? /^rule:([a-z][a-z0-9_-]{0,39})$/.exec(row[0])?.[1] : undefined;
    return name === undefined ? [] : [{ on, name, since: Number((on === 1 ? (field as Map<number, unknown>).get(2) : (row as unknown[])[2]) ?? 0) }];
  });
}
/** The weather's, or null: none, or no name a rule can have. */
export function ruleOf(sky: Partial<Record<number, unknown>> | null | undefined): WeatherRule | null {
  const rule = rulesOf(sky).find((r) => r.on === 1);
  return rule ? { name: rule.name, since: rule.since } : null;
}
const spoken = (name: string) => name.replace(/[_-]+/g, ' ').trim();

/** Explore's line: what in this world goes by a rule of its own, each rule's name in quotes; null when nothing does. */
export function rulesLine(rules: readonly WorldRule[]): string | null {
  return rules.length ? `This world has rules of its own: ${rules.map((r) => `${ASKED[r.on]} (“${spoken(r.name)}”)`).join(', ')}.` : null;
}

/** The panel's line for a moment at world time `at`, µs (null: now); null when no rule held then. */
export function ruleLine(rule: WeatherRule | null, at: number | null): string | null {
  if (!rule || (at !== null && !(at >= rule.since))) return null;
  return `The weather here comes from a rule of this world's creator: ${spoken(rule.name)}.`;
}

let held: WeatherRule | null = null, all: readonly WorldRule[] = [];
const listeners = new Set<() => void>();
export const weatherRule = (): WeatherRule | null => held;
export const worldRules = (): readonly WorldRule[] => all;
/** The world node's sky fields, as the stream last gave them (world-state.ts). */
export function setWeatherRule(sky: Partial<Record<number, unknown>> | undefined): void {
  const next = rulesOf(sky);
  if (JSON.stringify(next) === JSON.stringify(all)) return;
  const weather = ruleOf(sky);
  if (weather?.name !== held?.name || weather?.since !== held?.since) held = weather;
  all = next;
  for (const f of listeners) f();
}
export function subscribeWeatherRule(f: () => void) { listeners.add(f); return () => { listeners.delete(f); }; }
