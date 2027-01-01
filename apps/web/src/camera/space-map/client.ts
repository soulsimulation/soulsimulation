// C06 (#5346): the page's side of the space map. It starts the map's worker, forwards it the stream's snapshot and
// parts (or an old world's scene), and keeps the SpaceMap the camera asks, filled as tiles arrive.
//
//   const space = startSpaceMap();
//   sourceWorker.addEventListener('message', (e) => space.feed(e.data));   // { t: 'snapshot' | 'part', … }
//   space.map.sight(ax, ay, az, bx, by, bz)

import { SpaceMap } from './space-map.ts';
import { bodyKind, type MapNode } from './inputs.ts';
import { loadAlone } from '../../start/quietly.ts';
import type { SpaceIn, SpaceOut } from './space-map.worker.ts';
import type { MapOnce } from './once.ts';

export type SpaceMapClient = {
  map: SpaceMap;
  /** Hands the worker a stream message; other messages are ignored. */
  feed(msg: { t: string; s?: unknown; p?: unknown; scene?: unknown }): void;
  /** The last update's build time in the worker, ms, how many updates arrived, and how many of them changed a tile. */
  stats: { lastMs: number; updates: number; changes: number };
  stop(): void;
};

type Change = { nodes: MapNode[]; removed: string[] };
/** What the map's worker reads of a stream message: the records but the bodies', and the ids removed. A body has nothing
 *  to draw and nothing it holds has a place (inputs.ts), and in a part most records are bodies on the move: a message is
 *  copied whole to reach the worker, on the page's own time. Null: a part with nothing for the map. */
export function forMap(msg: { t: string; s?: unknown; p?: unknown; scene?: unknown }): SpaceIn | null {
  if (msg.t === 'scene') return msg as SpaceIn;
  const c = (msg.t === 'snapshot' ? msg.s : msg.t === 'part' ? msg.p : null) as Change | null | undefined;
  if (!c) return null;
  const read: Change = { nodes: c.nodes.filter((n) => !bodyKind(n)), removed: c.removed };
  if (msg.t === 'snapshot') return { t: 'snapshot', s: read };
  return read.nodes.length || read.removed.length ? { t: 'part', p: read } : null;
}

const mapWorker = () => new Worker(new URL('./space-map.worker.ts', import.meta.url), { type: 'module' });
/** `once` (#8120, a phone): when a snapshot of at least so many records comes, this worker is let go, and the map of such a world is drawn
 *  once, later and in slices (once.ts, loaded only then). Without that file the camera has no map, as before any world's first tiles. */
export function startSpaceMap(make: () => Worker = mapWorker, once?: number): SpaceMapClient {
  const map = new SpaceMap(), worker = make(), stats = { lastMs: 0, updates: 0, changes: 0 };
  let later: Promise<MapOnce | void> | undefined;
  const stop = () => { worker.terminate(); void later?.then((c) => c?.stop()); };
  worker.addEventListener('message', (e: MessageEvent<SpaceOut>) => {
    if (e.data?.t !== 'tiles') return;
    const u = e.data.u; if (u.tiles.length || u.gone.length || u.water?.length || u.terrain) stats.changes++;
    map.apply(u); stats.lastMs = e.data.ms; stats.updates++;
  });
  return {
    map, stats,
    feed(msg) {
      const m = forMap(msg); if (!m) return;
      const land = m.t !== 'scene' && (m.t === 'snapshot' ? m.s : m.p).nodes.find((n) => n.tiles?.length && n.tileSize); if (land) map.said(land.tiles!);
      if (m.t === 'snapshot' && (m.s as Change).nodes.length >= once!) { stop(); later ??= loadAlone(() => import('./once.ts')).then((o) => o.mapOnce(once!, make, map, stats), () => {}); }   // no `once`: never
      if (later) void later.then((c) => c?.feed(m)); else worker.postMessage(m);
    },
    stop,
  };
}
