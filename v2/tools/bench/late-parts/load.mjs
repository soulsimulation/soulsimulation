#!/usr/bin/env node
// The late-parts bench's background load (#8092), the same every time: --spin processes that never rest, and --writers
// that each write a file of --kb, sync it, rename it and delete the one before, --every ms apart. It ends with its parent.
//   node load.mjs --dir <folder on the world's disk> [--spin 12] [--writers 4] [--kb 256] [--every 100]
import { spawn } from 'node:child_process';
import { closeSync, fsyncSync, mkdirSync, openSync, renameSync, rmSync, writeSync } from 'node:fs';
import { join } from 'node:path';
import { Worker, isMainThread, workerData } from 'node:worker_threads';
import { fileURLToPath } from 'node:url';

if (!isMainThread) {
  const { dir, kb, every, k } = workerData, bytes = Buffer.alloc(kb * 1024, k + 1), still = new Int32Array(new SharedArrayBuffer(4));
  for (let n = 0; ; n++) {
    const began = Date.now(), tmp = join(dir, `${k}.tmp`), fd = openSync(tmp, 'w');
    writeSync(fd, bytes); fsyncSync(fd); closeSync(fd);
    renameSync(tmp, join(dir, `${k}-${n % 2}`));
    Atomics.wait(still, 0, 0, Math.max(1, every - (Date.now() - began)));
  }
}
const argv = process.argv.slice(2), num = (k, d) => { const i = argv.indexOf(`--${k}`); return i < 0 ? d : Number(argv[i + 1]); };
const dir = argv[argv.indexOf('--dir') + 1];
if (!argv.includes('--dir')) { console.error('load.mjs: --dir <folder>'); process.exit(2); }
mkdirSync(dir, { recursive: true });
const spinners = Array.from({ length: num('spin', 12) }, () => spawn(process.execPath, ['-e', 'process.stdin.on("end",()=>process.exit()).resume();const s=()=>{const e=Date.now()+50;while(Date.now()<e);setImmediate(s)};s()'], { stdio: ['pipe', 'ignore', 'inherit'] }));
const writers = Array.from({ length: num('writers', 4) }, (_, k) => new Worker(fileURLToPath(import.meta.url), { workerData: { dir, kb: num('kb', 256), every: num('every', 100), k } }));
const end = () => { for (const s of spinners) s.kill(); for (const w of writers) w.terminate(); rmSync(dir, { recursive: true, force: true }); process.exit(0); };
process.on('SIGTERM', end); process.on('SIGINT', end);
process.stdin.on('end', end).resume();
console.log(`load: ${spinners.length} spinning, ${writers.length} writers of ${num('kb', 256)} KB every ${num('every', 100)} ms`);
