#!/usr/bin/env node
// The drawn page of a throwaway copy (`run.sh --copy <...> --page`, #9856): `apps/web`, what soul.game draws, built from
// the same checkout as the copy's engine. The page takes each kind's look from its own build, not from the world, so a
// page built elsewhere would draw a changed kind as it was.
//
//   node copy-page.mjs build <folder>           builds apps/web/dist, or says it is unchanged since the last build here;
//                                               the copy in <folder> takes it at once and keeps it: a later copy of this
//                                               checkout builds its own
//   node copy-page.mjs bind <folder> <client>   writes what the page's launcher reads for the copy in <folder>, whose
//                                               `routes.json` is there; <client> is the client the copy serves
//
// Everything the page is built from is this checkout: its files as git lists them, with the bytes on the disk of those
// that differ from what git holds. The engine's own source is left out, for the page has none of it.
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { isMain } from '../../../tools/lib/is-main.mjs';

const REPO = resolve(fileURLToPath(new URL('../../../', import.meta.url)));
/** The media the page draws with: its own, the world library's models and the people's bodies (tools/assets/README.md). */
export const MEDIA = ['apps/web/src/**', 'worlds/core-assets/**', 'apps/web/public-assets/**'];
const sha = (bytes) => createHash('sha256').update(bytes).digest('hex');

/** One hash of what the page of `repo` is built from, or null where git cannot say. */
export function keyOf(repo = REPO) {
  const git = (...args) => { const r = spawnSync('git', ['-C', repo, ...args, '--', '.', ':!v2/crates'], { encoding: 'utf8', maxBuffer: 1 << 28 }); if (r.status !== 0) throw Error(r.stderr); return r.stdout; };
  try {
    const changed = [...git('diff', '--name-only', '-z').split('\0'), ...git('ls-files', '--others', '--exclude-standard', '-z').split('\0')].filter(Boolean).sort();
    return sha([git('ls-files', '-s', '-z'), ...changed.map((f) => { try { return `${f}\0${sha(readFileSync(join(repo, f)))}`; } catch { return `${f}\0gone`; } })].join('\n'));
  } catch { return null; }
}
const page = (repo) => { try { return sha(readFileSync(join(repo, 'apps/web/dist/index.html'))); } catch { return null; } };
const kept = (repo) => join(repo, 'apps/web/node_modules/.copy-page.json');

/** Whether apps/web/dist is still the page the last `record` was made after, and nothing it is built from has changed. */
export function fresh(repo = REPO) {
  try { const was = JSON.parse(readFileSync(kept(repo), 'utf8')), key = keyOf(repo); return !!key && was.key === key && was.page === page(repo) && !!was.page; } catch { return false; }
}
/** Notes the page just built. `key` is what it was built from, taken before the build: a file saved during it is a change. */
export const record = (repo = REPO, key = keyOf(repo)) => writeFileSync(kept(repo), JSON.stringify({ key, page: page(repo) }));

/** Runs node with nothing of the shell's settings: `vite.config.ts` reads some, a release's among them. */
function node(cwd, ...args) {
  const env = Object.fromEntries(['PATH', 'HOME', 'TMPDIR'].filter((k) => process.env[k]).map((k) => [k, process.env[k]]));
  return spawnSync(process.execPath, args, { cwd, env, encoding: 'utf8', maxBuffer: 1 << 28 });
}
const has = (repo, only) => node(repo, 'tools/assets/pull.mjs', '--check', '--quiet', '--only', only.join(',')).status === 0;

/** What the page of `repo` cannot be built without and a person installs, all of it, in words, or null (ready.mjs asks too). */
export function lacks(repo = REPO) {
  const no = [
    !existsSync(join(repo, 'apps/web/node_modules/vite')) && 'this checkout\'s packages (about 600 MB): `pnpm install --frozen-lockfile`',
    !has(repo, MEDIA.slice(0, 1)) && 'the page\'s own pictures (270 MB with the models, a public download, no account): `pnpm assets:pull`',
  ].filter(Boolean);
  return no.length ? `the drawn page needs ${no.join('; and ')}; in ${repo}` : null;
}

function build() {
  const no = lacks();
  if (no) throw Error(no);
  if (!has(REPO, MEDIA)) console.error(`run.sh: some models are not in this checkout: people may be missing and things drawn as plain boxes, until \`pnpm assets:pull\` in ${REPO} brings them (a public download, no account)`);
  if (fresh()) return console.error('run.sh: the drawn page is unchanged since its last build here: reused');
  const t0 = Date.now(), key = keyOf();
  // What `pnpm build` runs for apps/web: its `prebuild` and `build`.
  for (const [cwd, ...args] of [[REPO, 'tools/entry/draws.mjs'], [join(REPO, 'apps/web'), 'node_modules/vite/bin/vite.js', 'build', '--logLevel', 'warn']]) {
    const r = node(cwd, ...args);
    if (r.status !== 0) throw Error(`the drawn page did not build:\n${`${r.stdout}${r.stderr}`.trim().slice(-2000)}`);
  }
  record(REPO, key);
  console.error(`run.sh: the drawn page is built from this checkout (${((Date.now() - t0) / 1000).toFixed(0)} s)`);
}

/** What the launcher reads for a world made on the new engine: a binding (tools/world-launcher/v2-switch.mjs writes it, as
 *  on soul.game) whose routes file holds the world. A binding is of an old world's page, which a copy has none of, so it
 *  is of a second name for the same routes, `unlisted`, under which nothing is served. */
export function bind(dir, client) {
  const file = join(dir, 'routes.json'), routes = JSON.parse(readFileSync(file, 'utf8')), own = Object.values(routes.worlds)[0];
  routes.worlds.unlisted = { ...own, canonical: false };
  writeFileSync(file, JSON.stringify(routes));
  mkdirSync(join(dir, 'page/templates'), { recursive: true });
  const r = spawnSync(process.execPath, [join(REPO, 'tools/world-launcher/v2-switch.mjs'), '--binding', join(dir, 'page/binding.json'), '--slug', 'unlisted', '--stream', own.stream,
    '--routes', file, '--client', client, '--static', join(dir, 'page/static'), '--no-unit'], { cwd: REPO, env: { PATH: process.env.PATH, HOME: dir }, encoding: 'utf8' });
  if (r.status !== 0) throw Error(`the page's binding was refused: ${`${r.stdout}${r.stderr}`.trim().slice(-600)}`);
}

if (isMain(import.meta.url)) {
  const [what, dir, client] = process.argv.slice(2);
  try {
    if (what === 'build' && dir) { build(); cpSync(join(REPO, 'apps/web/dist'), join(dir, 'page/web'), { recursive: true }); }
    else if (what === 'bind' && client) bind(resolve(dir), resolve(client));
    else throw Error('usage: copy-page.mjs build <folder> | bind <folder> <client>');
  } catch (e) { console.error(`run.sh: ${e.message}`); process.exitCode = 1; }
}
