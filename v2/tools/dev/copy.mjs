#!/usr/bin/env node
// The copy `run.sh --copy <template or export file>` serves (#9623): what ends it, what an export file puts in it, and
// its one test Soul. It is thrown away at its end, or with `--dir <folder>` stays in that folder (#10887, stays.mjs).
//
//   node copy.mjs clean <folder>                 ends a throwaway copy's programs and removes its folder
//   node copy.mjs end <folder> <run.sh's pid>    ends the programs of one that stays, and removes nothing
//   node copy.mjs guard <folder> <run.sh's pid>  does the one or the other too, once run.sh is gone without having done
//                                                it (kill -9); returns at once, leaving a watcher in a session of its own
//   node copy.mjs read <folder> <file>           reads an export file (`god export`) once into the folder, as what the
//                                                copy is seeded with; refuses what is not one
//   node copy.mjs models <folder> <program>      puts that file's models into the world's folder, each checked by the
//                                                engine's `assets-check`
//   node copy.mjs commands <folder> <base> <world>  writes `<folder>/soul` and `<folder>/god`, in a folder that
//                                                stays `<folder>/rule` too (rule.mjs), and starts nothing
//   node copy.mjs soul <folder> <base> <world>   pairs one test Soul with the copy, in a home inside the folder; in one
//                                                that stays, starts the Soul it has, and with it each other one there with rules
//                                                of its own: `<folder>/soul` does, once a run
//   node copy.mjs rules <folder>                 says which Souls there have rules of their own, and whether they rest
//   node copy.mjs creator <folder> <base> <world>  pairs the copy's creator there too: `<folder>/god` does, once a run
//
// What is ended: a process whose id one of the copy's programs (or a command of its Soul) wrote into `<folder>/pids`
// before it became that program, or that the Soul's client wrote into its own lock, and only while its command line
// names a file in this folder: an id the system has given to something else since is left alone, and so is everything of
// `pond2` while `pond` ends. What is removed is a folder `mktemp` made (`souls-copy.XXXXXX`), marked by run.sh as a copy
// (`copy`) and not as one that stays (`stays`); any other is refused.
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { chmodSync, existsSync, mkdirSync, readFileSync, readdirSync, realpathSync, renameSync, rmdirSync, rmSync, writeFileSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { isMain } from '../../../tools/lib/is-main.mjs';
import { readExport, takeModels } from './export-file.mjs';

const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const read = (f) => { try { return readFileSync(f, 'utf8'); } catch { return ''; } };
/** What `ps` says, in one language and time zone whatever the shell's are: two starts compare what each was told. */
const ps = (...args) => spawnSync('ps', args, { encoding: 'utf8', maxBuffer: 1 << 28, env: { ...process.env, LC_ALL: 'C', TZ: 'UTC0' } }).stdout ?? '';
/** Every process that has not ended, by its id: its command line. One question for all, however many are looked for. */
const processes = () => new Map(ps('-axww', '-o', 'pid=,stat=,args=').split('\n').map((l) => /^\s*(\d+)\s+([^Z\s]\S*)\s+(.*)$/.exec(l)).filter(Boolean).map(([, pid, , args]) => [Number(pid), args]));

/** Whether the copy in `dir` stays there when it ends. */
export const stays = (dir) => existsSync(join(dir, 'stays'));
const thrownAway = (dir) => /^souls-copy\.[A-Za-z0-9]{6}$/.test(basename(dir)) && existsSync(join(dir, 'copy')) && !stays(dir);
function own(dir) {
  dir = resolve(dir);
  if (!stays(dir) && !thrownAway(dir)) throw new Error(`${dir} is not a copy's folder`);
  return dir;
}

/** What tells the process `pid` from any other that had or will have its id: when it began. '' when it has ended. Linux
 *  reckons the date `ps` gives from the clock, which may be set meanwhile: there it is the boot and the ticks since. */
export function began(pid) {
  if (!existsSync('/proc/self/stat')) return ps('-o', 'stat=,lstart=', '-p', String(pid)).trim().replace(/^(Z.*|\S+\s+)/, '');
  const stat = read(`/proc/${pid}/stat`), [state, ...rest] = stat.slice(stat.lastIndexOf(')') + 2).split(' ');
  return !stat || state === 'Z' ? '' : `${read('/proc/sys/kernel/random/boot_id').trim()} ${rest[18]}`;
}
/** Refuses where nobody can be asked which programs run (an agent's sandbox may forbid `ps`): every world would look ended. */
export function canTell() {
  if (!began(process.pid) || !processes().has(process.pid)) throw new Error('`ps` gives no answer here, so nobody can tell whether this folder\'s world runs. An agent\'s sandbox may forbid it: start this outside of it');
}
/** The id of the run.sh that has the folder of a copy that stays, or undefined. */
export const owner = (dir) => { try { return JSON.parse(readFileSync(join(dir, 'run'), 'utf8')).pid; } catch { return undefined; } };
/** The run.sh that has the folder of a copy that stays: {pid, began, alive}, or null. */
export function holder(dir) {
  try { const h = JSON.parse(readFileSync(join(dir, 'run'), 'utf8')); return { ...h, alive: !!h.began && began(h.pid) === h.began }; } catch { return null; }
}

/** The ids of the copy's processes that still run. */
export function running(dir) {
  const homes = join(dir, 'home/.souls/souls');
  const locks = (existsSync(homes) ? readdirSync(homes) : []).map((s) => read(join(homes, s, 'runtime/daemon.lock')));
  const ids = [...read(join(dir, 'pids')).split('\n'), ...locks.map((l) => { try { return JSON.parse(l).pid; } catch { return 0; } })];
  let real = dir;
  try { real = realpathSync(dir); } catch { /* gone */ }
  const within = (args) => args.includes(`${dir}/`) || args.includes(`${real}/`);
  const all = processes();
  return [...new Set(ids.map(Number))].filter((p) => p > 1 && within(all.get(p) ?? ''));
}

/** Ends the copy's programs: asked, then killed after `graceMs`; for as long as `mine` says so. */
export async function endAll(dir, { graceMs = 10_000, mine = () => true } = {}) {
  const send = (signal) => { if (mine()) for (const p of running(dir)) try { process.kill(p, signal); } catch { /* ended meanwhile */ } };
  send('SIGTERM');
  for (const until = Date.now() + graceMs; mine() && running(dir).length && Date.now() < until;) await sleep(100);
  // until none is left: a program started a moment ago may write its id only now
  for (let i = 0; i < 50 && mine() && running(dir).length; i++) { send('SIGKILL'); await sleep(100); }
}

/** Ends a throwaway copy's programs and removes its folder. */
export async function clean(dir, { graceMs } = {}) {
  dir = resolve(dir);
  if (!thrownAway(dir)) throw new Error(`${dir} is not a copy's folder that goes at its end`);
  await endAll(dir, { graceMs });
  rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 });
}

/** Ends the programs of a copy that stays, while `run` (its run.sh) has its folder: a later run's are left alone. */
export async function end(dir, run, { graceMs } = {}) {
  dir = own(dir);
  const mine = () => owner(dir) === Number(run);
  await endAll(dir, { graceMs, mine });
  if (mine()) rmSync(join(dir, 'run'), { force: true });
}

/** Watches `run` (run.sh) until it is gone or the folder is no longer its, and ends what it left. */
export async function watch(dir, run, { ask = began, everyMs = 500 } = {}) {
  const keep = stays(dir), its = () => (keep ? owner(dir) === Number(run) : existsSync(dir));
  let started = '';
  // Gone twice in a row: one question a busy machine did not answer ends no healthy copy. Nor does a machine that
  // answers nothing at all, not even about this process.
  for (let gone = 0; its(); await sleep(everyMs)) {
    const now = ask(run);
    started ||= now;
    gone = (now && now === started) || !ask(process.pid) ? 0 : gone + 1;
    if (gone === 2) return keep ? end(dir, run) : clean(dir);
  }
}

const q = (s) => `'${s.replaceAll("'", "'\\''")}'`;
/** Set for a command that is not to start the test Soul first: those that start it, and the creator's. */
const ALONE = 'SOULS_COPY_ALONE';
/** One command of the copy's client → its answer. */
function cli(dir, ...words) {
  const r = spawnSync(join(dir, 'soul'), words, { encoding: 'utf8', timeout: 90_000, env: { ...process.env, [ALONE]: '1' } });
  for (const line of (r.stdout ?? '').trim().split('\n').reverse()) try { return JSON.parse(line); } catch { /* not its answer */ }
  throw new Error(`soul ${words.join(' ').slice(0, 40)} gave no answer: ${(r.stderr ?? '').slice(-300)}`);
}
/** Pairs as a person's agent does (`words`), approved by the local test sign-in of the person the copy was made
 *  for; an address that is not this machine's own is asked nothing. */
async function pair(dir, base, ...words) {
  if (!['127.0.0.1', 'localhost', '[::1]'].includes(new URL(base).hostname)) throw new Error(`${base} is not a copy on this machine`);
  const asked = cli(dir, ...words);
  if (!asked.code) throw new Error(`the pairing gave no code: ${JSON.stringify(asked).slice(0, 300)}`);
  const yes = await fetch(new URL('/v1/pair/approve', base), { method: 'POST', headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ code: asked.code, confirm: true, test_person: readFileSync(join(dir, 'creator-name'), 'utf8').trim() }) });
  if (!yes.ok) throw new Error(`the approval answered ${yes.status}`);
}

/** `<folder>/soul`: the copy's client, in the copy's own home and with `env` alone. Its Soul's and its creator's sign-in
 *  are for this copy, so what would open another home or ask another world is refused before the client reads it:
 *  `--home`, `import` of a folder, any address but the copy's, and a cast whose file could name another world. `first`,
 *  the command that starts its Soul, runs before the first one that is let through. */
export function script(dir, world, env, first) {
  const home = join(dir, 'home'), command = join(dir, 'soul'), installed = join(home, '.souls/bin/eden.mjs');
  // Its answers name this command: the client keeps the name it is given once it runs from where it installed itself.
  const all = { ...env, SOULS_COMMAND: /^[\w./:@%+=,-]+$/.test(command) ? command : q(command) };
  return `#!/bin/sh
refuse() { printf '%s: %s\\n' "$1" ${q(`this is for the ${stays(dir) ? 'copy' : 'throwaway copy'} ${world} on this machine, and for no other world or home`)} >&2; exit 2; }
last= cast= brings= god=
for word do
  case $word in
    --home | --home=*) refuse --home ;;
    [Hh][Tt][Tt][Pp]:* | [Hh][Tt][Tt][Pp][Ss]:*)
      [ "\${word%/}" = ${q(world.replace(/\/$/, ''))} ] || refuse "$word"
      [ "$last" != --world ] || cast= ;;
    up) [ "$last" != cast ] || cast=1 ;;
    god) god=1 ;;
    import) [ "$god" ] || brings=1 ;;
    *) [ -z "$brings" ] || [ ! -e "$word" ] || refuse import ;;
  esac
  last=$word
done
[ -z "$cast" ] || refuse 'cast up without --world and the address of this copy'
[ "\${${ALONE}:-}" ] || [ -f ${q(join(dir, 'soul.up'))} ] || ${first} || exit 1
echo $$ >> ${q(join(dir, 'pids'))} && cd ${q(home)} || exit 1
client=${q(installed)}
[ -f "$client" ] || client=${q(join(home, 'soul.mjs'))}
exec env -i ${Object.entries(all).map(([k, v]) => `${k}=${q(v)}`).join(' ')} ${q(process.execPath)} "$client" "$@"
`;
}

/** `<folder>/soul`, which drives the copy's test Soul, and `<folder>/god`, which acts as its creator. Written, not run: no
 *  client starts before one of them is used, or run.sh is asked for it (`--with-soul`). */
function commands(dir, base, world) {
  dir = own(dir);
  const home = join(dir, 'home'), command = join(dir, 'soul'), god = join(dir, 'god');
  const first = (what) => [process.execPath, fileURLToPath(import.meta.url), what, dir, base, world].map(q).join(' ');
  // Its own home, nothing of the shell's environment, and the replica built with the copy's engine.
  const env = { PATH: process.env.PATH, HOME: home, TMPDIR: join(dir, 'tmp'), SOULS_HOME: join(home, '.souls'), SOULS_REPLICA_PKG: process.env.COPY_PKG, BRAIN_MODE: 'fake' };
  writeFileSync(command, script(dir, world, env, first('soul')));
  chmodSync(command, 0o700);
  writeFileSync(god, `#!/bin/sh
[ -f ${q(join(dir, 'god.up'))} ] || ${first('creator')} || exit 1
exec env ${ALONE}=1 ${q(command)} god "$@"
`);
  chmodSync(god, 0o700);
  // Only for a world that stays: a rule counts from a start on. With run.sh's id, which runs this once it takes a signal.
  if (!stays(dir)) return;
  writeFileSync(join(dir, 'rule'), `#!/bin/sh
exec ${[process.execPath, join(import.meta.dirname, 'rule.mjs'), dir, String(process.ppid)].map(q).join(' ')} "$@"
`);
  chmodSync(join(dir, 'rule'), 0o700);
  console.log(`rule  ${join(dir, 'rule')} on evening-rain   (a rule of your own, or one from v2/addons: checked, switched on, and told when it is next seen; off ends it)`);
}

/** Runs `start` unless this run of the copy has done it (`up` is there). One start at a time, the Soul's and the creator's
 *  share a home: a command given meanwhile waits. */
async function once(dir, up, start) {
  const done = join(dir, up), mark = join(dir, 'up.new');
  for (const end = Date.now() + 120_000; ; await sleep(200)) {
    if (existsSync(done)) return;
    try { mkdirSync(mark); break; } catch (e) { if (e.code !== 'EEXIST') throw e; }
    if (Date.now() > end) throw new Error(`another command has been starting a client for two minutes; if none runs any more, delete the empty folder ${mark}`);
  }
  try {
    if (!existsSync(done)) { await start(); writeFileSync(done, ''); }
  } finally { rmdirSync(mark); }
}

/** The client the copy serves, put in the home its Soul and its creator share. */
async function client(dir, world) {
  const home = join(dir, 'home');
  mkdirSync(home, { recursive: true });
  const got = await fetch(new URL('soul.mjs', world));
  if (!got.ok) throw new Error(`the copy's client answered ${got.status}`);
  // whole or not at all: the other command may be running it
  writeFileSync(join(home, 'soul.mjs.new'), Buffer.from(await got.arrayBuffer()));
  renameSync(join(home, 'soul.mjs.new'), join(home, 'soul.mjs'));
}

const saved = (f) => { try { return JSON.parse(readFileSync(f, 'utf8')) ?? {}; } catch { return {}; } };
/** The Souls paired in this home, by id, the copy's own first. */
const paired = (dir) => Object.keys(saved(join(dir, 'home/.souls/config.json')).souls ?? {});
/** How many entries of a schedule may still come: one whose `until` is over does not, nor one for a single time that the client has marked; an owner's note is none. */
const timed = (text, marks, now) => text.split('\n').map((l) => l.trimEnd()).filter((l) => {
  const [, id, when] = /^- (s\d+) · ([^·]+) · /.exec(l) ?? [], until = / · until (\S+)/.exec(l)?.[1];
  return id && !(Date.parse(until) <= now) && (when.startsWith('every ') || !marks?.[`${id}@${createHash('sha256').update(l).digest('hex').slice(0, 12)}`]);
}).length;
/** The Souls of this home with rules of their own (`soul rule`), `[name, how many, id]`, read from what their client saved:
 *  they rest until a client runs. One its owner quit or retired is not among them. */
export function rules(dir, now = Date.now()) {
  const root = join(dir, 'home/.souls'), list = (r) => (Array.isArray(r?.rules) ? r.rules : []);
  let ids = [];
  try { ids = readdirSync(join(root, 'souls')).filter((id) => id.startsWith('s_') && !existsSync(join(root, 'souls', id, 'runtime/quit.json'))); } catch { /* no Soul yet */ }
  const names = saved(join(root, 'config.json')).souls;
  return ids.filter((id) => !names?.[id]?.retiredAt).map((id) => {
    const at = join(root, 'souls', id), kept = saved(join(at, 'runtime/daemon.json'));
    const own = [...list(kept.habits), ...list(kept.wake), ...list(kept.reflex).filter((r) => !(r?.fired >= r?.max))].filter((r) => !Number.isFinite(r?.expiresAt) || r.expiresAt > now);
    // a name is its owner's words: one line, nothing a terminal obeys
    return [String(names?.[id]?.name ?? id).replace(/[\p{C}\p{Zl}\p{Zp}]/gu, '').slice(0, 60) || id, own.length + timed(read(join(at, 'memory/schedule.md')), kept.schedule?.marks, now), id];
  }).filter(([, n]) => n);
}
const said = (all) => all.map(([name, n]) => `${name}'s ${n === 1 ? 'rule' : `${n} rules`}`).join(', ').replace(/, ([^,]*)$/, ' and $1');

/** One test Soul paired with the copy, its client started, and with it every other Soul's here that has rules of its own. */
async function soul(dir, base, world) {
  await client(dir, world);
  // Paired once: a copy that stays keeps its Soul, whose home holds the world's address.
  const once = join(dir, 'soul.paired');
  if (!existsSync(once)) {
    await pair(dir, base, 'pair', world, '--name', 'Wren');
    writeFileSync(once, '');
  }
  // named, as a home of several Souls asks which
  const [its] = paired(dir), start = (id) => cli(dir, 'start', ...(id ? ['--soul', id] : [])), started = start(its);
  if (!started.started) throw new Error(`the Soul did not start: ${JSON.stringify(started).slice(0, 300)}`);
  for (const [name, , id] of rules(dir)) if (id !== its) {
    let woken; try { woken = start(id); } catch (e) { woken = e.message; }
    if (!woken.started) console.error(`copy: ${name}'s rules still rest: ${JSON.stringify(woken).slice(0, 300)}`);
  }
}

/** The copy's creator (the test person the copy was made for), paired once and connected once a run, in the test Soul's home. */
async function creator(dir, base, world) {
  await client(dir, world);
  const paired = join(dir, 'god.paired');
  if (!existsSync(paired)) {
    await pair(dir, base, 'god', 'pair', world, '--creator', `creator-${readFileSync(join(dir, 'creator'), 'utf8').trim()}`);
    writeFileSync(paired, '');
  }
  cli(dir, 'god', 'start');
  for (const end = Date.now() + 60_000; !cli(dir, 'god', 'status').connected; await sleep(250)) if (Date.now() > end) throw new Error('the copy\'s creator did not connect');
}

if (isMain(import.meta.url)) {
  const [what, dir, ...rest] = process.argv.slice(2);
  try {
    if (what === 'clean') await clean(dir);
    else if (what === 'end') await end(dir, rest[0]);
    else if (what === 'guard') spawn(process.execPath, [fileURLToPath(import.meta.url), 'watch', own(dir), rest[0]], { detached: true, stdio: ['ignore', 'ignore', 'inherit'] }).unref();
    else if (what === 'watch') await watch(own(dir), rest[0]);
    else if (what === 'read') readExport(own(dir), rest[0]);
    else if (what === 'models') takeModels(own(dir), rest[0]);
    else if (what === 'commands') commands(dir, ...rest);
    else if (what === 'rules') {
      // a Soul's rules are awake while its client runs, by the client's own lock
      const live = running(own(dir)), up = (id) => live.includes(Number(saved(join(dir, 'home/.souls/souls', id, 'runtime/daemon.lock')).pid)), all = rules(dir), on = all.filter(([, , id]) => up(id)), off = all.filter(([, , id]) => !up(id)), many = (l) => l.reduce((sum, [, n]) => sum + n, 0) > 1;
      if (all.length) console.log(`rules  ${[on.length && `${said(on)} ${many(on) ? 'are' : 'is'} awake`, off.length && `${said(off)} ${many(off) ? 'rest' : 'rests'} until you wake ${many(off) ? 'them' : 'it'}: ${join(dir, 'soul')} look${paired(dir).length > 1 ? ` --soul ${off[0][2]}` : ''}`].filter(Boolean).join('; ')}`);
    } else if (what === 'soul') await once(own(dir), 'soul.up', () => soul(own(dir), ...rest));
    else if (what === 'creator') await once(own(dir), 'god.up', () => creator(own(dir), ...rest));
    else throw new Error('usage: copy.mjs clean|end|guard|read|models|commands|rules|soul|creator <folder> ...');
  } catch (e) { console.error(`copy: ${e.message}`); process.exitCode = 1; }
}
