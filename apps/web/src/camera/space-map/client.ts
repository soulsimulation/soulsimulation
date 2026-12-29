// C06 (#5346): the page's side of the space map. It starts the map's worker, forwards it the stream's snapshot and
// parts (or an old world's scene), and keeps the SpaceMap the camera asks, filled as tiles arrive.
//
//   const space = startSpaceMap();
//   sourceWorker.addEventListener('message', (e) => space.feed(e.data));   // { t: 'snapshot' | 'part', … }
//   space.map.sight(ax, ay, az, bx, by, bz)

import { SpaceMap } from './space-map.ts';
import { bodyKind, type MapNode } from './inputs.ts';
import { loadAlone } from '../../quietly.ts';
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
export function startSpaceMap(make: () => Worker = mapWorker): SpaceMapClient {
  const map = new SpaceMap(), worker = make(), stats = { lastMs: 0, updates: 0, changes: 0 };
  worker.addEventListener('message', (e: MessageEvent<SpaceOut>) => {
    if (e.data?.t !== 'tiles') return;
    const u = e.data.u; if (u.tiles.length || u.gone.length || u.water?.length || u.terrain) stats.changes++;
    map.apply(u); stats.lastMs = e.data.ms; stats.updates++;
  });
  return {
    map, stats,
    feed(msg) { const m = forMap(msg); if (m) worker.postMessage(m); },
    stop() { worker.terminate(); },
  };
}

/** #8120: on a phone. The map is kept as above, by the same worker from the same moment, until a snapshot of at least `once` records comes:
 *  that worker is let go, and the map of such a world is drawn once, later and in slices (once.ts, loaded only then). */
export function startSpaceMapLater(once: number, make: () => Worker = mapWorker): SpaceMapClient {
  const kept = startSpaceMap(make), early: Parameters<SpaceMapClient['feed']>[0][] = [];
  let big = false, on: SpaceMapClient | null = null, stopped = false;
  const turn = () => {
    big = true; kept.stop();
    void loadAlone(() => import('./once.ts')).then((m) => { if (stopped) return; on = m.startMapOnce(once, make, kept.map, kept.stats); for (const e of early.splice(0)) on.feed(e); }, () => { stopped = true; early.length = 0; });   // without it the camera has no map, as before any world's first tiles
  };
  return {
    map: kept.map, stats: kept.stats,
    feed(e) {
      if (stopped) return;
      if (!big && e.t === 'snapshot' && ((e.s as { nodes?: unknown[] } | null | undefined)?.nodes?.length ?? 0) >= once) turn();
      if (!big) kept.feed(e); else if (on) on.feed(e); else early.push(e);
    },
    stop() { stopped = true; early.length = 0; if (!big) kept.stop(); on?.stop(); },
  };
}
