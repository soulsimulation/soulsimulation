// The v2 page's stream reader, copied as it is into ./source/ (#4153, X1): its worker fetches the stream's pointer and parts and plays them
// on the replica's WASM. #4177: the replica is the one the front door serves beside the world's page (`replica` is
// replica-served.ts unless V2_REPLICA_PKG bundles a package), so its address is posted to the worker first.
declare const __SIM_V2_REPLICA_SERVED__: boolean | undefined;   // vite.config.ts: false when V2_REPLICA_PKG bundles one
// #11010: `runs` is called once the worker's own code runs. It says so over a port of its own (replica-served.ts), so nobody who listens
// to the worker hears it; a worker with its package in it is not asked, and counts as running.
export const makeReader = (replica: string, runs?: () => void) => {
  const worker = new Worker(new URL('./source/worker.ts', import.meta.url), { type: 'module' });
  if (!(typeof __SIM_V2_REPLICA_SERVED__ === 'undefined' || __SIM_V2_REPLICA_SERVED__)) runs?.();
  else if (!runs) worker.postMessage({ replica });
  else { const { port1, port2 } = new MessageChannel(); port1.onmessage = () => { port1.close(); runs(); }; worker.postMessage({ replica, runs: port2 }, [port2]); }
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
