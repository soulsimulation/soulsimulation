// Loaded into a client's background process: logs every edit's exact batch, and on SIGUSR2 its memory after a full collection.
import { appendFileSync } from 'node:fs';
import v8 from 'node:v8';
import vm from 'node:vm';
const F = `${process.env.R7_LOG}/${process.env.R7_NAME}`;
globalThis.__r7log = (fn, ops) => appendFileSync(`${F}.batches.jsonl`, `${JSON.stringify([fn, ops])}\n`);
v8.setFlagsFromString('--expose-gc');
const gc = vm.runInNewContext('gc');
process.on('SIGUSR2', () => { gc(); gc(); const m = process.memoryUsage(); appendFileSync(`${F}.mem.jsonl`, `${JSON.stringify({ heap: m.heapUsed, ext: m.external, rss: m.rss, most: process.resourceUsage().maxRSS })}\n`); });
