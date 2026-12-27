#!/usr/bin/env node
// The world as it was before another engine ran it (#10888). An engine of another day may refuse the folder of a copy that
// stays, or open it and be no good. So a start with another engine than the last first sets a copy of the whole folder
// aside, and only then lets that engine at it. Whichever is the older is not asked: the rule is one in both directions.
//
//   node before.mjs settle <folder> [<what the engine said>]  puts right what a start or a swap left half done: a world an
//                                                 engine was let at and did not open is put back as it was. Every start asks
//                                                 this first, and so does the end of a start that failed
//   node before.mjs aside <folder> <bin> <pkg>    another engine than the last: sets the copy aside, and says so
//   node before.mjs well <folder> <bin> <pkg>     the world has opened: notes the engine
//   node before.mjs kept <bin> <pkg>              where these programs lie that no later build replaces, as V2_BIN= and V2_REPLICA_PKG=
//   node before.mjs back <folder> [<number>]      a person's way back: says which copies there are, or puts one back
//
// They lie beside the folder, in `<folder>.before/`: `<number>-<engine>` and, in a file of that name, what it is; `note`, what
// is under way; `run`, who is changing it now. A folder changes places with a copy by two renames. Between them there is
// no folder, so the note is written first, and whoever finds it goes on from where it stopped.
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, constants, cpSync, existsSync, lstatSync, mkdirSync, readFileSync, readdirSync, renameSync, rmSync, statfsSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { isMain } from '../../../tools/lib/is-main.mjs';
import { endAll, holder } from './copy.mjs';
import { engineKey, sharedRoot } from './engine-build.mjs';
import { long, owes } from './slept.mjs';
import { asWord, note, noted, real, size, take, weight } from './stays.mjs';

/** What is of one run only, or made again at every start: left out of a copy. */
const LEFT = new Set(['logs', 'run', 'pids', 'tmp', 'page', 'client', 'w.sock', 'w.views', 'soul.up', 'soul.up.new', 'god.up', 'god.up.new']);
/** A file, a folder or a link: not the socket a killed program leaves in the world's own folder, which cannot be copied. */
const lies = (f) => { const s = lstatSync(f); return s.isFile() || s.isDirectory() || s.isSymbolicLink(); };
const DAY = 24 * 3_600_000;
const read = (f) => { try { return readFileSync(f, 'utf8'); } catch { return ''; } }, json = (f) => { try { return JSON.parse(read(f)); } catch { return null; } };
const beside = (dir) => `${dir}.before`, under = (dir) => json(join(beside(dir), 'note'));
const write = (f, what) => { writeFileSync(`${f}.new`, `${JSON.stringify(what)}\n`); renameSync(`${f}.new`, f); };
const CHECKOUT = join(import.meta.dirname, '../../..'), RUN = 'v2/tools/dev/run.sh';

const sum = (f) => createHash('sha256').update(readFileSync(f)).digest('hex'), WRITE = ['worldd', 'gatewayd', 'directoryd', 'register-world'];
/** Where the programs in `bin` are kept for good. A checkout's own `target` holds another engine after its next build, and a
 *  world may be started again on its own while it runs; the machine's shared folder of builds has the same ones. */
export function kept(bin, pkg, checkout = CHECKOUT) {
  [bin, pkg] = [resolve(bin), resolve(pkg)];
  const key = read(join(bin, '../engine-build.key')).trim(), at = key && join(sharedRoot(checkout), key);
  if (!at || !WRITE.every((p) => existsSync(join(at, 'bin', p)) && sum(join(at, 'bin', p)) === sum(join(bin, p)))) return { bin, pkg };
  return { bin: join(at, 'bin'), pkg: pkg === join(bin, '../wasm-load/pkg') ? join(at, 'pkg') : pkg };   // another one was named by hand
}
/** The engine of the programs in `bin`: all that writes in a folder, its Soul's client too. */
export function engineOf(...of) {
  const { bin, pkg } = kept(...of), checkout = of[2] ?? CHECKOUT, git = (...args) => (spawnSync('git', ['-C', checkout, ...args], { encoding: 'utf8' }).stdout ?? '').trim();
  const h = createHash('sha256');
  for (const p of WRITE) h.update(`${p} ${sum(join(bin, p))}\n`);
  h.update(json(join(checkout, 'v2/client/release.json'))?.version ?? '');
  const build = json(join(bin, '../key.json')), kit = build?.kit ?? json(join(bin, '../../kit.json'))?.version ?? null;
  const ours = !kit && !!build && build.key === engineKey(checkout), commit = ours ? git('rev-parse', '--short=10', 'HEAD') || null : null;
  const changed = ours ? git('status', '--porcelain', '--', 'v2', 'content').split('\n').filter(Boolean).length : 0;
  return { hash: h.digest('hex'), name: kit ? `kit ${kit}` : commit ? `your build of ${commit}${changed ? ` and ${changed} changed file(s)` : ''}` : `the programs in ${bin}`, kit, commit, changed, bin, pkg };
}
const called = (engine) => engine?.name ?? 'an engine it has no note of';
/** How a person goes on with `engine`: its programs where they are kept, else the commit they are made of again. */
export function goOn(dir, engine) {
  const start = `${RUN} --dir ${asWord(dir)}`;
  if (!engine) return `${start}, from the checkout you ran it with last`;
  const by = `V2_BIN=${asWord(engine.bin)} V2_REPLICA_PKG=${asWord(engine.pkg)} ${start}`;
  if (existsSync(join(engine.bin, 'worldd')) && existsSync(join(engine.pkg, 'replica.js'))) return by;
  if (engine.commit && !engine.changed) return `git checkout ${engine.commit} && ${start}`;
  return `its programs are not in ${engine.bin} any more, and nobody can say what they were built of: put them there again, then ${by}`;
}

/** The copies that are there: {n, name, at, engine, why}, the oldest first. A person may have deleted some. */
export function copies(dir) {
  const b = beside(dir), all = existsSync(b) ? readdirSync(b) : [];
  return all.filter((f) => /^\d+-.*\.json$/.test(f) && all.includes(f.slice(0, -5))).map((f) => ({ ...json(join(b, f)), n: Number(/^\d+/.exec(f)[0]), name: f.slice(0, -5) })).sort((x, y) => x.n - y.n);
}
const named = (dir, engine) => {
  const b = beside(dir), n = Math.max(0, ...(existsSync(b) ? readdirSync(b) : []).map((f) => Number(/^(\d+)-/.exec(f)?.[1] ?? 0))) + 1;
  return `${n}-${(engine?.kit ? `kit-${engine.kit}` : engine?.commit ? `build-${engine.commit}` : 'programs').replace(/[^\w.-]/g, '-')}`;
};
/** Removes a copy, under the name of one not made yet: what a kill leaves of it is never taken for a whole one. */
function drop(dir, name) {
  const b = beside(dir), half = join(b, 'new');
  rmSync(half, { recursive: true, force: true });
  if (existsSync(join(b, name))) renameSync(join(b, name), half);
  rmSync(join(b, `${name}.json`), { force: true });
  rmSync(half, { recursive: true, force: true });
}

/** Has `work` done while nobody else changes the folder or runs in it. */
async function alone(dir, work) {
  const b = beside(dir);
  mkdirSync(b, { recursive: true });
  const free = await take(b, process.pid, () => new Error(`${dir} is just being changed by another start: try again in a moment`));
  let mine;
  try {
    if (existsSync(dir)) mine = await take(dir, process.pid, () => new Error(`the world of ${dir} runs: stop it first`));
    if (mine) await endAll(dir);   // what a killed run left: a program of it would write in the folder that takes its place
    return await work();
  } finally { mine?.(); free(); }
}
/** The two renames the note tells of: the folder to `out`, the copy `into` its place; what is done already is not done again. */
function swap(dir, it) {
  const b = beside(dir), out = join(b, it.out), into = join(b, it.into);
  if (existsSync(into)) {
    if (existsSync(dir)) {
      if (existsSync(out)) throw new Error(`${dir} is there again though ${out} was moved from it: move one of the two away, and start again`);
      write(`${out}.json`, { at: new Date().toISOString(), engine: it.engine, why: it.why });
      renameSync(dir, out);
    }
    renameSync(into, dir);
  }
  rmSync(`${into}.json`, { force: true });
  rmSync(join(out, 'run'), { force: true });
  if (it.why === 'tried') for (const c of copies(dir)) if (c.why === 'tried' && c.name !== it.out) drop(dir, c.name);   // the newest is enough
  if (!existsSync(dir)) throw new Error(`there is no world at ${dir}, and none to put there: the last is ${out}`);
  rmSync(join(b, 'note'), { force: true });
}

/** Puts right what was left half done. `said`: what the engine said as it ended, when it is known that it did. → words, or ''. */
export async function settle(dir, said = '') {
  if (!existsSync(dirname(resolve(dir)))) return '';   // the first start of a folder that is still to be made
  dir = real(dir);
  if (!under(dir) || holder(dir)?.alive) return '';
  return alone(dir, () => {
    const b = beside(dir), it = under(dir), done = () => { rmSync(join(b, 'note'), { force: true }); return ''; };
    if (!it) return done();
    if (it.out) { swap(dir, it); return it.why === 'back' ? `the change you asked for was broken off, and is done now: this is the world ${called(noted(dir)?.engine)} ran` : 'the world is as it was before the last start'; }
    if (noted(dir)?.engine?.hash === it.to.hash) { if (it.spare && it.copy) drop(dir, it.copy); return done(); }   // it has opened
    if (!it.copy) { rmSync(join(b, 'new'), { recursive: true, force: true }); return done(); }                     // it was not let at the folder yet
    if (!existsSync(join(b, it.copy))) { done(); return `the world had not opened with ${called(it.to)} when that start ended, and the copy made before it, ${join(b, it.copy)}, is not there any more: the folder is as that start left it`; }
    const plan = { out: `${named(dir, it.to)}-tried`, into: it.copy, engine: it.to, why: 'tried' }, was = json(join(b, `${it.copy}.json`))?.engine;
    write(join(b, 'note'), plan);
    swap(dir, plan);
    return `${said ? `${called(it.to)} cannot open this world: ${said}` : `the world had not opened with ${called(it.to)} when that start ended`}\n  The folder is as it was; what was tried, with its logs, is in ${join(b, plan.out)}\n  To go on with ${called(was)}: ${goOn(dir, was)}`;
  });
}

const kinds = (e) => (e?.kit ? 'kit' : 'own');
/** Whether files here can share their bytes with a copy (then it takes no room). */
function shares(dir, b) {
  try { copyFileSync(join(dir, 'stays'), join(b, 'new.try'), constants.COPYFILE_FICLONE_FORCE); return true; } catch { return false; } finally { rmSync(join(b, 'new.try'), { force: true }); }
}
/** Sets the stopped world aside when `engine` is another than the one that ran it last. → words, or ''. */
export function aside(dir, engine, room = (b) => { const s = statfsSync(b); return s.bavail * s.bsize; }) {
  dir = real(dir);
  const was = noted(dir)?.engine ?? null, b = beside(dir);
  if (was?.hash === engine.hash) return '';
  mkdirSync(b, { recursive: true });
  rmSync(join(b, 'new'), { recursive: true, force: true });
  const bytes = weight(dir), free = shares(dir, b) ? Infinity : room(b);
  if (free < bytes * 1.1) throw new Error(`${engine.name} is another engine than the last (${called(was)}), and gets at this world only when a copy of it is kept. That needs ${size(bytes)}, and ${size(free)} are free: make room, or go on with the last one: ${goOn(dir, was)}`);
  const name = named(dir, was), to = join(b, 'new');
  write(join(b, 'note'), { to: engine, copy: null });
  cpSync(dir, to, { recursive: true, mode: constants.COPYFILE_FICLONE, preserveTimestamps: true, verbatimSymlinks: true, filter: (f) => (dirname(f) !== dir || !LEFT.has(basename(f))) && lies(f) });
  // Between two builds of one's own a copy a day is enough; one of a kit's world stays until a person deletes it.
  const today = kinds(was) === 'own' && kinds(engine) === 'own' && copies(dir).some((c) => c.why === 'before' && kinds(c.engine) === 'own' && Date.now() - Date.parse(c.at) < DAY);
  write(join(b, `${name}.json`), { at: new Date().toISOString(), engine: was, why: 'before' });
  renameSync(to, join(b, name));
  write(join(b, 'note'), { to: engine, copy: name, spare: today });
  const n = copies(dir).length;
  return `${engine.name}; the last time ${was?.name === engine.name ? 'they were others' : called(was)}. ${today ? 'A copy of the world is kept until it has opened; one of today is there already' : `The world as it was is kept: ${join(b, name)}, ${size(bytes)}${n > 1 ? `; ${n} such copies are there, and one you do not need can be deleted` : ''}`}`;
}

/** The world has opened: from here on it is `engine`'s. */
export function well(dir, engine) {
  dir = real(dir);
  const it = under(dir);
  if (noted(dir).engine?.hash !== engine.hash) note(dir, { ...noted(dir), engine });
  if (it?.spare && it.copy) drop(dir, it.copy);
  if (it) rmSync(join(beside(dir), 'note'), { force: true });
}

/** Steps a second a world makes good after a stop (the pond village: 3,000 on a laptop, 7,000 on a CI machine). */
const STEPS = 3000;
/** How far back the world of a copy stands: it owes that time, however late the copy was made. */
const ago = (dir, c) => owes(json(join(beside(dir), c.name, 'world/health.json'))) || Date.now() - Date.parse(c.at);
const takes = (ms) => long(Math.max(1000, (ms * 20) / STEPS));
/** A person's way back: the list, or with a number the copy in the folder's place. It starts nothing: this checkout's engine
 *  would be another one again. → words */
export async function back(dir, n) {
  dir = real(dir);
  const first = await settle(dir), all = copies(dir);
  const line = (c) => `  ${c.n}  ${new Date(Date.now() - ago(dir, c)).toLocaleString('en-US', { dateStyle: 'medium', timeStyle: 'short' })}, ${c.why === 'tried' ? `as ${called(c.engine)} left it when it did not open` : `last run by ${called(c.engine)}`}, ${size(weight(join(beside(dir), c.name)))}; to go through the time since then may take it ${takes(ago(dir, c))}`;
  if (!all.length) return `there is no world from before beside ${dir}${first && `\n${first}`}`;
  if (n === undefined || n === '') return `the worlds from before, in ${beside(dir)}:\n${all.map(line).join('\n')}\nTo have one back: ${RUN} --dir ${dir} --back <number>`;
  const c = all.find((x) => x.n === Number(n));
  if (!c) throw new Error(`there is no world number ${n}; there are:\n${all.map(line).join('\n')}`);
  return alone(dir, () => {
    const now = noted(dir), plan = { out: named(dir, now?.engine), into: c.name, engine: now?.engine ?? null, why: 'back' }, went = existsSync(dir), stood = ago(dir, c);
    write(join(beside(dir), 'note'), plan);
    swap(dir, plan);
    return `the world is back as it was ${long(stood)} ago${went ? `. What was built since is not in it: that world is kept, as number ${/^\d+/.exec(plan.out)[0]}, in ${join(beside(dir), plan.out)}` : ''}\n  At its next start it goes through the time since then, which may take ${takes(stood)}. A page that is still open shows the other world until you load it again\n  It was last run by ${called(c.engine)}. To go on with that: ${goOn(dir, c.engine)}`;
  });
}

if (isMain(import.meta.url)) {
  const [what, dir, ...rest] = process.argv.slice(2);
  try {
    if (what === 'kept') { const k = kept(dir, rest[0]); console.log(`V2_BIN=${k.bin}\nV2_REPLICA_PKG=${k.pkg}`); process.exit(); }
    const said = what === 'settle' ? await settle(dir, rest[0]) : what === 'aside' ? aside(dir, engineOf(...rest)) : what === 'well' ? well(dir, engineOf(...rest)) : what === 'back' ? await back(dir, rest[0]) : null;
    if (said === null) throw new Error('usage: before.mjs settle|aside|well|back <folder> ..., or kept <bin> <pkg>');
    if (said) console.log(`${what === 'aside' ? 'engine  ' : 'run.sh: '}${said}`);
  } catch (e) { console.error(`run.sh: ${e.message}`); process.exitCode = 1; }
}
