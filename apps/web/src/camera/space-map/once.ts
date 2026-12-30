// #8120: the camera's map on a phone in a world with very many things (client.ts loads this file there and nowhere else).

import type { SpaceMap } from './space-map.ts';
import type { MapNode } from './inputs.ts';
import type { SpaceIn, SpaceOut } from './space-map.worker.ts';
import type { SpaceMapClient } from './client.ts';

/** It is handed what the map reads of the stream (client.ts forMap), and nothing else of that file: so it drags none of it along. */
export type MapOnce = { feed(msg: SpaceIn): void; stop(): void };

type Change = { nodes: MapNode[]; removed: string[] };
/** The fields of a record the map reads (inputs.ts MapNode, every one of it: the type sees to that). The rest of a record (names, looks,
 *  courses, holds) would only be copied and kept in the worker for nothing: a big world's many thousand records weigh on a phone (#8120). */
const READ = Object.keys({ id: 1, kind: 1, parent: 1, slot: 1, pos: 1, rot: 1, soul: 1, solids: 1, slots: 1, outline: 1, surfaces: 1, line: 1, lineWidth: 1, waterLevel: 1,
  tileSize: 1, tiles: 1, farBox: 1, fields: 1, origin: 1, doorways: 1 } satisfies Record<keyof MapNode, 1>) as (keyof MapNode)[];
const slim = (n: MapNode): MapNode => { const out: Partial<Record<keyof MapNode, unknown>> = {}; for (const k of READ) if (n[k] !== undefined) out[k] = n[k]; return out as MapNode; };
/** Of a map that is drawn once: how long after the snapshot, ms (a phone is busiest then with the world itself), how many records the worker
 *  is handed at a time, and how long after the last tiles it is let go: what came while it drew is still drawn. */
export const ONCE = Object.freeze({ afterMs: 25_000, slice: 512, restMs: 2000 });
/** `once`: the map of a world of at least so many records is drawn once, later and a slice at a time, and its worker is let go with all it
 *  holds (#8120: with a copy of every record it was some 275 MB of the page in Eden, measured in Apple's engine; a phone's Safari has not that
 *  to spare). Until then the camera has no map, as before any world's first tiles; afterwards it has the world as the page found it, without
 *  later edits. A new snapshot draws it again. */
export function mapOnce(once: number, make: () => Worker, map: SpaceMap, stats: SpaceMapClient['stats']): MapOnce {
  let worker: Worker | null = null, timer: ReturnType<typeof setTimeout> | undefined;
  /** Drawn once: the records the worker has not had yet, as the stream last told them; null: nothing is drawn so, or it is done. */
  let left: Map<string, MapNode> | null = null, single = false;
  const letGo = () => { clearTimeout(timer); timer = undefined; worker?.terminate(); worker = null; left = null; };
  const start = () => {
    const w = worker = make();
    w.addEventListener('message', (e: MessageEvent<SpaceOut>) => {
      if (e.data?.t !== 'tiles' || w !== worker) return;
      const u = e.data.u; if (u.tiles.length || u.gone.length || u.water?.length || u.terrain) stats.changes++;
      map.apply(u); stats.lastMs = e.data.ms; stats.updates++;
      if (single && left && !hand()) timer ??= setTimeout(letGo, ONCE.restMs);
    });
  };
  /** Hands the worker the next slice; false: it has had them all. */
  const hand = (): boolean => {
    const nodes: MapNode[] = [];
    for (const [id, n] of left!) { nodes.push(slim(n)); left!.delete(id); if (nodes.length === ONCE.slice) break; }
    if (nodes.length) worker!.postMessage({ t: 'part', p: { nodes, removed: [] } } satisfies SpaceIn);
    return nodes.length > 0;
  };
  /** A part of a world whose map is drawn once: what the worker has not had yet is told as it is now, the rest goes on to it. */
  const change = ({ nodes, removed }: Change) => {
    if (!left) return;   // drawn, and its worker gone
    for (const id of removed) left.delete(id);
    const had = nodes.filter((n) => { if (worker && !left!.has(n.id)) return true; left!.set(n.id, n); return false; });
    if (worker && (had.length || removed.length)) worker.postMessage({ t: 'part', p: { nodes: had, removed } } satisfies SpaceIn);
  };
  return {
    feed(msg) {
      const whole = msg.t === 'snapshot' ? msg.s as Change | null | undefined : null;
      if (whole) {
        single = whole.nodes.length >= once;
        if (single) {
          letGo();
          const ground = (n: MapNode) => !!n.farBox || !!n.tiles?.length, first = whole.nodes.filter(ground);   // the world's own ground before what stands on it
          left = new Map([...first, ...whole.nodes].map((n) => [n.id, n]));
          timer = setTimeout(() => { timer = undefined; start(); hand(); }, ONCE.afterMs);
          return;
        }
      } else if (single && msg.t === 'part') { change(msg.p as Change); return; }
      if (!worker) start();
      worker!.postMessage(msg);
    },
    stop() { letGo(); },
  };
}
