// The native carry playback of a past window (history.ts): one seeked bundle fed through a window's bridge and, for a
// native carry, the window's fork of the page's carried parts. Loaded the first time a past window is played, so the
// page's first load does not carry it (the bundle gate: history.ts is in a chunk every visitor loads).
import type { HeldEntry, HeldSet } from '../../../../mars/viewer/app/engine-view/held-entry.ts';
import type { CarriedParts } from './take-parts.ts';
import type { V2Bridge } from './bridge.ts';
import type { Seeked } from './history-worker.ts';
import type { NativePose } from './recorded-carry.ts';
import { entityId } from './entity-id.ts';
import { layerDraws } from './layer-draws.ts';
import { TICK_US } from './tick.ts';
import { TICKS, type RecordedChunk } from './takes.ts';

/** Feeds bundle `s` to `bridge` (and `parts`), calling `take` after each change and each `step` µs of quiet between a
 *  timeline's transitions. A validated timeline starts with an as-at baseline, then exact source-ordered replacements
 *  and removals: future births, frames or membership are not applied to the baseline; bridge chunks are collected as
 *  each change lands. `first`: the window's first bundle, which plays from the moment asked for. */
export function feedBundle(s: Seeked, bridge: V2Bridge, parts: CarriedParts | undefined, take: () => void, first: boolean, step: number): void {
  const feed = (time: number, nodes: Seeked['nodes'], removed: string[], samples: Seeked['samples'], carryChanges: Seeked['carryChanges']) => {
    const message = { t: 'part' as const, p: { number: 0, from: time, to: time, nodes, removed, samples, carryChanges, ...(s.courses ? { courses: s.courses } : {}) } };
    bridge.receive(message); parts?.recorded.wholeTo(time); parts?.receive(message); take();
  };
  if (s.timeline) {
    const origin = s.timeline.from, changes = s.carryChanges ?? [];
    // Initial nodes already include every effect <= origin. Earlier carry events retain assignment provenance only.
    feed(origin, s.nodes, [], s.samples, changes.filter((c) => c.at <= origin && !c.pose));
    let last = origin;
    for (const t of s.timeline.transitions) {
      const quiet = (q: number) => { bridge.receive({ t: 'pointer', p: { newest: null, newestTo: null, period: 0, anchorWorld: 0, anchorWallMs: 0, quietUntil: q } }); take(); };
      for (let q = last + step; q < t.at; q += step) quiet(q);
      if (t.at - last > TICKS * TICK_US && !t.samples.length) quiet(t.at); // the seconds before a change are made before it is known, so they show what was
      feed(t.at, t.nodes, t.removed, t.samples, changes.filter((c) => last < c.at && c.at <= t.at)); last = t.at;
    }
    const remaining = changes.filter((c) => c.at > last);
    if (remaining.length) feed(Math.max(last, ...remaining.map((c) => c.at)), [], [], [], remaining);
  } else {
    if (parts) throw Error('history: validated node timeline required for native carry playback');
    feed(first ? s.at : s.start, s.nodes, [], s.samples, s.carryChanges);
  }
}

/** #9849: what the world layer is told of a thing at a past moment, by the layer's id for it: its record, and where it was
 *  (`pose`; null while it is in a hand, or not in the world). */
export type PastThings = Record<string, { entry: HeldEntry; pose: NativePose | null }>;

/** #9849: the things that are in a hand at any time in a past window, and where each is at a moment of it. Whether one is in
 *  a hand is read from what the bodies are drawn with (`entities`), so it is never in a hand and at a place at once. */
export function thingsHeld(chunks: Iterable<RecordedChunk>, { recorded }: CarriedParts, bodies: ReadonlyMap<string, string>): (entities: Record<string, { state?: Record<string, unknown> }>, at: number) => PastThings {
  const things = new Map<string, HeldEntry>();
  for (const c of chunks) for (const [, , what, set] of (c.take as { changes: [number, string, string, unknown][] }).changes) if (what === 'heldEntries') for (const e of (set as HeldSet | undefined)?.entries ?? []) things.set(e.id, e);
  const inBody = (id: string, at: number) => { for (let n = recorded.nodeAt(id, at), k = 0; n && k < 32; k++) { if (bodies.has(n.id)) return true; n = n.parent === null ? null : recorded.nodeAt(n.parent, at); } return false; };
  return (entities, at) => {
    const held = new Set<string>(), out: PastThings = {};
    for (const e of Object.values(entities)) for (const x of (e.state?.heldEntries as HeldSet | undefined)?.entries ?? []) held.add(x.id);
    for (const [id, entry] of things) {
      // a hand has it from the tick after the change on: until then it is where the tick before had it
      const when = inBody(id, at) ? Math.floor(at / TICK_US + 1e-6) * TICK_US : at, n = recorded.nodeAt(id, when);
      const pose = held.has(id) || !n ? null : recorded.pose(id, when);
      if (pose || held.has(id) || !n) out[entry.origin && layerDraws(entry as { kind: string; origin: string }) ? entry.origin : entityId(id)] = { entry, pose };
    }
    return out;
  };
}
