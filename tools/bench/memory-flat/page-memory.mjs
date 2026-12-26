// What an open page's processes hold, by Chromium's own allocators (its memory-infra dump): V8 with each worker's
// isolate, the C++ heaps, ArrayBuffers, the GPU process. For a memory run (#8107): a page's JavaScript heap is a part.
//   node page-memory.mjs <dump.json> [<later dump.json>]    the largest rows, or what grew between the two
import { readFileSync, writeFileSync } from 'node:fs';
import { isMain } from '../../lib/is-main.mjs';

/** One detailed dump of every process of `browser` (Playwright's), written to `file`. */
export async function dumpMemory(browser, file) {
  const cdp = await browser.newBrowserCDPSession(), events = [];
  cdp.on('Tracing.dataCollected', ({ value }) => events.push(...value));
  const ended = new Promise((ok) => cdp.once('Tracing.tracingComplete', ok));
  await cdp.send('Tracing.start', { transferMode: 'ReportEvents', traceConfig: { includedCategories: ['disabled-by-default-memory-infra'], excludedCategories: ['*'], memoryDumpConfig: {} } });
  await cdp.send('Tracing.requestMemoryDump', { levelOfDetail: 'detailed' });
  await cdp.send('Tracing.end'); await ended; await cdp.detach();
  writeFileSync(file, JSON.stringify(sizes(events)));
}

/** {process: {allocator path: MB}} of a trace's memory dump, to five levels, 0.5 MB and up. */
export function sizes(events) {
  const names = new Map(events.filter((e) => e.name === 'process_name').map((e) => [e.pid, e.args.name])), out = {};
  for (const e of events) {
    const all = e.args?.dumps?.allocators; if (!all) continue;
    const to = (out[`${names.get(e.pid) ?? 'process'} ${e.pid}`] ??= {});
    for (const [path, { attrs }] of Object.entries(all)) {
      const at = path.split('/'), mb = parseInt(attrs?.size?.value ?? '0', 16) / 1048576;
      if (at.length <= 5 && mb >= 0.5) to[path] = Math.round(((to[path] ?? 0) + mb) * 10) / 10;
    }
  }
  return out;
}

if (isMain(import.meta.url)) {
  const [a, b] = process.argv.slice(2).map((f) => JSON.parse(readFileSync(f, 'utf8')));
  for (const [p, rows] of Object.entries(b ?? a)) {
    console.log(`\n${p}`);
    const by = Object.entries(rows).map(([k, v]) => [k, v, b ? v - (a[p]?.[k] ?? 0) : v]).filter(([, , d]) => Math.abs(d) >= 1).sort((x, y) => y[2] - x[2]).slice(0, 40);
    for (const [k, v, d] of by) console.log(`${d.toFixed(1).padStart(8)} ${b ? `now ${v.toFixed(1).padStart(8)} ` : ''}${k}`);
  }
}
