// #11249: a boat a creator puts down with Build lies on the water, not on the bed under it. The world takes the height it is
// given, on water as on the ground, so whoever places a thing says it. What floats is read from the kind's entry: a vehicle
// that goes on deep water, or a look tagged `boat` (as creator-kinds.ts draws it). No kind is named.
import { distPolyline, pointInPoly } from '@souls/ground';
import type { BuildNode } from './creator-build.ts';
import { Waters } from './waters.ts';

type Nodes = ReadonlyMap<string, BuildNode & { waterLevel?: number; entry?: unknown }>;
type Entry = { kind?: unknown; vehicle?: { ground?: unknown }; looks?: { shape?: { tags?: unknown } } } | null;
/** A place on the open ground, m: where, and how high the ground is there. */
export type Place = { x: number; z: number; ground: number };
/** Water at least this deep floats a hull, m, as in the world (v2/crates/sim, courses/punts.rs `FLOAT_DEPTH`). */
const DEEP = .12;
/** What is this near to the ground or to the water's level rests on it, m. */
const RESTS = .05;

const read = new WeakMap<Uint8Array, Entry>();
/** What a kind's record says it is, when the world itself defined it (creator-kinds.ts reads the same bytes); each is read once. */
function defined(nodes: Nodes, kind: string): Entry {
  for (const { defines, entry } of nodes.values()) if (defines === kind && entry instanceof Uint8Array) {
    if (!read.has(entry)) { let e: Entry = null; try { e = JSON.parse(new TextDecoder().decode(entry)) as Entry; } catch { /* the page draws no such kind either */ } read.set(entry, e); }
    return read.get(entry)!;
  }
  return null;
}
/** Whether things of `kind` float: by the world's `entries`, or by its own record when the world defined it. No when neither says. */
export function floats(nodes: Nodes, kind: string, entries: readonly unknown[] | null): boolean {
  const plain = kind.split('@')[0], e = entries?.find((x) => (x as Entry)?.kind === plain) as Entry | undefined ?? defined(nodes, kind), tags = e?.looks?.shape?.tags;
  return e?.vehicle?.ground === 'deep_water' || Array.isArray(tags) && tags.includes('boat');
}

/** How high one that floats rests there: on the water where that is deep enough, else on the ground. */
export function restsAt(nodes: Nodes, { x, z, ground }: Place): number {
  const waters = new Waters(); let level: number | null = null;
  waters.take([...nodes.values()].filter((n) => n.waterLevel !== undefined || /:ground(@|$)/.test(n.kind)), [], true);
  for (const w of waters.list) if (w.area ? pointInPoly(x, z, w.area) : w.path && distPolyline(x, z, w.path) < (w.w ?? 4) / 2) level = w.level;
  return level !== null && level - ground >= DEEP ? level : ground;
}

/** The height of one that floats and is moved from height `y`: it rests at the new place when it rested at the old one, on the water or on
 *  the ground (a bed too), else it is as far over the ground as it was, like any thing. */
export function movedTo(nodes: Nodes, y: number, from: Place, to: Place): number {
  const rested = Math.abs(y - from.ground) < RESTS || Math.abs(y - restsAt(nodes, from)) < RESTS;
  return rested ? restsAt(nodes, to) : y + to.ground - from.ground;
}
