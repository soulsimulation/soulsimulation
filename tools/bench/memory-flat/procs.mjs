// Which long-running process of a memory run is which, and what each holds (Linux: /proc). Pure where it can be: the
// table is a list of {pid, ppid, args}, so a test hands it one.
import { readFileSync, readdirSync } from 'node:fs';

/** [name, test on the command line], first match wins. A service of several processes is one name, its sizes summed. */
export const SERVICES = [
  ['world (worldd)', /\/worldd serve /],
  ['gateway (gatewayd)', /\/gatewayd --listen/],
  ['directory (directoryd)', /\/directoryd --listen/],
  ['alarms (supervisor)', /\/supervisor alarms/],
  ['origin', /\/v2\/tools\/origin\/origin\.mjs /],
  ['agents\' relay', /\/v2\/tools\/origin\/agents\.mjs /],
  ['host agent', /\/memory-flat\/host\.mjs /],
  ['the deliberate leak', /\/memory-flat\/leak\.mjs /],
  ['watcher\'s look', /\/ops\/watch\/look\.mjs /],
  ['MCP endpoint', /\/mcp\/server\.mjs /],
  ['MCP endpoint: its Souls\' sessions', /daemon\.mjs --home \S*\/mcp-sessions\//],
  ['Soul client', /daemon\.mjs --home \S*\/clients\//],
  ['launcher', /\/(shell-)?launcher\.mjs /],
  ['front door (caddy)', /caddy run /],
  ['page: its process', /--type=renderer/],
  ['page: the browser\'s GPU process', /--type=gpu-process/],
];
export const nameOf = (args) => SERVICES.find(([, re]) => re.test(args))?.[0] ?? null;

/** Every process on the machine: {pid, ppid, args}. */
export function processes(proc = '/proc') {
  const out = [];
  for (const d of readdirSync(proc)) {
    if (!/^\d+$/.test(d)) continue;
    try {
      const stat = readFileSync(`${proc}/${d}/stat`, 'utf8'), args = readFileSync(`${proc}/${d}/cmdline`, 'utf8').replaceAll('\0', ' ');
      if (args) out.push({ pid: +d, ppid: +stat.slice(stat.lastIndexOf(')') + 2).split(' ')[1], args });
    } catch { /* gone */ }
  }
  return out;
}

/** The pids of `root` and everything under it. */
export function tree(all, root) {
  const kids = new Map(), seen = new Set(), todo = [root];
  for (const p of all) (kids.get(p.ppid) ?? kids.set(p.ppid, []).get(p.ppid)).push(p.pid);
  while (todo.length) { const p = todo.pop(); if (seen.has(p)) continue; seen.add(p); todo.push(...(kids.get(p) ?? [])); }
  return [...seen];
}

/** What a run reads the sizes of: everything under `root`, and any process whose command line names the run's folder (a
 *  Soul client leaves the process that started it). For reading only: what is signalled is `tree`, by pid. */
export function ours(all, { root, dir }) {
  const mine = new Set(tree(all, root));
  return all.filter((p) => p.pid !== root && (mine.has(p.pid) || p.args.includes(`${dir}/`)));
}

/** {name → [pid]} */
export function services(list) {
  const by = new Map();
  for (const p of list) { const n = nameOf(p.args); if (n) (by.get(n) ?? by.set(n, []).get(n)).push(p.pid); }
  return by;
}

const kb = (text, k) => { const m = new RegExp(`^${k}:\\s+(\\d+) kB`, 'm').exec(text); return m ? Number(m[1]) : null; };
/** One process: proportional set size with what of it is swapped out (MB), its anonymous part, the swapped part alone, open
 *  files, threads; null once it is gone. Without the swapped part a loaded machine shows a growing process as shrinking. */
export function sizeOf(pid, proc = '/proc') {
  try {
    const roll = readFileSync(`${proc}/${pid}/smaps_rollup`, 'utf8'), status = readFileSync(`${proc}/${pid}/status`, 'utf8');
    let files = null;
    try { files = readdirSync(`${proc}/${pid}/fd`).length; } catch { /* not ours to read */ }
    const swap = (kb(roll, 'SwapPss') ?? 0) / 1024;
    return { mb: kb(roll, 'Pss') / 1024 + swap, anon: (kb(roll, 'Pss_Anon') ?? kb(roll, 'Anonymous')) / 1024, swap, files, threads: Number(/^Threads:\s+(\d+)/m.exec(status)?.[1] ?? NaN) };
  } catch { return null; }
}
/** A service's processes summed. */
export function sum(pids, size = sizeOf) {
  const xs = pids.map((p) => size(p)).filter(Boolean);
  if (!xs.length) return null;
  const add = (k) => Math.round(xs.reduce((a, x) => a + (x[k] ?? 0), 0) * 100) / 100;
  return { mb: add('mb'), anon: add('anon'), swap: add('swap'), files: add('files'), threads: add('threads'), n: xs.length };
}
