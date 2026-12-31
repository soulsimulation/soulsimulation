// camera-reel/replay/env.mjs: what the page's own modules ask of a browser, for a run in Node. Nothing of the page is copied
// or replaced here but three things a browser gives it: an address (the page's switches are read from it), a clock, and the
// camera's map worker, which runs in this process with the page's own code.
import { performance as perf } from 'node:perf_hooks';
import { SpaceWorkerState } from '../../../../apps/web/src/camera/space-map/space-map.worker.ts';

/** The page's address for these switches (`director=stories`, `shots=timetable`, …), as the modules read it. */
export function pageAt(search = '', path = '/w/recording') {
  const url = new URL(`http://recording.invalid${path}${search ? '?' + search.replace(/^\?/, '') : ''}`);
  globalThis.location = { href: url.href, search: url.search, pathname: url.pathname, hash: '', origin: url.origin };
}

/** The camera's map worker (camera/space-map/space-map.worker.ts): the same state, asked at once. */
class MapWorker extends EventTarget {
  state = new SpaceWorkerState();
  postMessage(m) {
    const u = this.state.receive(m);
    if (u) this.dispatchEvent(new MessageEvent('message', { data: { t: 'tiles', u, ms: 0 } }));
  }
  terminate() {}
}

const real = { now: perf.now.bind(perf), date: Date.now.bind(Date) };
export const realNow = real.now;
let clock = null;
/** The page's clock while a run is on: `ms` since it opened, and the wall time that is (`epoch`, ms). `null`: the machine's own again. */
export function clockAt(ms, epoch = 0) { clock = ms === null ? null : { ms, epoch }; }

export function browser() {
  if (globalThis.window) return;
  globalThis.window = globalThis;
  globalThis.Worker = MapWorker;
  pageAt();
  performance.now = () => clock ? clock.ms : real.now();
  Date.now = () => clock ? clock.epoch + clock.ms : real.date();
}
