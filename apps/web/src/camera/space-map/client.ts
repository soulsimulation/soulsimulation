// C06 (#5346): the page's side of the space map. It starts the map's worker, forwards it the stream's snapshot and
// parts (or an old world's scene), and keeps the SpaceMap the camera asks, filled as tiles arrive.
//
//   const space = startSpaceMap();
//   sourceWorker.addEventListener('message', (e) => space.feed(e.data));   // { t: 'snapshot' | 'part', … }
//   space.map.sight(ax, ay, az, bx, by, bz)

import { SpaceMap } from './space-map.ts';
import { bodyKind, type MapNode } from './inputs.ts';
import type { SpaceIn, SpaceOut } from './space-map.worker.ts';

export type SpaceMapClient = {
  map: SpaceMap;
  /** Hands the worker a stream message; other messages are ignored. */
  feed(msg: { t: string; s?: unknown; p?: unknown; scene?: unknown }): void;
  /** The last update's build time in the worker, ms, how many updates arrived, and how many of them changed a tile. */
  stats: { lastMs: number; updates: number; changes: number };
  stop(): void;
};

type Change = { nodes: MapNode[]; removed: string[] };
/** The fields of a record the map reads (inputs.ts MapNode, every one of it: the type sees to that). The rest of a record (names, looks,
 *  courses, holds) would only be copied and kept in the worker for nothing: a big world's many thousand records weigh on a phone (#8120). */
const READ = Object.keys({ id: 1, kind: 1, parent: 1, slot: 1, pos: 1, rot: 1, soul: 1, solids: 1, slots: 1, outline: 1, surfaces: 1, line: 1, lineWidth: 1, waterLevel: 1,
  tileSize: 1, tiles: 1, farBox: 1, fields: 1, origin: 1, doorways: 1 } satisfies Record<keyof MapNode, 1>) as (keyof MapNode)[];
const slim = (n: MapNode): MapNode => { const out: Partial<Record<keyof MapNode, unknown>> = {}; for (const k of READ) if (n[k] !== undefined) out[k] = n[k]; return out as MapNode; };
/** What the map's worker reads of a stream message: the records but the bodies', and the ids removed. A body has nothing
 *  to draw and nothing it holds has a place (inputs.ts), and in a part most records are bodies on the move: a message is
 *  copied whole to reach the worker, on the page's own time. Null: a part with nothing for the map. */
export function forMap(msg: { t: string; s?: unknown; p?: unknown; scene?: unknown }): SpaceIn | null {
  if (msg.t === 'scene') return msg as SpaceIn;
  const c = (msg.t === 'snapshot' ? msg.s : msg.t === 'part' ? msg.p : null) as Change | null | undefined;
  if (!c) return null;
  const read: Change = { nodes: c.nodes.filter((n) => !bodyKind(n)).map(slim), removed: c.removed };
  if (msg.t === 'snapshot') return { t: 'snapshot', s: read };
  return read.nodes.length || read.removed.length ? { t: 'part', p: read } : null;
}

/** Of a map that is drawn once: how long after the snapshot, ms (a phone is busiest then with the world itself), how many records the worker
 *  is handed at a time, and how long after the last tiles it is let go: what came while it drew is still drawn. */
export const ONCE = Object.freeze({ afterMs: 25_000, slice: 512, restMs: 2000 });
/** `once`: the map of a world of at least so many records is drawn once, later and a slice at a time, and its worker is let go with all it
 *  holds (#8120: with a copy of every record it was some 275 MB of the page in Eden, measured in Apple's engine; a phone's Safari has not that
 *  to spare). Until then the camera has no map, as before any world's first tiles; afterwards it has the world as the page found it, without
 *  later edits. A new snapshot draws it again. */
export function startSpaceMap(make: () => Worker = () => new Worker(new URL('./space-map.worker.ts', import.meta.url), { type: 'module' }), once: number | null = null): SpaceMapClient {
  const map = new SpaceMap(), stats = { lastMs: 0, updates: 0, changes: 0 };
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
    const had = nodes.filter((n) => { if (worker && !left!.has(n.id)) return true; if (!bodyKind(n)) left!.set(n.id, n); return false; });
    const m = worker && forMap({ t: 'part', p: { nodes: had, removed } }); if (m) worker!.postMessage(m);
  };
  if (once === null) start();
  return {
    map, stats,
    feed(msg) {
      const whole = msg.t === 'snapshot' ? msg.s as Change | null | undefined : null;
      if (whole) {
        single = once !== null && whole.nodes.length >= once;
        if (single) {
          letGo();
          const ground = (n: MapNode) => !!n.farBox || !!n.tiles?.length, first = whole.nodes.filter(ground);   // the world's own ground before what stands on it
          left = new Map([...first, ...whole.nodes].filter((n) => !bodyKind(n)).map((n) => [n.id, n]));
          timer = setTimeout(() => { timer = undefined; start(); hand(); }, ONCE.afterMs);
          return;
        }
      } else if (single && msg.t === 'part') { change(msg.p as Change); return; }
      const m = forMap(msg); if (!m) return;
      if (!worker) start();
      worker!.postMessage(m);
    },
    stop() { letGo(); },
  };
}
