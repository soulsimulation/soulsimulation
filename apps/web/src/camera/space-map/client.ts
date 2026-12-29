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

/** How long after its first tiles the worker of a map that is drawn once goes on, ms: what came while it drew is still drawn. */
export const ONCE_REST_MS = 2000;
/** `once`: a world of at least so many records is drawn once and its worker let go, with all it holds (#8120: some 275 MB of the page in
 *  Eden, measured in Apple's engine, more than a phone's Safari has to spare): the camera keeps the map of the world as the page found it, without later edits. A new snapshot starts it again. */
export function startSpaceMap(make: () => Worker = () => new Worker(new URL('./space-map.worker.ts', import.meta.url), { type: 'module' }), once: number | null = null): SpaceMapClient {
  const map = new SpaceMap(), stats = { lastMs: 0, updates: 0, changes: 0 };
  let worker: Worker | null = null, drawnOnce = false, rest: ReturnType<typeof setTimeout> | undefined;
  const letGo = () => { clearTimeout(rest); rest = undefined; worker?.terminate(); worker = null; };
  const start = () => {
    const w = worker = make();
    w.addEventListener('message', (e: MessageEvent<SpaceOut>) => {
      if (e.data?.t !== 'tiles' || w !== worker) return;
      const u = e.data.u; if (u.tiles.length || u.gone.length || u.water?.length || u.terrain) stats.changes++;
      map.apply(u); stats.lastMs = e.data.ms; stats.updates++;
      if (drawnOnce) rest ??= setTimeout(letGo, ONCE_REST_MS);
    });
  };
  start();
  return {
    map, stats,
    feed(msg) {
      const m = forMap(msg); if (!m) return;
      if (m.t === 'snapshot') { drawnOnce = once !== null && m.s.nodes.length >= once; clearTimeout(rest); rest = undefined; if (!worker) start(); }
      worker?.postMessage(m);
    },
    stop() { letGo(); },
  };
}
