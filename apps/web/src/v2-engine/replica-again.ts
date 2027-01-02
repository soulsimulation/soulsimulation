// #12300: the stream's reader, the worker the page cannot live without, loads the engine's file (replica-served.ts) until it
// holds. A load that failed or was cut, say by a phone that leaves its Wi-Fi, is tried again with the growing wait of the
// stream's other reads. Only the stream's worker imports this (worker.ts): any other is told of a failure at once.
import { ways, type Replica } from './replica-served.ts';
import { backoffMs } from './source/backoff.ts';

/** How long after the first failed load the page says that the world's stream is not there. Until then it shows its
 *  ordinary loading picture; it goes on trying either way. */
export const REPLICA_NOTICE_MS = 20_000;
/** The shortest wait before the next load, as between the stream's other reads (source/worker.ts POLL_MS). */
const AGAIN_MS = 250;
/** Once the loads have failed for RARELY_AFTER_MS, or while the page is hidden, the next is about RARELY_MS away: a file that is gone is not
 *  asked for 700 times an hour by each page left open. A page that is shown again asks at once. */
const RARELY_AFTER_MS = 5 * 60_000, RARELY_MS = 60_000;

/** Whether the page has been hidden a while (bridge.ts `hidden`, which the worker's own handler reads too), and what waits for it to be shown. */
let hidden = false, shown: () => void = () => {};
(globalThis as unknown as { addEventListener?: (type: 'message', f: (e: MessageEvent) => void) => void }).addEventListener?.('message', (e) => {
  const away = (e.data as { hidden?: unknown } | null)?.hidden;
  if (typeof away === 'boolean') { hidden = away; if (!hidden) shown(); }
});

// A module still on its way is kept. After a failure, its own or its WASM's, both are asked for anew and together, the module by another
// address: a browser keeps a module, or its failure, for as long as the worker lives, and after a release the same address gives the next
// engine's files, whose WASM does not fit the module that came before. The engine starts once: loads follow one another until one holds.
const modules = new Map<string, Promise<Replica>>(), lost = new Map<string, number>();
const letGo = (from: string) => { modules.delete(from); lost.set(from, (lost.get(from) ?? 0) + 1); };
/** The addresses whose WASM was broken, and whether the next load of it is still to go past the browser's copy. */
const afresh = new Map<string, boolean>();
const past = (from: string) => { afresh.set(from, false); return fetch(new URL('replica_bg.wasm', from), { cache: 'reload' }); };

const { open } = ways;
ways.open = (from) => {
  const kept = modules.get(from), n = lost.get(from);
  if (kept) return kept;
  const module = open(n ? `${from}?again=${n}` : from);
  modules.set(from, module);
  module.catch(() => letGo(from));
  return module;
};
ways.start = async (m, from) => {
  try { return await (afresh.get(from) ? m.default({ module_or_path: past(from) }) : m.default()); }
  catch (error) {
    letGo(from);
    // bytes that are no whole WASM may be the browser's own kept copy: the next load goes past it, once
    if (error instanceof WebAssembly.CompileError && !afresh.has(from)) afresh.set(from, true);
    throw error;
  }
};
/** `load()` until it holds. Once it has failed for REPLICA_NOTICE_MS the page is told, in the reader's own words for a stream
 *  that cannot be read (stream-health.ts shows its notice); an empty error takes that back when the load holds. */
ways.hold = async <T>(load: () => Promise<T>): Promise<T> => {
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
};
