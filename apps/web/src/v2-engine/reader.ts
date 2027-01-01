// The v2 page's stream reader, copied as it is into ./source/ (#4153, X1): its worker fetches the stream's pointer and parts and plays them
// on the replica's WASM. #4177: the replica is the one the front door serves beside the world's page (`replica` is
// replica-served.ts unless V2_REPLICA_PKG bundles a package), so its address is posted to the worker first.
import { browserNearBuild } from '../drawing/quality-tier.ts';
declare const __SIM_V2_REPLICA_SERVED__: boolean | undefined;   // vite.config.ts: false when V2_REPLICA_PKG bundles one
export const makeReader = (replica: string) => {
  const worker = new Worker(new URL('./source/worker.ts', import.meta.url), { type: 'module', name: 'page-needs-it' });   // start/app-cdn.ts NEEDED, written out: the build reads it here
  (globalThis as { __soulsBoot?: { need?(w: Worker): void } }).__soulsBoot?.need?.(worker);   // first, before any listener: index.html's boot watch says when its code does not come
  if (typeof __SIM_V2_REPLICA_SERVED__ === 'undefined' || __SIM_V2_REPLICA_SERVED__) worker.postMessage({ replica });
  const near = browserNearBuild(); if (near) worker.postMessage({ few: near.things });   // #8120: less memory at once (source/worker.ts)
  return worker;
};
/** R2: the history worker (history-worker.ts), given the same served replica, and the host it reads the past's minutes from first
 *  (`near`: stream-cdn.ts `nearHost`; null: the page's own alone). */
export const makeHistoryReader = (replica: string, near: string | null) => {
  const worker = new Worker(new URL('./history-worker.ts', import.meta.url), { type: 'module' });
  if (typeof __SIM_V2_REPLICA_SERVED__ === 'undefined' || __SIM_V2_REPLICA_SERVED__) worker.postMessage({ replica });
  if (near) worker.postMessage({ near });
  return worker;
};
