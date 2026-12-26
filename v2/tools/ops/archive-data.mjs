// What an archived world is started from, measured (#9704): an archive keeps it in its receipt, so `restore --build` can
// say that the world on the disk is byte for byte the one that was archived. A digest for each part of the folder, not
// for each file: the receipt stays small, and a refusal names the part.
import { createHash } from 'node:crypto';
import { spawn } from 'node:child_process';
import { createReadStream } from 'node:fs';
import { lstat, readdir, readlink } from 'node:fs/promises';
import { join } from 'node:path';

/** Every part of a world's folder `worldd serve` starts from, the log aside: what `src/world_restore.rs` and
 *  `directoryd::backup` list as `SUPPORT` (a test holds them together), the header, the words, the log's cut and the checkpoints.
 *  Not `tokens` and `tokens.souls`, which the directory writes while a world is archived, nor what a start makes again
 *  (`views`, `history`, `health.json`), nor `uploads`, whose files are named by their own hash. */
export const PARTS = ['world.json', 'facts.json', 'facts.courses', 'header.kinds', 'world.kinds', 'boot', 'bodies.json', 'births.json', 'entry.json', 'moves.json', 'stock.json',
  'library', 'entries', 'entries.held', 'entries.made', 'entries.shown', 'hatches', 'header', 'log.text', 'log.cut', 'checkpoints'];
/** The parts a start writes itself; the others stay as they lay. */
const STARTED = ['world.kinds', 'facts.courses', 'entries.shown', 'log.text', 'log.cut', 'checkpoints'];
/** And those it makes only where there is none: a header's file, and the set of entries it last served, put back. */
const MADE = ['header', 'header.kinds', 'entries'];
/** `sim::log::HEADER_LEN`. */
const HEADER = 32;
/** A release's entries for the world, staged or half put in place: a rehearsal takes them, a start does not. */
export const STAGED = ['entries.next', 'entries.swapping'];
export const LATE = 'archive-data-deadline';

/** One program → its exit status and what it printed. Over after `ms`, killed, it is a refusal. */
export async function tool(program, args, ms, env = {}) {
  const child = spawn(program, args, { stdio: ['ignore', 'pipe', 'pipe'], env: { PATH: '/usr/bin:/bin', ...env } });
  let text = '', late = false;
  for (const s of [child.stdout, child.stderr]) s.on('data', (d) => { text = (text + d).slice(-64_000); });
  const timer = setTimeout(() => { late = true; child.kill('SIGKILL'); }, Math.max(1, ms));
  try {
    const code = await new Promise((ok, no) => { child.once('error', no); child.once('close', ok); });
    if (late) throw Error(LATE);
    return { code, text: text.trim() };
  } finally { clearTimeout(timer); }
}

async function part(path, until) {
  const sum = createHash('sha256'); let files = 0, bytes = 0;
  const go = async (at, name) => {
    if (Date.now() > until) throw Error(LATE);
    const stat = await lstat(at);
    if (stat.isDirectory()) { for (const e of (await readdir(at)).sort()) await go(join(at, e), `${name}/${e}`); return; }
    const one = createHash('sha256');
    if (stat.isSymbolicLink()) one.update(`link ${await readlink(at)}`);
    else if (stat.isFile()) for await (const chunk of createReadStream(at, { highWaterMark: 1 << 20 })) { one.update(chunk); if (Date.now() > until) throw Error(LATE); }
    else throw Error('archive-data-invalid');
    files++; bytes += stat.size;
    sum.update(`${name}\0${stat.size}\0${one.digest('hex')}\n`);
  };
  try { await go(path, ''); } catch (error) { if (error.code === 'ENOENT' && error.path === path) return null; throw error; }
  return { files, bytes, sha256: sum.digest('hex') };
}

/** The parts of the stopped world at `world`; `logged(ms)` is `deploy logged`'s answer for it. Refused
 *  `archive-data-deadline` when it takes longer than `ms`. */
export async function measure(world, logged, ms) {
  const until = Date.now() + ms, parts = {}, log = await logged(ms);
  for (const name of PARTS) { const found = await part(join(world, name), until); if (found) parts[name] = found; }
  return { log, parts };
}

/** The first part that is not the same in both, by name; null when they are the same world. */
export function different(was, now) {
  if (['from', 'end', 'sha256', 'whole'].some((k) => was.log?.[k] !== now.log[k])) return 'log';
  const same = (a, b) => (!a && !b) || (a?.files === b?.files && a?.bytes === b?.bytes && a?.sha256 === b?.sha256);
  return [...new Set([...PARTS, ...Object.keys(was.parts ?? {})])].find((name) => !same(was.parts?.[name], now.parts[name])) ?? null;
}

/** Whether the log at `path` still begins with the bytes `was` was measured of (`deploy logged`: its header, and `from..end`). */
async function stands(path, was, until) {
  const sum = createHash('sha256'), pieces = [[0, Math.min(HEADER, was.end)], [Math.max(was.from, HEADER), was.end]];
  for (const [start, end] of pieces) if (start < end) for await (const chunk of createReadStream(path, { start, end: end - 1, highWaterMark: 1 << 20 })) {
    sum.update(chunk); if (Date.now() > until) throw Error(LATE);
  }
  return sum.digest('hex') === was.sha256;
}

/** The measure `was` after starts that lay between it and `now`: only what a start writes is taken over, and only when
 *  the log goes on from the bytes it had: null when it does not. Whatever else changed stays a difference. A log compacted
 *  meanwhile no longer has its old bytes, so there its length alone is asked. */
export async function grown(world, was, now, ms) {
  const { log } = now;
  if (log.end < was.log.end || (was.log.whole && !log.whole)) return null;
  if (log.from === was.log.from && log.sha256 !== was.log.sha256 && !await stands(join(world, 'log'), was.log, Date.now() + ms)) return null;
  const parts = { ...was.parts };
  for (const name of [...STARTED, ...MADE.filter((n) => !was.parts[n])]) if (now.parts[name]) parts[name] = now.parts[name]; else delete parts[name];
  return { log, parts };
}
