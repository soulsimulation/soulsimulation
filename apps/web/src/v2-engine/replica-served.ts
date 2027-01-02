// #4177: the new engine's replica (WASM) for the v2 reader's worker (vite.config.ts aliases `replica` here unless
// V2_REPLICA_PKG names a package to bundle). The page does not carry it: it loads the copy the front door serves for a
// world routed to v2 (`<world>/replica.js` and `replica_bg.wasm`, the deployed v2 client's own files; the launcher's
// cutover.mjs), so its bytes are always the running world's. The page's reader (reader.ts) posts that address to the
// worker before the stream; it is taken here, ahead of the worker's own handler.
import { NEEDED } from '../start/app-cdn.ts';
import { backoffMs } from './source/backoff.ts';

type Replica = { default: (from?: { module_or_path: Promise<Response> }) => Promise<unknown>; StreamPlayer: unknown; readPointer: unknown; historyAt: unknown; historyTimeline: unknown; courseAt: unknown; groundSheet?: unknown; groundSquare?: unknown; roamAt?: unknown };

let address: (url: string) => void = () => {};
/** Whether the page has been hidden a while (bridge.ts `hidden`, which the worker's own handler reads too), and what waits for it to be shown. */
let hidden = false, shown: () => void = () => {};
const served = new Promise<string>((y) => { address = y; });
(globalThis as unknown as { addEventListener?: (type: 'message', f: (e: MessageEvent) => void) => void }).addEventListener?.('message', (e) => {
  const { replica: url, hidden: away } = (e.data ?? {}) as { replica?: unknown; hidden?: unknown };
  if (typeof away === 'boolean') { hidden = away; if (!hidden) shown(); }
  if (typeof url !== 'string') return;
  e.stopImmediatePropagation();
  address(url);
});

// Live bindings: set by init(), which the worker awaits before it plays anything (source/worker.ts run()).
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export let StreamPlayer: any;
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export let readPointer: any;
/** R2: a past moment, for the old page's history worker (history-worker.ts). */
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export let historyAt: any;
/** Validated source-ordered node replacements/removals, required by native carry history. */
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export let historyTimeline: any;
/** K4 (0.135): where a thing on a course is, for both workers (course-samples.ts). */
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export let courseAt: any;
/** #10197: a large world's ground from its files (source/far-ground.ts); absent in an older engine's replica, which has none. */
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export let groundSheet: any;
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export let groundSquare: any;
/** #10179: where a thing the world itself moves is (source/moving.ts); absent in an older world's copy. */
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export let roamAt: any;

/** #4986 review: a CDN copy whose module has not loaded this long after the worker asked is taken as hung, and the
 *  origin's copy is loaded instead. 8 s, as the page's own (phased-entry.ts APP_CDN_HANG_MS): replica.js is the small
 *  glue (the 2.4 MB WASM comes after it, untimed), so a link that cannot bring it in 8 s is not slow but stuck, and the
 *  head script asked the CDN for it before the page's code had even run. */
export const REPLICA_CDN_HANG_MS = 8_000;

/** #12300: how long after the first failed load the page says that the world's stream is not there. Until then it shows its
 *  ordinary loading picture; it goes on trying either way. */
export const REPLICA_NOTICE_MS = 20_000;
/** The shortest wait before the next load, as between the stream's other reads (source/worker.ts POLL_MS). */
const AGAIN_MS = 250;
/** Once the loads have failed for RARELY_AFTER_MS, or while the page is hidden, the next is about RARELY_MS away: a file that is gone is not
 *  asked for 700 times an hour by each page left open. A page that is shown again asks at once. */
const RARELY_AFTER_MS = 5 * 60_000, RARELY_MS = 60_000;

/** Loads the served replica.js, which fetches replica_bg.wasm beside itself (wasm-bindgen's `--target web` init).
 *  #4986: an address on the asset CDN carries the origin's copy after a `#` (`<cdn address>#<origin path>`,
 *  replica-cdn.ts): that one is loaded when the CDN's does not load (its module, in REPLICA_CDN_HANG_MS, or its WASM),
 *  so a viewer whose network cannot reach the CDN still gets the stream.
 *  #12300: in the worker the page cannot live without (NEEDED, the stream's reader) a load that failed or was cut, say by a
 *  phone that leaves its Wi-Fi, is tried again until it holds, with the growing wait of the stream's other reads. Any other
 *  worker is told of the failure at once, as before: the history's loads it again at the next look back. */
/** What it gives back is what the module's own start gave (its exports: source/room.ts). */
export default async function init(): Promise<unknown> {
  const url = await served, at = url.indexOf('#'), origin = at < 0 ? '' : url.slice(at + 1);
  // A module still on its way is kept. After a failure, its own or its WASM's, both are asked for anew and together, the module by another
  // address: a browser keeps a module, or its failure, for as long as the worker lives, and after a release the same address gives the next
  // engine's files, whose WASM does not fit the module that came before. The engine starts once: loads follow one another until one holds.
  const modules = new Map<string, Promise<Replica>>(), lost = new Map<string, number>();
  const moduleOf = (from: string): Promise<Replica> => {
    const kept = modules.get(from), n = lost.get(from) ?? 0;
    if (kept) return kept;
    const address = n ? `${from}?again=${n}` : from, module = import(/* @vite-ignore */ address) as Promise<Replica>;
    modules.set(from, module);
    module.catch(() => { modules.delete(from); lost.set(from, n + 1); });
    return module;
  };
  /** The addresses whose WASM was broken, and whether the next load of it is still to go past the browser's copy. */
  const afresh = new Map<string, boolean>();
  const past = (from: string) => { afresh.set(from, false); return fetch(new URL('replica_bg.wasm', from), { cache: 'reload' }); };
  const load = async (from: string, hang = 0) => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const module = moduleOf(from);
    const m = await (hang ? Promise.race([module, new Promise<never>((_, no) => { timer = setTimeout(() => no(Error(`replica: ${from} did not load in ${hang} ms`)), hang); })]).finally(() => clearTimeout(timer)) : module);
    try { return { m, started: await (afresh.get(from) ? m.default({ module_or_path: past(from) }) : m.default()) }; }
    catch (error) {
      modules.delete(from); lost.set(from, (lost.get(from) ?? 0) + 1);
      // bytes that are no whole WASM may be the browser's own kept copy: the next load goes past it, once
      if (error instanceof WebAssembly.CompileError && !afresh.has(from)) afresh.set(from, true);
      throw error;
    }
  };
  const either = () => at < 0 ? load(url) : load(url.slice(0, at), REPLICA_CDN_HANG_MS).catch((error: unknown) => {
    if (!/^\/(?!\/)[A-Za-z0-9._/-]+\/replica\.js$/.test(origin) || origin.includes('..')) throw error;
    return load(new URL(origin, location.origin).href);
  });
  const { m, started } = await ((globalThis as { name?: unknown }).name === NEEDED ? untilItHolds(either) : either());
  ({ StreamPlayer, readPointer, historyAt, historyTimeline, courseAt, groundSheet, groundSquare, roamAt } = m);
  return started;
}

/** `load()` until it holds. Once it has failed for REPLICA_NOTICE_MS the page is told, in the reader's own words for a stream
 *  that cannot be read (stream-health.ts shows its notice); an empty error takes that back when the load holds. */
async function untilItHolds<T>(load: () => Promise<T>): Promise<T> {
  const say = (message: string) => (globalThis as unknown as { postMessage(m: unknown): void }).postMessage({ t: 'error', message });
  let last: unknown, told = false, rarely = false, late: ReturnType<typeof setTimeout> | undefined, long: ReturnType<typeof setTimeout> | undefined;
  for (let fails = 1; ; fails++) {
    try {
      const held = await load();
      clearTimeout(late); clearTimeout(long);
      if (told) say('');
      return held;
    } catch (error) {
      last = error;
      late ??= setTimeout(() => { told = true; say(`the engine's file does not come: ${String(last)}`); }, REPLICA_NOTICE_MS);
      long ??= setTimeout(() => { rarely = true; }, RARELY_AFTER_MS);
      await new Promise<void>((go) => {
        const wait = setTimeout(go, hidden || rarely ? RARELY_MS * (0.75 + Math.random() / 2) : Math.max(AGAIN_MS, backoffMs(fails)));
        shown = () => { clearTimeout(wait); go(); };
      });
      shown = () => {};
    }
  }
}
