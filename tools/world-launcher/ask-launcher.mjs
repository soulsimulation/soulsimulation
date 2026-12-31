// What the launcher's tests ask it with, and the worlds they give it.
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { request } from 'node:http';
import { join } from 'node:path';
import { Readable, duplexPair } from 'node:stream';
import { DatabaseSync } from 'node:sqlite';
import { slugFor, worldIdOf } from './registry.mjs';
import { addGodToken } from './worldops.mjs';

const BARE = new Set([204, 205, 304]);

/** Asks a launcher that listens on no port (opened with `listen: false`), over a pair of streams handed to it as the
 *  keeper hands it a connection (keeper.mjs). Takes what fetch takes, an address under `launcher.url` or a path, and
 *  answers a Response; a redirect is answered as it is, never followed. */
export const asker = (launcher) => (address, { method = 'GET', headers = {}, body, signal } = {}) => new Promise((yes, no) => {
  const url = new URL(address, launcher.url), [mine, its] = duplexPair();
  for (const s of [mine, its]) s.setTimeout = s.setNoDelay = s.setKeepAlive = () => s;
  its.remoteAddress = '127.0.0.1';
  request({ createConnection: () => mine, path: url.pathname + url.search, method, signal, headers: { host: url.host, accept: '*/*', connection: 'close', ...headers } }, (r) => {
    const given = new Headers();
    for (let i = 0; i < r.rawHeaders.length; i += 2) given.append(r.rawHeaders[i], r.rawHeaders[i + 1]);
    const bare = method === 'HEAD' || BARE.has(r.statusCode);
    if (bare) r.resume();
    yes(new Response(bare ? null : Readable.toWeb(r), { status: r.statusCode, headers: given }));
  }).on('error', no).end(body);
  launcher.accept(its);
});

/** A world in the launcher's list, as each one the old engine ran is there: a row and a
 *  folder, and no program. → its slug */
export function addWorld(launcher, name, more = {}) {
  const slug = more.slug ?? slugFor(name, launcher.registry.slugs());
  launcher.registry.add({ slug, name, template: 'empty', port: null, createdAt: Date.now(), ...more });
  mkdirSync(launcher.registry.worldDir(slug), { recursive: true });
  return slug;
}

/** The store of a world the old engine ran, as far as the launcher reads it: `owner` is its god, `token` their agent's god
 *  token. → the file */
export function godStore(launcher, slug, owner = null, token = null) {
  const file = join(launcher.registry.worldDir(slug), 'sim.db'), id = worldIdOf(launcher.registry.get(slug)), db = new DatabaseSync(file);
  db.exec('CREATE TABLE world_meta_v1 (world_id TEXT PRIMARY KEY, body TEXT); CREATE TABLE god_tokens_v1 (world_id TEXT NOT NULL, token_hash TEXT NOT NULL, label TEXT, created_at INTEGER NOT NULL, last_used INTEGER, PRIMARY KEY (world_id, token_hash))');
  db.prepare('INSERT INTO world_meta_v1 VALUES (?, ?)').run(id, JSON.stringify({ owner })); db.close();
  if (token) addGodToken(file, id, token, `${owner}'s agent`);
  return file;
}

/** The client a world serves its agents and its page, as a release writes the folder. → `dir` */
export function servedClient(dir) {
  mkdirSync(dir, { recursive: true });
  const file = (name, text) => { writeFileSync(join(dir, name), text); return { name, bytes: Buffer.byteLength(text), sha256: createHash('sha256').update(text).digest('hex') }; };
  const client = file('eden.mjs', 'test client'), skill = file('skill.md', 'test skill');
  writeFileSync(join(dir, 'soul-client.json'), JSON.stringify({ ...client, contract: 'souls-v2/1', version: '3.0.0', skill, files: [client, skill, file('replica.js', 'test module'), file('replica_bg.wasm', 'test wasm')] }));
  return dir;
}

/** What a launcher is opened with for `slugs`, worlds of its list that the new engine runs now: the binding and the
 *  routes file, in `dir` (`ids`: a world's id where it is not `<slug>-1`). (A launcher that already runs sees a binding written later within a second.) */
export function movedTo(dir, slugs, ids = {}) {
  const routesFile = join(dir, 'routes.json'), cutoverBindingFile = join(dir, 'binding.json'), clientDir = servedClient(join(dir, 'client'));
  writeFileSync(routesFile, JSON.stringify({ schema: 'souls/world-routes/1', worlds: Object.fromEntries(slugs.map((s) => [s, { canonical: true, stream: `/s/w/${s}/views/` }])) }));
  writeFileSync(cutoverBindingFile, JSON.stringify({ schema: 'souls/cutover-binding/2', worlds: slugs.map((s) => ({ oldWorldId: ids[s] ?? `${s}-1`, canonicalSlug: s, routesFile, clientDir })) }));
  return { cutoverBindingFile };
}

/** What a launcher is opened with where New world works: a binding and a routes file in `dir`, and a directory that makes
 *  each world at once and routes it, for a test person only (a dev sign-in, as the launcher hands it on). The directory has no port either: `mock` (node:test's, or a test's `t.mock`) answers
 *  the launcher's `fetch` of it, and hands every other fetch on. */
export function makingWorlds(mock, dir) {
  const routesFile = join(dir, 'routes.json'), cutoverBindingFile = join(dir, 'binding.json'), clientDir = servedClient(join(dir, 'client')), v2DirectoryUrl = 'http://directory.test';
  const rows = new Map(), real = globalThis.fetch;
  const route = (slug) => { const table = JSON.parse(readFileSync(routesFile, 'utf8')); table.worlds[slug] = { canonical: true, stream: `/s/w/${slug}/views/` }; writeFileSync(routesFile, JSON.stringify(table)); };
  writeFileSync(routesFile, JSON.stringify({ schema: 'souls/world-routes/1', worlds: {} }));
  writeFileSync(cutoverBindingFile, JSON.stringify({ oldWorldId: 'first-1', canonicalSlug: 'first', routesFile, clientDir }));
  mock.method(globalThis, 'fetch', async (at, asked = {}) => {
    if (!String(at).startsWith(`${v2DirectoryUrl}/`)) return real(at, asked);
    if (asked.method === 'POST') { if (!/^Bearer test:/.test(asked.headers.authorization)) return Response.json({ refused: 'token-invalid' }, { status: 401 }); const { name, label, template } = JSON.parse(asked.body); rows.set(name, { name, label, template, creator: 'person', made: 1, ready: true }); route(name); return Response.json({ world: rows.get(name), epoch: 1 }); }
    return Response.json({ worlds: [...rows.values()], templates: ['empty'] });
  });
  return { cutoverBindingFile, v2DirectoryUrl, v2CreatePollMs: 20 };
}

/** People who sign in with Clerk, as a host has it: `auth` is what their launcher is opened with (its data in `dir`/data), `as(person)` the header of one who signed in, `idOf(person)` their account. */
export async function clerkPeople(dir, publicOrigin = 'http://127.0.0.1:4980') {
  const { clerkKeys, ISSUER, PUBLISHABLE_KEY } = await import('../lib/clerk-fixture.ts'), { verifiedCreator } = await import('./creator-auth.mjs');
  const keys = await clerkKeys(publicOrigin), jwks = join(dir, 'jwks.json'), envFile = join(dir, 'fixture.env');
  mkdirSync(dir, { recursive: true });
  writeFileSync(jwks, JSON.stringify({ keys: [keys.jwk] }));
  writeFileSync(envFile, [`CLERK_PUBLISHABLE_KEY=${PUBLISHABLE_KEY}`, `CLERK_ISSUER_URL=${ISSUER}`, `CLERK_AUTHORIZED_PARTIES=${publicOrigin}`, `SIM_TEST_JWKS_FILE=${jwks}`, `NODE_OPTIONS=--import=${new URL('../lib/clerk-jwks-preload.mjs', import.meta.url).pathname}`, ''].join('\n'));
  const as = async (person) => ({ authorization: `Bearer ${await keys.sign(`user_${person}`)}` });
  const idOf = async (person) => verifiedCreator((await as(person)).authorization, { envFile, registryPath: join(dir, 'data', 'accounts.sqlite') }, publicOrigin, new URL('../..', import.meta.url).pathname);
  return { auth: { authEnvFile: envFile, publicOrigin, dataDir: join(dir, 'data') }, as, idOf };
}
