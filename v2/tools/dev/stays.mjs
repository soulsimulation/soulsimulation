#!/usr/bin/env node
// The folder of a copy that stays (`run.sh --copy <template or export file> --dir <folder>`, #10887): what it is at a
// start, whose it is while it runs, and what it says of itself.
//
//   node stays.mjs at <folder> <name> <port>    looks and writes nothing. Prints `DIR=`, `COPY=`, `PORT=` and `BORN=`, what
//                                               run.sh goes on with, or `RUNS=` and where, when it runs already. Refuses, in
//                                               words, what cannot be such a folder. <name> and <port>: as given, or ''
//   node stays.mjs hold <folder> <run.sh's pid> <name> <port> <ports>   takes it for this run: marks it as one that stays,
//                                               ends what a killed run left, and makes it ready for the start
//   node stays.mjs born <folder>                notes that its world is whole; a start before that begins anew
//   node stays.mjs weighs <folder>              one line: how large it is, and how far back its past goes
//   node stays.mjs kinds <folder> <worldd> <kinds>  one line when the checkout has newer kinds of things than the world
//
// In the folder, beside what every copy has: `stays` ({copy, port, born}; it is what makes the folder one that stays)
// and, while it runs, `run` ({pid, began} of its run.sh). The Soul's home holds the world's address, so the name and the
// port are for good. `store` is the world's past. It is made once, at the world's birth: a second, empty one would know
// no creator, and every edit would be refused.
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, realpathSync, renameSync, rmdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { basename, dirname, join, resolve } from 'node:path';
import { isMain } from '../../../tools/lib/is-main.mjs';
import { began, canTell, endAll, holder, owner } from './copy.mjs';

/** The Soul's socket lies in the folder, and a socket's path has at most 104 bytes (macOS). */
const LONGEST = 68;
/** What the first start makes, by name: a start broken off before the world was whole begins anew without it. */
const MADE = ['world', 'store', 'seed', 'facts.json', 'uploads', 'at', 'left', 'creator', 'creator-name', 'view.key', 'mailbox.key', 'home', 'logs', 'public', 'slugs', 'routes.json',
  'Caddyfile', 'caddy', 'soul', 'god', 'rule', 'soul.paired', 'god.paired', ...['accounts', 'pairing'].flatMap((n) => ['', '-wal', '-shm'].map((e) => `${n}.sqlite${e}`))];
/** What is of one run only. */
const RUNS = ['pids', 'tmp', 'page', 'w.sock', 'w.views', 'soul.up', 'god.up', 'up.new'];

export const noted = (dir) => { try { return JSON.parse(readFileSync(join(dir, 'stays'), 'utf8')); } catch { return null; } };
export function note(dir, what) {
  writeFileSync(join(dir, 'stays.new'), `${JSON.stringify(what)}\n`);
  renameSync(join(dir, 'stays.new'), join(dir, 'stays'));
}
const address = (it) => `http://127.0.0.1:${it.port}/w/${it.copy}/`;

/** `dir` by its real path; its last part need not be there yet. */
export function real(dir) {
  dir = resolve(dir);
  if (existsSync(dir)) return realpathSync(dir);
  if (!existsSync(dirname(dir))) throw new Error(`there is no folder ${dirname(dir)} to make ${basename(dir)} in`);
  return join(realpathSync(dirname(dir)), basename(dir));
}

/** What a start finds in `dir`: {dir, copy, port, born} to go on with, or {runs, pid} when it runs already. Writes nothing. */
export function at(dir, name = '', port = '') {
  dir = real(dir);
  if (existsSync(dir) && !statSync(dir).isDirectory()) throw new Error(`${dir} is a file, not a folder`);
  // Of a folder that was moved or renamed too.
  if (Buffer.byteLength(dir) > LONGEST) throw new Error(`the folder's path has ${Buffer.byteLength(dir)} characters, and at most ${LONGEST} work (its Soul's connection is a file in it): give a shorter one`);
  if (/[\s"'`$\\|&;#{}]/.test(dir)) throw new Error('the folder\'s path has a space or a sign in it that the programs\' settings cannot hold: give another one');
  canTell();
  const it = noted(dir);
  if (!it) {
    if (existsSync(join(dir, 'stays'))) throw new Error(`${dir}/stays cannot be read, so nobody can tell whose folder this is: give a new one`);
    const there = existsSync(dir) ? readdirSync(dir).filter((f) => !['.DS_Store', 'run', 'stays.new'].includes(f)) : [];
    if (there.length) throw new Error(`${dir} holds something already (${there[0]}): a copy that stays takes a new or an empty folder`);
    return { dir, copy: name, port: Number(port || 7400), born: '' };
  }
  const h = holder(dir);
  if (h?.alive) return { runs: address(it), pid: h.pid, dir };
  if (!it.born) {   // broken off before its world was there: nobody was in it, and it begins anew as it is asked for now
    if (!name && it.copy === 'world') throw new Error(`the first start of ${dir} was broken off before its world was there: give --copy and the file once more`);
    return { dir, copy: name || it.copy, port: Number(port || it.port), born: '' };
  }
  if (!existsSync(join(dir, 'world/world.json'))) throw new Error(`${dir} has no world in it any more (world/world.json is gone): give a new folder`);
  if (name && name !== it.copy) throw new Error(`${dir} holds a copy of ${it.copy}, not of ${name}: leave out --copy to go on with it, or give a new folder`);
  if (name === 'world') throw new Error(`${dir} holds a world made from a file already, and a file is read only once: leave out --copy to go on with it, or give a new folder`);
  if (port && Number(port) !== it.port) throw new Error(`this world's address is ${address(it)} for good, for its Soul knows it by that: leave out --port`);
  return { dir, copy: it.copy, port: it.port, born: it.born };
}

const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const free = (port) => new Promise((ok) => { const s = createServer().once('error', () => ok(false)).listen(port, '127.0.0.1', () => s.close(() => ok(true))); });

/** Notes in `dir` that the process `pid` has it, or throws `other()`. → what gives it back. The file is made, never written
 *  over, so of two at once one is refused. */
export async function take(dir, pid, other) {
  canTell();
  const run = join(dir, 'run'), mine = () => owner(dir) === Number(pid);
  for (let again = false; ; again = true) {
    try { writeFileSync(run, JSON.stringify({ pid: Number(pid), began: began(pid) }), { flag: 'wx' }); if (again) await sleep(300); break; } catch (e) {
      if (e.code !== 'EEXIST') throw e;
      if (again || holder(dir)?.alive) throw other();
      rmSync(run, { force: true });   // of a run that was killed. Two may both be here, one removing the other's: hence the wait, and the look
    }
  }
  if (!mine()) throw other();
  return () => { if (mine()) rmSync(run, { force: true }); };
}

/** Takes `dir` for the run.sh `pid`; what it refuses leaves the folder to whoever has it, or to nobody. A folder it made
 *  itself goes again when it refuses. */
export async function hold(dir, pid, name, port, ports = 4) {
  canTell();
  const made = mkdirSync(dir, { recursive: true }) !== undefined;
  const other = () => new Error(`another start has just taken ${dir}: run it again to see where its world is`), mine = () => owner(dir) === Number(pid), giveBack = await take(dir, pid, other);
  try {
    const was = noted(dir), it = was?.born ? was : { copy: name, port: Number(port) };
    note(dir, it);   // before anything is started or removed: from here on nothing takes the folder for one that goes
    await endAll(dir, { mine });   // what a run left that was killed together with its watcher
    for (let k = 0; k < Number(ports); k++) if (!await free(it.port + k)) {
      throw new Error(`port ${it.port + k} is taken by another program: ${it.born ? `this world's address is ${address(it)} for good, so that program has to end first` : 'give --port and another first one'}`);
    }
    if (!mine()) throw other();
    for (const f of [...RUNS, ...(it.born ? [] : MADE)]) rmSync(join(dir, f), { recursive: true, force: true });
  } catch (e) {
    if (made && mine()) rmSync(join(dir, 'stays'), { force: true });
    giveBack();
    if (made) try { rmdirSync(dir); } catch { /* somebody else's by now, or something is in it */ }
    throw e;
  }
}

export const born = (dir) => note(dir, { ...noted(dir), born: new Date().toISOString() });

/** The past as it is saved in a folder: when its first and its last bundle begin (Unix milliseconds; null: none), and
 *  whether more of it is saved. A bundle is named by its first microsecond; one before 2001 is the world's own beginning,
 *  from before it had a clock. Without its store, known by the world's name in it, a world saves no more. */
export function past(dir) {
  const ls = (d) => { try { return readdirSync(d).sort(); } catch { return []; } }, days = join(dir, 'world/history/bundles');
  const at = ls(days).flatMap((day) => ls(join(days, day))).map((f) => Number(/^(\d+)(-|$)/.exec(f)?.[1] ?? 0) / 1000).filter((ms) => ms > 1e12);
  return { from: at[0] ?? null, to: at.at(-1) ?? null, goesOn: existsSync(join(dir, 'store/world-name', noted(dir)?.copy ?? '?')) };
}

export const size = (bytes) => (bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : `${Math.ceil(bytes / 1e6)} MB`);
const when = (ms) => new Date(ms).toLocaleString('en-US', { day: 'numeric', month: 'short', hour: 'numeric', minute: '2-digit' });
export const weight = (dir) => Number(/^\d+/.exec(spawnSync('du', ['-sk', dir], { encoding: 'utf8' }).stdout)?.[0] ?? 0) * 1024;
export function weighs(dir) {
  const { from, to, goesOn } = past(dir);
  const of = goesOn ? (from === null ? 'its past begins now' : `past back to ${when(from)}`) : from === null ? 'no past' : `past from ${when(from)} to ${when(to)}, and no more of it is saved`;
  return `${size(weight(dir))}, ${of}`;
}

/** A path as a word of a command a person pastes. */
export const asWord = (s) => (/^[\w@%+=:,./-]+$/.test(s) ? s : `'${s.replaceAll("'", `'\\''`)}'`);

/** What a person is told of the kinds of things this checkout has newer than the world: how many, and what takes them.
 *  Never taken unasked: things built with the old ones may look or work another way. */
export function kinds(dir, worldd, from) {
  const said = spawnSync(worldd, ['entries', 'plan', '--dir', join(dir, 'world'), '--kinds', from], { encoding: 'utf8' }).stdout ?? '';
  const [, change = 0, add = 0] = /(\d+) would change, (\d+) would be added/.exec(said)?.map(Number) ?? [], held = Number(/(\d+) kept as they are/.exec(said)?.[1] ?? 0);
  if (!change && !add) return '';
  return `${change + add} kinds of things are newer in this checkout than in this world${held ? ` (${held} more do not fit what is built here, and stay)` : ''}. It keeps its own until you take them, which has no way back but a copy of the folder: ${asWord(worldd)} entries take --dir ${asWord(join(dir, 'world'))} --kinds ${asWord(from)}, then stop the world and start it`;
}

if (isMain(import.meta.url)) {
  const [what, dir, ...rest] = process.argv.slice(2);
  try {
    if (what === 'at') {
      const it = at(dir, ...rest);
      console.log(it.runs ? `RUNS=${it.runs}\nPID=${it.pid}\nDIR=${it.dir}` : `DIR=${it.dir}\nCOPY=${it.copy}\nPORT=${it.port}\nBORN=${it.born}`);
    } else if (what === 'hold') await hold(dir, ...rest);
    else if (what === 'born') born(dir);
    else if (what === 'weighs') console.log(weighs(dir));
    else if (what === 'kinds') { const said = kinds(dir, ...rest); if (said) console.log(`kinds  ${said}`); }
    else throw new Error('usage: stays.mjs at|hold|born|weighs|kinds <folder> ...');
  } catch (e) { console.error(`run.sh: ${e.message}`); process.exitCode = 1; }
}
