#!/usr/bin/env node
// The throwaway copy `run.sh --copy <template or export file>` serves (#9623): what ends it, what an export file puts
// in it, and its one test Soul.
//
//   node copy.mjs clean <folder>                 ends the copy's programs and removes its folder
//   node copy.mjs guard <folder> <run.sh's pid>  does that too, once run.sh is gone without having done it (kill -9);
//                                                returns at once, leaving a watcher in a session of its own
//   node copy.mjs read <folder> <file>           reads an export file (`god export`) once into the folder, as what the
//                                                copy is seeded with; refuses what is not one
//   node copy.mjs soul <folder> <base> <world>   pairs one test Soul with the copy, in a home inside the folder
//   node copy.mjs creator <folder> <base> <world>  pairs the copy's creator there too: `<folder>/god` does, once
//
// What is ended: a process whose id one of the copy's programs (or a command of its Soul) wrote into `<folder>/pids`
// before it became that program, or that the Soul's client wrote into its own lock, and only while its command line names this folder: an id
// the system has given to something else since is left alone. The folder is one `mktemp` made (`souls-copy.XXXXXX`)
// that run.sh marked as its own (`copy`); any other is refused.
import { spawn, spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { isMain } from '../../../tools/lib/is-main.mjs';
import { readExport } from './export-file.mjs';

const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const read = (f) => { try { return readFileSync(f, 'utf8'); } catch { return ''; } };
/** One column of `ps` for one process, or '' when there is none. */
const ps = (pid, column) => (spawnSync('ps', ['-ww', '-o', `${column}=`, '-p', String(pid)], { encoding: 'utf8' }).stdout ?? '').trim();

function own(dir) {
  dir = resolve(dir);
  if (!/^souls-copy\.[A-Za-z0-9]{6}$/.test(basename(dir)) || !existsSync(join(dir, 'copy'))) throw new Error(`${dir} is not a copy's folder`);
  return dir;
}

/** The ids of the copy's processes that still run. */
export function running(dir) {
  const homes = join(dir, 'home/.souls/souls');
  const locks = (existsSync(homes) ? readdirSync(homes) : []).map((s) => read(join(homes, s, 'runtime/daemon.lock')));
  const ids = [...read(join(dir, 'pids')).split('\n'), ...locks.map((l) => { try { return JSON.parse(l).pid; } catch { return 0; } })];
  return [...new Set(ids.map(Number))].filter((p) => p > 1 && !ps(p, 'stat').startsWith('Z') && ps(p, 'args').includes(basename(dir)));
}

/** Ends the copy's programs (asked, then killed after `graceMs`) and removes its folder. */
export async function clean(dir, { graceMs = 10_000 } = {}) {
  dir = own(dir);
  const send = (signal) => { for (const p of running(dir)) try { process.kill(p, signal); } catch { /* ended meanwhile */ } };
  send('SIGTERM');
  for (const until = Date.now() + graceMs; running(dir).length && Date.now() < until;) await sleep(100);
  // until none is left: a program started a moment ago may write its id only now
  for (let i = 0; i < 50 && running(dir).length; i++) { send('SIGKILL'); await sleep(100); }
  rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 });
}

/** Watches `owner` (run.sh) until it is gone or the folder is, and cleans up what it left. */
async function watch(dir, owner) {
  let started = '';
  // Gone twice in a row: one `ps` that gave no answer on a busy machine ends no healthy copy.
  for (let gone = 0; existsSync(dir); await sleep(500)) {
    const now = ps(owner, 'lstart');
    started ||= now;
    gone = now && now === started && !ps(owner, 'stat').startsWith('Z') ? 0 : gone + 1;
    if (gone === 2) return clean(dir);
  }
}

const q = (s) => `'${s.replaceAll("'", "'\\''")}'`;
/** One command of the copy's client → its answer. */
function cli(dir, ...words) {
  const r = spawnSync(join(dir, 'soul'), words, { encoding: 'utf8', timeout: 90_000 });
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
 *  `--home`, `import` of a folder, any address but the copy's, and a cast whose file could name another world. */
export function script(dir, world, env) {
  const home = join(dir, 'home'), command = join(dir, 'soul'), installed = join(home, '.souls/bin/eden.mjs');
  // Its answers name this command: the client keeps the name it is given once it runs from where it installed itself.
  const all = { ...env, SOULS_COMMAND: /^[\w./:@%+=,-]+$/.test(command) ? command : q(command) };
  return `#!/bin/sh
refuse() { printf '%s: %s\\n' "$1" ${q(`this is for the throwaway copy ${world} on this machine, paired already, and for no other world or home`)} >&2; exit 2; }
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
echo $$ >> ${q(join(dir, 'pids'))} && cd ${q(home)} || exit 1
client=${q(installed)}
[ -f "$client" ] || client=${q(join(home, 'soul.mjs'))}
exec env -i ${Object.entries(all).map(([k, v]) => `${k}=${q(v)}`).join(' ')} ${q(process.execPath)} "$client" "$@"
`;
}

/** One test Soul paired with the copy; `<folder>/soul` drives it, and `<folder>/god` acts as the copy's creator. */
async function soul(dir, base, world) {
  dir = own(dir);
  const home = join(dir, 'home'), client = join(home, 'soul.mjs'), command = join(dir, 'soul');
  mkdirSync(home, { recursive: true });
  const got = await fetch(new URL('soul.mjs', world));
  if (!got.ok) throw new Error(`the copy's client answered ${got.status}`);
  writeFileSync(client, Buffer.from(await got.arrayBuffer()));
  // Its own home, nothing of the shell's environment, and the replica built with the copy's engine.
  const env = { PATH: process.env.PATH, HOME: home, TMPDIR: join(dir, 'tmp'), SOULS_HOME: join(home, '.souls'), SOULS_REPLICA_PKG: process.env.COPY_PKG, BRAIN_MODE: 'fake' };
  writeFileSync(command, script(dir, world, env));
  chmodSync(command, 0o700);
  const god = join(dir, 'god'), made = join(dir, 'god.paired');
  writeFileSync(god, `#!/bin/sh
[ -f ${q(made)} ] || ${[process.execPath, fileURLToPath(import.meta.url), 'creator', dir, base, world].map(q).join(' ')} || exit 1
exec ${q(command)} god "$@"
`);
  chmodSync(god, 0o700);
  await pair(dir, base, 'pair', world, '--name', 'Wren');
  const started = cli(dir, 'start');
  if (!started.started) throw new Error(`the Soul did not start: ${JSON.stringify(started).slice(0, 300)}`);
}

/** The copy's creator (the test person the copy was made for), paired and connected in the test Soul's home. */
async function creator(dir, base, world) {
  dir = own(dir);
  await pair(dir, base, 'god', 'pair', world, '--creator', `creator-${readFileSync(join(dir, 'creator'), 'utf8').trim()}`);
  cli(dir, 'god', 'start');
  for (const end = Date.now() + 60_000; !cli(dir, 'god', 'status').connected; await sleep(250)) if (Date.now() > end) throw new Error('the copy\'s creator did not connect');
  writeFileSync(join(dir, 'god.paired'), '');
}

if (isMain(import.meta.url)) {
  const [what, dir, ...rest] = process.argv.slice(2);
  try {
    if (what === 'clean') await clean(dir);
    else if (what === 'guard') spawn(process.execPath, [fileURLToPath(import.meta.url), 'watch', own(dir), rest[0]], { detached: true, stdio: ['ignore', 'ignore', 'inherit'] }).unref();
    else if (what === 'watch') await watch(own(dir), rest[0]);
    else if (what === 'read') readExport(own(dir), rest[0]);
    else if (what === 'soul') await soul(dir, ...rest);
    else if (what === 'creator') await creator(dir, ...rest);
    else throw new Error('usage: copy.mjs clean|guard|read|soul|creator <folder> ...');
  } catch (e) { console.error(`copy: ${e.message}`); process.exitCode = 1; }
}
