#!/usr/bin/env node
// The throwaway copy `run.sh --copy <template or export file>` serves (#9623): what ends it, what an export file puts
// in it, and its one test Soul.
//
//   node copy.mjs clean <folder>                 ends the copy's programs and removes its folder
//   node copy.mjs guard <folder> <run.sh's pid>  does that too, once run.sh is gone without having done it (kill -9);
//                                                returns at once, leaving a watcher in a session of its own
//   node copy.mjs read <folder> <file>           reads an export file (`god export`) once into the folder, as what the
//                                                copy is seeded with, and prints its name; refuses what is not one
//   node copy.mjs soul <folder> <base> <world>   pairs one test Soul with the copy, in a home inside the folder
//   node copy.mjs creator <folder> <base> <world>  pairs the copy's creator there too: `<folder>/god` does, once
//
// What is ended: a process whose id one of the copy's programs (or a command of its Soul) wrote into `<folder>/pids`
// before it became that program, or that the Soul's client wrote into its own lock, and only while its command line names this folder: an id
// the system has given to something else since is left alone. The folder is one `mktemp` made (`souls-copy.XXXXXX`)
// that run.sh marked as its own (`copy`); any other is refused.
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { chmodSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { isMain } from '../../../tools/lib/is-main.mjs';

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

const FORMAT = 'souls-world/1';
const plain = (kind) => String(kind).split('@')[0];

/** What of an export goes into the copy: `nodes` and `names` as the world's facts give them (`v2/tools/import-eden/src/
 *  given.rs`), `entries` the kinds its creator made, and `left`, what stays behind. Nothing else the file may hold goes:
 *  its world's address, a Soul's body and what it held, a field naming one of those. Words a creator gave (a title, a
 *  calendar entry's) are named by their record in the file and by their hash in a world's facts, as its own names are.
 *  Throws in one sentence what is no export. */
export function kept(file) {
  if (file?.format !== FORMAT) throw new Error(`it is not a world's export (${FORMAT}), as its creator's \`god export\` writes it${typeof file?.format === 'string' ? `: it says ${file.format.slice(0, 40)}` : ''}`);
  const all = file.nodes;
  if (!Array.isArray(all) || all.some((n) => typeof n?.id !== 'string' || typeof n.kind !== 'string') || all.filter((n) => n.parent === null).length !== 1) throw new Error('its nodes cannot be read: the file is cut off or was changed by hand');
  const left = { bodies: 0, fields: {} }, entries = {}, gone = new Set();
  for (const n of all) {
    if ((n.links ?? []).some((l) => plain(l.type) === 'souls:body-of')) { left.bodies++; gone.add(n.id); }
    if (plain(n.kind) !== 'souls:kind') continue;
    // a creator's own kind: an entry of the copy's, its newest record last
    gone.add(n.id);
    // (one that names another of its creator's by its revision names it plainly here: it is made again, as an entry)
    try { const e = JSON.parse(Buffer.from(n.fields[2].hex, 'hex').toString('utf8').replace(/@1220[0-9a-f]{64}/g, '')); entries[plain(e.kind)] = e; } catch { throw new Error(`the kind its creator made at ${n.id} cannot be read`); }
  }
  for (let more = true; more;) { more = false; for (const n of all) if (!gone.has(n.id) && gone.has(n.parent)) { gone.add(n.id); more = true; } }
  const nodes = all.filter((n) => !gone.has(n.id)), here = new Set(nodes.map((n) => n.id));
  const links = nodes.flatMap((n) => (n.links ?? []).filter((l) => l.ends.every((e) => here.has(e))));
  for (const l of links) here.add(l.id);
  const names = Object.fromEntries(Object.entries(file.names ?? {}).filter(([, t]) => typeof t === 'string'));
  const told = (v) => {
    const words = Array.isArray(v?.map) && v.map.length === 1 && v.map[0][0] === 21 ? file.words?.[v.map[0][1]?.id] : undefined;
    if (typeof words !== 'string') return v;
    const hex = createHash('sha256').update(words).digest('hex');
    names[hex] = words;
    return { hex };
  };
  const known = (v) => Array.isArray(v) ? v.every(known) : v && typeof v === 'object' ? (v.id === undefined || here.has(v.id)) && known((v.map ?? []).map(([, x]) => x)) : true;
  const fieldsOf = (n) => Object.fromEntries(Object.entries(n.fields ?? {}).map(([k, v]) => [k, told(v)]).filter(([k, v]) => {
    if (known(v)) return true;
    const what = `${plain(n.kind)} ${k}`;
    left.fields[what] = (left.fields[what] ?? 0) + 1;
    return false;
  }));
  return {
    nodes: nodes.map(({ id, kind, parent, pose, links: owned, ...n }) => ({ id, kind, parent, fields: fieldsOf({ kind, ...n }), ...(pose ? { pose } : {}), ...(owned ? { links: owned.filter((l) => here.has(l.id)) } : {}) })),
    names, entries, left,
  };
}

/** Reads `from` once and writes what the copy is seeded with into its folder: `facts.json`, an empty world's with the
 *  file's nodes, and `kinds/`, the kinds its creator made. → the copy's name (the world's, else the file's) and what
 *  stayed behind. */
function readExport(dir, from) {
  dir = own(dir);
  let file, world;
  try { file = JSON.parse(readFileSync(from, 'utf8')); } catch (e) { throw new Error(`${basename(from)}: ${e instanceof SyntaxError ? 'it is not JSON: the file is cut off or is something else' : e.code ?? e.message}`); }
  try { world = kept(file); } catch (e) { throw new Error(`${basename(from)}: ${e.message}`); }
  const { nodes, names, entries, left } = world;
  const empty = JSON.parse(readFileSync(join(import.meta.dirname, '../../../worlds/templates/empty/facts.json'), 'utf8'));
  writeFileSync(join(dir, 'facts.json'), JSON.stringify({ ...empty, nodes, names }));
  mkdirSync(join(dir, 'kinds'));
  for (const [k, e] of Object.entries(entries)) writeFileSync(join(dir, 'kinds', `${k.replace(/[^a-z0-9_-]+/gi, '.')}.json`), JSON.stringify(e));
  const slug = (t) => t.toLowerCase().replace(/(\.souls)?\.json$/, '').replace(/[^a-z0-9]+/g, '-').replace(/-copy-[0-9a-f]{8}$/, '').replace(/^-+|-+$/g, '');
  const name = slug(typeof file.world === 'string' ? file.world : '') || slug(basename(from)) || 'world';
  const fields = Object.entries(left.fields).map(([k, n]) => `${n} of ${k}`);
  writeFileSync(join(dir, 'left'), `${nodes.length} nodes${left.bodies ? `; left out ${left.bodies} Souls` : ''}${fields.length ? `; left out what fields name outside the file: ${fields.join(', ')}` : ''}\n`);
  return name.slice(0, 30).replace(/-+$/, '');
}

const q = (s) => `'${s.replaceAll("'", "'\\''")}'`;
/** One command of the copy's client → its answer. */
function cli(dir, ...words) {
  const r = spawnSync(join(dir, 'soul'), words, { encoding: 'utf8', timeout: 90_000 });
  for (const line of (r.stdout ?? '').trim().split('\n').reverse()) try { return JSON.parse(line); } catch { /* not its answer */ }
  throw new Error(`soul ${words.join(' ').slice(0, 40)} gave no answer: ${(r.stderr ?? '').slice(-300)}`);
}
/** Pairs as a person's agent does (`words`), approved by the local test sign-in of the copy's creator; an address that is
 *  not this machine's own is asked nothing. */
async function pair(dir, base, ...words) {
  if (!['127.0.0.1', 'localhost', '[::1]'].includes(new URL(base).hostname)) throw new Error(`${base} is not a copy on this machine`);
  const asked = cli(dir, ...words);
  if (!asked.code) throw new Error(`the pairing gave no code: ${JSON.stringify(asked).slice(0, 300)}`);
  const yes = await fetch(new URL('/v1/pair/approve', base), { method: 'POST', headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ code: asked.code, confirm: true, test_person: process.env.V2_CREATOR || 'Ada' }) });
  if (!yes.ok) throw new Error(`the approval answered ${yes.status}`);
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
  // Its Soul's and its creator's sign-in are for this copy alone, kept in this home; no other world is paired from it.
  const only = `if [ "$1" = pair ]; then to=$2; elif [ "$1 $2" = 'god pair' ]; then to=$3; else to=${q(world)}; fi
[ "$to" = ${q(world)} ] || { echo ${q(`this is for the throwaway copy ${world} on this machine, paired already, and for no other world`)} >&2; exit 2; }`;
  writeFileSync(command, `#!/bin/sh\n${only}\necho $$ >> ${q(join(dir, 'pids'))} && cd ${q(home)} && exec env -i ${Object.entries(env).map(([k, v]) => `${k}=${q(v)}`).join(' ')} ${q(process.execPath)} ${q(client)} "$@"\n`);
  chmodSync(command, 0o700);
  const god = join(dir, 'god'), made = join(dir, 'god.paired');
  writeFileSync(god, `#!/bin/sh
[ -f ${q(made)} ] || ${[process.execPath, fileURLToPath(import.meta.url), 'creator', dir, base, world].map(q).join(' ')} || exit 1
exec ${q(command)} god "$@"
`);
  chmodSync(god, 0o700);
  await pair(dir, base, 'pair', world);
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
    else if (what === 'read') console.log(readExport(dir, rest[0]));
    else if (what === 'soul') await soul(dir, ...rest);
    else if (what === 'creator') await creator(dir, ...rest);
    else throw new Error('usage: copy.mjs clean|guard|read|soul|creator <folder> ...');
  } catch (e) { console.error(`copy: ${e.message}`); process.exitCode = 1; }
}
