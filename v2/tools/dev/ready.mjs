#!/usr/bin/env node
// What a local world needs that is not here yet: said first, then fetched, so that a clone and `run.sh` are all it takes
// (#9473, #8641). `run.sh` asks it before it builds or downloads anything.
//
//   node ready.mjs [--plan] [--page] [--no-client] [--checkout <dir>]
//
// - **The engine's programs.** When a published world kit was built from this checkout's v2/ and content/, its programs
//   for this machine are fetched once and put where engine-build.mjs keeps this version's shared build, which then has
//   nothing to build. Otherwise engine-build.mjs builds, and one sentence here says why.
//   Which kit fits: the kits are the tags `kit-<version>` of the repository, and a kit was built from the commit its tag
//   names; the trees of v2/ and content/ there are compared with those on disk. A commit this clone does not hold (a
//   clone of one tag holds one) is judged by `sources` in the kit's kit.json, where it has that.
//   What is checked: the download against the sha256 published beside it, each file against the kit's own list, and that
//   `worldd` starts on this machine. The hash comes from the same place as the kit and as these sources: it finds a
//   broken download, not a kit changed together with its hash by somebody who can change the releases.
// - **caddy.** One on PATH (or the one CADDY names) when it is new enough; else the version the checks here use, checked
//   against its published sha512 (below), kept beside the shared builds. The one on PATH is left as it is.
//
// Everything goes into the checkout's ignored `.local/` (the main checkout's, for a worktree). Prints what it will do on
// stderr and `CADDY=<path>` on stdout; --plan prints on stdout what it would do, asks only which kits there are, writes
// nothing, and exits 1 when the run would stop. SOULS_KITS names another repository's address (a fork that publishes
// its own kits, the tests).
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { hostPlatform, verifyFiles } from '../../../tools/kit/pack.mjs';
import { isMain } from '../../../tools/lib/is-main.mjs';
import { buildDirOf, complete, engineTrees, keyOf, ownAddons, PROGRAMS, publish, sharedRoot } from './engine-build.mjs';
import { lacks } from './copy-page.mjs';

const HERE = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
export const KITS = 'https://github.com/soulsimulation/soulsimulation';
/** The caddy the checks here run (.github/scripts/install-caddy.sh), with its release's own checksums. */
export const CADDY = {
  version: '2.10.0', oldest: '2.10', from: 'https://github.com/caddyserver/caddy/releases/download/v2.10.0',
  files: {
    'linux-x64': { name: 'caddy_2.10.0_linux_amd64.tar.gz', bytes: 14948044, sha512: '626682d623ca04356ab3c9a93a82386cfde6d8243b11f2d0eea9e97ba630c7ada62373401e96b72c6690c98ae8dd004d61fafe477f5249690d5cb251ebbfd2d9' },
    'linux-arm64': { name: 'caddy_2.10.0_linux_arm64.tar.gz', bytes: 13767866, sha512: '6d100bfd609e8cfe6a51afe1b86066ac68f53ac56670c74a7d7537d93c643aa7f0e82b9f3083218eee1d369a427bfcdafcb445c7a730f9fc0ddf546401d95484' },
    'darwin-x64': { name: 'caddy_2.10.0_mac_amd64.tar.gz', bytes: 15300908, sha512: '2c4890f45bf750a73f5114b383e18fd77f58298cdb0cf5f67672e0f8c56e73fad938c20f18f0a154d6d03a1eba5e1835ad047edd1b6c1253d6c857b4fec539a8' },
    'darwin-arm64': { name: 'caddy_2.10.0_mac_arm64.tar.gz', bytes: 14431049, sha512: '05c4d572ca0283620740ec9c188ad4c8ac36a725ee55e9b39457d7b3c11decc8588d648fafbb4116f35fdec8497d606afffafee3ab3cb367fd33505bf5aea9ba' },
  },
};

const sha = (kind, bytes) => createHash(kind).update(bytes).digest('hex');
const MB = (bytes) => `${(bytes / 1e6).toFixed(bytes < 1e8 ? 1 : 0)} MB`;
const say = (line) => process.stderr.write(`run.sh: ${line}\n`);
const run = (cmd, args, opts) => spawnSync(cmd, args, { encoding: 'utf8', ...opts });

// ---- the network: every address is asked twice, and given up when nothing comes for `stall` ms, however long the whole takes

const proxied = () => ((process.env.HTTPS_PROXY || process.env.https_proxy) && !process.env.NODE_USE_ENV_PROXY ? '; behind a proxy set NODE_USE_ENV_PROXY=1 (Node 22.21 or newer)' : '');
/** The bytes at `url`; with `head` its size, or null when there is nothing. */
export async function get(url, { head = false, stall = 30_000, tries = 2, name = '' } = {}) {
  let why = '';
  for (let i = 0; i < tries; i++) {
    const quit = new AbortController(), parts = [];
    let timer, had = 0, said = Date.now();
    const wait = () => { clearTimeout(timer); timer = setTimeout(() => quit.abort(), stall); };
    try {
      wait();
      const res = await fetch(url, { method: head ? 'HEAD' : 'GET', signal: quit.signal });
      if (head && res.status === 404) return null;
      if (!res.ok) { why = `${url} answered ${res.status}`; continue; }
      if (head) return Number(res.headers.get('content-length'));
      for await (const part of res.body) {
        parts.push(part); had += part.length; wait();
        if (name && Date.now() - said > 10_000) { said = Date.now(); say(`${name}: ${MB(had)} so far`); }
      }
      return Buffer.concat(parts);
    } catch (e) {
      const { host } = new URL(url), reason = quit.signal.aborted ? `nothing ${had ? 'more ' : ''}came for ${stall / 1000} s` : e.cause?.code ?? e.message;
      why = had ? `the download from ${host} broke off after ${MB(had)}: ${reason}` : `${host} was not reached: ${reason}${proxied()}`;
    } finally { clearTimeout(timer); }
  }
  throw new Error(why);
}

// ---- which kit fits

/** The published kits, newest first: [{version, commit}]. Git asks, so its own settings for a proxy hold; never for a password. */
export function publishedKits(from = KITS) {
  let r;
  for (let i = 0; i < 2 && r?.status !== 0; i++) {
    r = run('git', ['ls-remote', '--tags', from, 'refs/tags/kit-*'], { timeout: 20_000, stdio: ['ignore', 'pipe', 'pipe'], env: { ...process.env, GIT_TERMINAL_PROMPT: '0', GIT_SSH_COMMAND: 'ssh -o BatchMode=yes' } });
  }
  if (r.status !== 0) throw new Error(`the list of published kits was not reached: ${r.error?.code ?? r.stderr.trim().split('\n').at(-1).replace(/^fatal: /, '')}`);
  const kits = new Map();
  for (const line of r.stdout.split('\n')) {
    const m = /^([0-9a-f]{40})\trefs\/tags\/kit-((\d+)\.(\d+))(\^\{\})?$/.exec(line);
    if (m && (m[5] || !kits.has(m[2]))) kits.set(m[2], { version: m[2], commit: m[1], order: [Number(m[3]), Number(m[4])] });   // `^{}`: an annotated tag's commit
  }
  return [...kits.values()].sort((a, b) => b.order[0] - a.order[0] || b.order[1] - a.order[1]);
}

/** The trees of v2/ and content/ at each kit's commit, by version, for the commits this clone holds. */
function treesHere(checkout, kits) {
  const r = run('git', ['cat-file', '--batch-check'], { cwd: checkout, input: kits.flatMap((k) => [`${k.commit}:v2\n`, `${k.commit}:content\n`]).join(''), env: { ...process.env, GIT_NO_LAZY_FETCH: '1' } });
  const lines = (r.stdout ?? '').split('\n').map((l) => /^([0-9a-f]{40}) tree /.exec(l)?.[1]);
  return new Map(kits.map((k, i) => [k.version, { v2: lines[2 * i], content: lines[2 * i + 1] }]).filter(([, t]) => t.v2 && t.content));
}

/** The kit built from `trees` (or from `all`, the same with every add-on counted), with what of it this machine fetches, or {why} in words: there is none for it. */
export async function kitFor({ checkout, trees, all = trees, host = hostPlatform(), from = KITS }) {
  const kits = publishedKits(from), here = treesHere(checkout, kits), same = (t) => !!t && [trees, all].some((of) => t.v2 === of.v2 && t.content === of.content);
  const at = (k, name) => `${from}/releases/download/kit-${k.version}/${name}`, about = async (k) => JSON.parse(await get(at(k, 'kit.json')));
  let kit = kits.find((k) => same(here.get(k.version)));
  for (const k of kit ? [] : kits.filter((x) => !here.has(x.version)).slice(0, 3)) if (same((await about(k).catch(() => null))?.sources)) { kit = k; break; }
  if (!kit && !kits.length) return { why: 'no kit is published' };
  const near = kit ?? kits[0], list = await about(near), whole = `souls-kit-${near.version}`, files = [{ name: whole }];
  if (!list.platforms.includes(host)) files.push({ name: `${whole}-${host}` });   // programs for one more machine, in a file beside the kit
  for (const f of files) { f.url = at(near, `${f.name}.tar.gz`); f.hash = at(near, `${f.name}.sha256`); f.bytes = await get(f.url, { head: true }); }
  const none = files.some((f) => f.bytes === null) && `${list.platforms.join(', ')}, none for this machine (${host})`;
  if (!kit) return { why: none ? `no published programs were built from these sources (the newest, kit ${near.version}, are for ${none})`
    : `no published programs were built from these sources (the newest, kit ${near.version}, are of other ones); to start without a build, clone the newest release: git clone --depth 1 --branch v<its number> ${from}` };
  if (none) return { why: `kit ${kit.version} is built from these sources and has programs for ${none}` };
  const kept = list.files.filter((f) => f.name.startsWith('lib/') || f.name.startsWith(`bin/${host}/`));
  return { ...kit, files, bytes: files.reduce((n, f) => n + f.bytes, 0), unpacked: files.length > 1 ? null : kept.reduce((n, f) => n + f.bytes, 0) };   // kit.json does not list what the second file holds
}

/** Fetches `kit`, checks it and shares its programs as this engine version's build. Throws, in words, when it is not whole. */
export async function fetchKit(kit, { root, key, host = hostPlatform() }) {
  await scratch(root, async (dir) => {
    for (const f of kit.files) {
      const bytes = await get(f.url, { name: `kit ${kit.version}` }), want = (await get(f.hash)).toString('utf8').trim().split(/\s/)[0], is = sha('sha256', bytes);
      if (is !== want) throw new Error(`${f.name}.tar.gz did not arrive as it was published (its sha256 is ${is.slice(0, 12)}…, the published one ${want.slice(0, 12)}…) and is thrown away`);
      writeFileSync(join(dir, 'kit.tar.gz'), bytes);
      const parts = f === kit.files[0] ? ['kit.json', 'lib', ...(kit.files.length > 1 ? [] : [`bin/${host}`])] : [`bin/${host}`];
      const tar = run('tar', ['-xzf', join(dir, 'kit.tar.gz'), '-C', dir, ...parts]);
      if (tar.status !== 0) throw new Error(`${f.name}.tar.gz does not unpack: ${tar.error?.code ?? tar.stderr.trim().split('\n')[0]}`);
    }
    const list = JSON.parse(readFileSync(join(dir, 'kit.json'), 'utf8')), bin = join(dir, 'bin', host);
    if (list.version !== kit.version || list.commit !== kit.commit) throw new Error(`the kit under the tag kit-${kit.version} says it is ${list.version} of another commit`);
    const wrong = [...verifyFiles(dir, { ...list, files: list.files.filter((f) => f.name.startsWith('lib/') || f.name.startsWith(`bin/${host}/`)) }), ...PROGRAMS.filter((p) => !existsSync(join(bin, p))).map((p) => `${p}: missing`)];
    if (wrong.length) throw new Error(`kit ${kit.version} is not whole: ${wrong.join('; ')}`);
    // The programs are built on one system and may not start on an older one: found out here, not in the world's log.
    const runs = run(join(bin, 'worldd'), ['schemas'], { timeout: 20_000 });
    if (runs.status !== 0) throw new Error(`the programs of kit ${kit.version} do not start on this machine (${runs.error?.code ?? (runs.stderr.trim().split('\n')[0].replaceAll(`${bin}/`, '') || (runs.signal ? `the system ended worldd: ${runs.signal}` : `exit ${runs.status}`))})`);
    publish(root, key, bin, join(dir, 'lib'), { kit: kit.version, fetched: new Date().toISOString() });
  });
}

/** Runs `work` in a new folder of `root` that is gone afterwards, also when this is stopped; one a killed run left goes first. */
async function scratch(root, work) {
  mkdirSync(root, { recursive: true });
  for (const d of readdirSync(root)) {
    const pid = Number(/^\.tmp-ready-(\d+)-/.exec(d)?.[1] ?? 0);
    try { if (pid) process.kill(pid, 0); } catch (e) { if (e.code === 'ESRCH') rmSync(join(root, d), { recursive: true, force: true }); }
  }
  const dir = mkdtempSync(join(root, `.tmp-ready-${process.pid}-`)), gone = () => rmSync(dir, { recursive: true, force: true }), stop = () => { gone(); process.exit(130); };
  for (const s of ['SIGINT', 'SIGTERM', 'SIGHUP']) process.once(s, stop);
  try { return await work(dir); } finally { gone(); for (const s of ['SIGINT', 'SIGTERM', 'SIGHUP']) process.off(s, stop); }
}

// ---- caddy

/** `cmd`'s version, '' when it names none, null when it is not there. */
const versionOf = (cmd) => { const r = run(cmd, ['version'], { timeout: 10_000 }); return r.error ? null : /\d+\.\d+(\.\d+)?/.exec(r.stdout)?.[0] ?? ''; };
/** Whether version `v` is `oldest` or newer; one that cannot be read (a caddy somebody built) is taken at its word. */
export const newEnough = (v, oldest = CADDY.oldest) => { const [a, b] = [v, oldest].map((x) => x.split('.').map(Number)); return v === '' || a[0] > b[0] || (a[0] === b[0] && a[1] >= b[1]); };

/** The caddy this run uses: {path}, or {fetch, why}, or {stop}, in words. `builds` is where the shared builds are. */
export function caddyFor({ env = process.env, host = hostPlatform(), builds, pinned = CADDY }) {
  const named = env.CADDY, v = versionOf(named || 'caddy'), old = v !== null && !newEnough(v, pinned.oldest);
  if (v !== null && !old) return { path: named || 'caddy' };
  if (named) return { stop: `CADDY names ${v === null ? 'no program that runs' : `caddy ${v}, too old: ${pinned.oldest} or newer is needed`}; without CADDY the right one is found or fetched` };
  const dir = join(dirname(builds()), `caddy-${pinned.version}`), path = join(dir, 'caddy'), why = old ? `yours is ${v}, too old: ${pinned.oldest} or newer is needed; yours stays as it is` : 'there is none here';
  if (versionOf(path) !== null) return { path, why };
  const file = pinned.files[host];
  if (!file) return { stop: `caddy ${pinned.oldest} or newer is needed (${why}), and there is none to fetch for ${host}` };
  return { fetch: file, dir, path, why };
}

export async function fetchCaddy({ fetch: file, dir, path }, pinned = CADDY) {
  await scratch(dirname(dir), async (tmp) => {
    const bytes = await get(`${pinned.from}/${file.name}`, { name: 'caddy' }).catch((e) => { throw new Error(`caddy ${pinned.version} was not fetched: ${e.message}; one of your own on PATH, ${pinned.oldest} or newer, does too`); });
    if (sha('sha512', bytes) !== file.sha512) throw new Error(`${file.name} is not the file its release published, and is thrown away`);
    writeFileSync(join(tmp, 'caddy.tar.gz'), bytes);
    const tar = run('tar', ['-xzf', join(tmp, 'caddy.tar.gz'), '-C', tmp, 'caddy']);
    if (tar.status !== 0 || versionOf(join(tmp, 'caddy')) === null) throw new Error(`caddy ${pinned.version} does not start on this machine`);
    mkdirSync(dir, { recursive: true });
    renameSync(join(tmp, 'caddy'), path);
  });
}

// ---- what a run needs, in words

const onPath = (cmd, env) => (env.PATH ?? '').split(':').some((d) => d && existsSync(join(d, cmd)));
/** What a build cannot begin without, in words, or null. */
const noBuild = (env) => { const no = [['cargo', 'Rust (https://rustup.rs)'], ['cc', 'a C compiler']].filter(([c]) => !onPath(c, env)); return no.length ? `a build needs ${no.map(([, w]) => w).join(' and ')}, not found on PATH` : null; };

/** The engine this run uses: {given: what is built all the same}, {here}, {kit, root, key} or {build: why, again}. */
async function engineFor({ checkout, env, host, from }) {
  if (env.V2_BIN && env.V2_REPLICA_PKG) return { given: 'nothing of the engine: V2_BIN and V2_REPLICA_PKG name it' };
  if (env.CI) return { given: 'of the engine what this CI job has not built' };
  const trees = engineTrees(checkout), key = keyOf(trees), root = sharedRoot(checkout), again = existsSync(join(buildDirOf(checkout), 'engine-build.compiled'));
  if (complete(join(root, key))) return { here: true };
  const all = engineTrees(checkout, { whole: true });
  const head = run('git', ['rev-parse', 'HEAD:v2', 'HEAD:content'], { cwd: checkout }).stdout.trim().split('\n');
  if (head[0] !== all.v2 || head[1] !== all.content) {
    const own = ownAddons(checkout).map((name) => `:(exclude,literal)v2/addons/${name}`);
    const n = run('git', ['status', '--porcelain', '-uall', '--', 'v2', 'content', ...own], { cwd: checkout }).stdout.split('\n').filter(Boolean).length;
    if (n) return { build: `${n} ${n === 1 ? 'file' : 'files'} in v2/ or content/ changed since the last commit`, again };
  }
  try {
    const kit = await kitFor({ checkout, trees, all, host, from });
    return kit.why ? { build: kit.why, again } : { kit, root, key, again };
  } catch (e) { return { build: e.message, again }; }
}

/** What the run needs and has not: {engine, caddy, client, npm, stops}. Asks which kits there are and writes nothing. */
export async function look({ checkout = HERE, env = process.env, host = hostPlatform(), from = env.SOULS_KITS || KITS, page = false, client = true, pinned = CADDY } = {}) {
  const need = { host, caddy: caddyFor({ env, host, builds: () => sharedRoot(checkout), pinned }), stops: [] };
  if (need.caddy.stop) need.stops.push(need.caddy.stop);
  const packages = page && lacks(checkout);
  if (packages) need.stops.push(packages);
  need.engine = await engineFor({ checkout, env, host, from });
  if (need.engine.build && noBuild(env)) need.stops.push(noBuild(env));
  const pin = JSON.parse(readFileSync(join(checkout, 'v2/client/release.json'), 'utf8'));
  if (client && !existsSync(join(checkout, '.local/soul-releases', `soul-client-${pin.version}-${pin.sha256}.tar`))) need.client = pin;
  need.npm = !env.V2_WEB && !existsSync(join(checkout, 'v2/web/node_modules'));
  return need;
}

const COST = (again) => (again ? '2 to 8 minutes' : '4 to 14 minutes and about 3 GB of disk with Rust\'s own files');
/** The plan in lines. */
export function words({ host, engine, caddy, client, npm, stops }, pinned = CADDY) {
  const fetches = [
    engine.kit && `the engine's programs, kit ${engine.kit.version}, built from these same sources: ${MB(engine.kit.bytes)}${engine.kit.unpacked ? `, ${MB(engine.kit.unpacked)} unpacked` : ''}`,
    caddy.fetch && `caddy ${pinned.version}: ${MB(caddy.fetch.bytes)} (${caddy.why})`,
    client && `the Soul client ${client.version}: ${MB(client.bytes)}`,
    npm && 'the npm packages of v2/web: about 126 MB unpacked',
  ].filter(Boolean);
  return [
    `what this run needs on this machine (${host}):`,
    ...(fetches.length ? fetches.map((f) => `  fetches  ${f}`) : ['  fetches  nothing']),
    engine.build ? `  builds   the engine, ${COST(engine.again)}: ${engine.build}` : `  builds   ${engine.given ?? 'nothing of the engine'}`,
    ...(fetches.length ? ['  once: the next start has them'] : []),
    ...stops.map((s) => `  stops    ${s}`),
  ];
}

if (isMain(import.meta.url)) {
  const args = process.argv.slice(2), at = args.indexOf('--checkout'), checkout = at >= 0 ? resolve(args[at + 1]) : HERE, plan = args.includes('--plan');
  try {
    const need = await look({ checkout, page: args.includes('--page'), client: !args.includes('--no-client') }), { engine, caddy } = need;
    for (const line of words(need)) plan ? console.log(line) : say(line);
    if (plan) process.exitCode = need.stops.length ? 1 : 0;
    else if (need.stops.length) throw new Error('it stops here, before anything is fetched or built');
    else {
      if (caddy.fetch) { await fetchCaddy(caddy); say(`caddy ${CADDY.version} is here`); }
      if (engine.kit) {
        try { await fetchKit(engine.kit, engine); say(`the engine's programs are here (kit ${engine.kit.version})`); } catch (e) {
          if (noBuild(process.env)) throw new Error(`${e.message}; ${noBuild(process.env)}`);
          say(`the engine is built after all, ${COST(engine.again)}: ${e.message}`);
        }
      }
      console.log(`CADDY=${caddy.path}`);
    }
  } catch (e) { console.error(`run.sh: ${e.message}`); process.exitCode = 1; }
}
