// #11033: what struck a sound in a past window (a chime rung), for the sound layer while the page shows it. The live page learns of
// a stroke from its parts' rows (camera/world-facts.ts); a recorded minute holds the same rows, with their times.
import { strikesOf, type Strike, type Struck } from '../gen-mesh/struck.ts';
import type { Seeked } from './history-worker.ts';
import { kindEntriesGeneration, kindEntry } from './kind-entries.ts';
import type { Happened } from './source/sound-record.ts';
import type { NodeRec } from './source/source.ts';

/** Where a thing was and what it was, at a moment of the window (recorded-carry.ts). */
type Then = { nodeAt(id: string, at: number): NodeRec | null; pose(id: string, at: number): { p: readonly [number, number, number] } | null };

/** The strokes of the bundles a window was made of, oldest first, each where its thing was then: read when asked for, and again once
 *  the library's entries have changed (#11231: they often come after the first window was read). In between it is the same list. */
export function strucksIn(read: readonly Pick<Seeked, 'happened' | 'nodes' | 'timeline'>[], then: Then): () => readonly Struck[] {
  const own = new Map<string, Uint8Array>(), rows = read.flatMap((s) => s.happened ?? []);
  for (const s of read) for (const nodes of [s.nodes, ...(s.timeline?.transitions ?? []).map((t) => t.nodes)]) for (const n of nodes) if (n.defines && n.entry) own.set(n.defines, n.entry);
  let known: readonly Struck[] = [], of = -1;
  return () => { const now = kindEntriesGeneration(); if (now !== of) { of = now; known = rows.length ? strokes(rows, own, then) : []; } return known; };
}

function strokes(rows: readonly Happened[], own: ReadonlyMap<string, Uint8Array>, then: Then): Struck[] {
  const by = new Map<string, readonly Strike[]>(), out: Struck[] = [];
  const strikes = (kind: string) => {
    let k = by.get(kind);
    if (!k) {
      const bytes = own.get(kind) ?? kindEntry(kind.split('@')[0]);
      try { k = bytes ? strikesOf(JSON.parse(new TextDecoder().decode(bytes))) : []; } catch { k = []; }
      by.set(kind, k);
    }
    return k;
  };
  for (const h of rows) {
    const n = then.nodeAt(h.node, h.at); if (!n) continue;
    const hit = strikes(typeof n.fields?.[27] === 'string' ? n.fields[27] : n.kind).find((x) => x.field === h.field && (x.to === null || x.to === h.to));
    const place = hit?.sounds.length ? then.pose(h.node, h.at)?.p : null;
    if (hit && place) out.push({ at: h.at, place, sounds: hit.sounds });
  }
  return out.sort((a, b) => a.at - b.at);
}
