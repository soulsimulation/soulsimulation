// #10945: a written-out world for the tests of Broadcast's director: who is where, and what the page's facts say happens when.
import type { Happening, Over, What } from '../src/camera/happenings.ts';
import type { WorldFacts } from '../src/camera/world-facts.ts';
import type { World } from '../src/camera/directors/newsroom.ts';

/** `end`: when it is over; `known`: told beforehand; `quiet`: a talk that fell silent (nobody said that it is over). */
export type Fact = { what: What; who: string[]; from: number; end?: number; begun?: number; target?: string; known?: boolean; quiet?: boolean; /** An act or activity in which nobody moves. */ still?: boolean; limbs?: string[] };
export type Spot = readonly [number, number];
export type Town = { souls: Record<string, Spot>; facts: Fact[]; views?: number; /** In a thing that moves. */ in?: Record<string, string> };
export const S = 1e6;
export const line = (who: string, to: string, from: number, end: number): Fact => ({ what: 'line', who: [who], target: to, from, end, known: true });
/** Lines at these times, 2 s each, and the talk they make as the page's facts have it: over 8 s after the last of a run. */
export function talk(who: string[], at: number[], left?: number): Fact[] {
  const out = at.map((t, i) => line(who[i % who.length], who[(i + 1) % who.length], t, t + 2)); let from = at[0], last = from + 2;
  for (const t of [...at.slice(1), Infinity]) { if (t - last > 8) { const cut = left !== undefined && left > from && left < last + 8; out.push({ what: 'talk', who, from, end: cut ? left : last + 8, quiet: !cut }); from = t; } last = t + 2; }
  return out;
}
export const activity = (who: string[], from: number, end?: number): Fact => ({ what: 'activity', who, from, begun: from, end });
export const works = (who: string, from: number, end: number, target: string): Fact => ({ what: 'act', who: [who], from, begun: from, end, target });

export function world(town: Town): World {
  // (in an act and an activity everybody moves, from its start to its end)
  const moves = town.facts.flatMap((f) => (f.what === 'activity' || f.what === 'act') && !f.still && !f.limbs && f.begun !== undefined ? f.who.map((id): Fact => ({ what: 'move', who: [id], from: f.begun!, end: f.end })) : []);
  const all = [...town.facts, ...moves].map((f, i): { h: Happening; f: Fact } => ({ f, h: { id: `f${i}`, what: f.what, name: null, who: f.who, ...(f.limbs ? { limbs: f.limbs } : {}), target: f.target ?? null, since: f.from * S, begun: f.begun === undefined ? null : f.begun * S, ends: { sure: 'open', at: null, by: null }, ended: null } }));
  const told = (t: number, { h, f }: { h: Happening; f: Fact }): Happening => {
    const end = f.end === undefined ? null : f.end * S;
    if (end !== null && f.known) return { ...h, ends: { sure: 'known', at: end, by: end } };
    return end !== null && end <= t && !f.quiet ? { ...h, ended: { at: end, how: 'done' } } : h;
  };
  const happenings = {
    to: 0, now: (t: number) => all.filter(({ f }) => f.from * S <= t && (f.end ?? Infinity) * S > t).map((x) => told(t, x)),
    over: (since: number, t: number): Over[] => all.filter(({ f }) => f.end !== undefined && f.end * S > since && f.end * S <= t).map((x) => ({ happening: told(t, x), at: x.f.end! * S, how: 'done' })).sort((a, b) => a.at - b.at),
  };
  const facts = { version: 1, happenings, of: (id: string) => ({ soul: 'some', ride: town.in?.[id] ? { id: town.in[id], moving: true } : null }), at: () => null };
  return { facts: facts as unknown as WorldFacts, nodeOf: new Map(Object.keys(town.souls).map((id) => [id, id])) };
}
