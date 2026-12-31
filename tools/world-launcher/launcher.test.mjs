// node --test tools/world-launcher/launcher.test.mjs
// The launcher's own rows ask it on no port (ask-launcher.mjs). The rows of the idle pool, which starts a program for
// each world, use fake world processes (fake-world.mjs) on one block of 25 ports from LAUNCHER_TEST_PORT_BASE (default: a free
// block): base+0..19 (proxy base+19, children base+11..18; the smaller launchers below take base+0..10), the flood
// launcher base+20..21 and the Eyes launcher base+22..24. Set the base to run beside other local processes.
import { test, before, after, mock } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { addWorld, asker, makingWorlds } from './ask-launcher.mjs';
import { openLauncher } from './launcher.mjs';
import { slugFor, listTemplates } from './registry.mjs';
import { productionSettings, decorateCommand, shadowsExisting } from './production.mjs';

const dir = mkdtempSync(join(tmpdir(), 'launcher-test-'));
const templatesDir = join(dir, 'templates'); mkdirSync(templatesDir);
writeFileSync(join(templatesDir, 'hello-hamlet.json'), JSON.stringify({ schema: 'genesis/1', name: 'Hello hamlet', description: 'a hamlet', batches: [{ ops: [{ op: 'place' }] }] }));
writeFileSync(join(templatesDir, 'island.json'), JSON.stringify({ schema: 'genesis/1', name: 'Island', description: 'sea all round', batches: [] }));
writeFileSync(join(templatesDir, 'broken.json'), '{ not json');
writeFileSync(join(templatesDir, 'retired.json'), JSON.stringify({ schema: 'genesis/1', hidden: true, name: 'Retired', description: 'gone from the dialog', batches: [] }));
const webDir = join(dir, 'web'); mkdirSync(join(webDir, 'assets'), { recursive: true });
writeFileSync(join(webDir, 'index.html'), '<!doctype html><title>Sim</title>');
writeFileSync(join(webDir, 'assets', 'a.js'), 'console.log(1)');
// the site as a host has it: no program of its own for a world, New world works (ADA signs in)
const ADA = { authorization: 'Bearer dev:ada', 'content-type': 'application/json' };
let S;
const site = () => openLauncher({ listen: false, dataDir: join(dir, 'site'), webDir, templatesDir, eager: 0, log: () => {}, ...making });
const making = makingWorlds(mock, dir);
const ask = (p, o) => asker(S)(p, o);
const askNew = (body) => ask('/__sim/worlds', { method: 'POST', headers: ADA, body: JSON.stringify(body) });
before(async () => { S = await site(); });
after(async () => { await S?.close(); });

test('slugs are url-safe, unique and avoid reserved names', () => {
  assert.equal(slugFor("Gene's Valley"), 'genes-valley');
  assert.equal(slugFor('Gene’s  Valley!!'), 'genes-valley');
  assert.equal(slugFor('Café Ñandú'), 'cafe-nandu');
  assert.equal(slugFor('42 Towers'), 'world-42-towers');
  assert.equal(slugFor('Mars'), 'my-mars');
  // nothing may land under a world the existing release serves, even by a /w/<key>* glob
  assert.equal(slugFor('Eden Garden'), 'my-eden-garden');
  assert.equal(slugFor('Marshmallow Hills'), 'my-marshmallow-hills');
  assert.equal(slugFor('Little Martians'), 'little-martians');
  assert.equal(slugFor('littlemartians'), 'my-littlemartians');
  assert.equal(slugFor('Toy'), 'my-toy');
  assert.equal(slugFor('mars', new Set(['my-mars'])), 'my-mars-2');
  assert.equal(slugFor('☃'), 'world');
  assert.equal(slugFor('a', new Set(['a', 'a-2'])), 'a-3');
  assert.match(slugFor('x'.repeat(80)), /^[a-z][a-z0-9-]{0,31}$/);
});
test('templates: empty first, hello hamlet next, broken files skipped', () => {
  const t = listTemplates(templatesDir).map((x) => x.id);
  assert.deepEqual(t, ['empty', 'hello-hamlet', 'island']);
  assert.deepEqual(listTemplates(templatesDir, { all: true }).map((x) => x.id), ['empty', 'hello-hamlet', 'island', 'retired'], 'a hidden template is still found for worlds made from it');
});
test('homepage and assets come from the web build', async () => {
  const r = await ask('/'); assert.equal(r.status, 200); assert.match(await r.text(), /<title>Sim/);
  for (const path of ['/old', '/old/']) for(const method of ['GET','HEAD']) {
    const old = await ask(path+'?source=bookmark', {method});
    assert.equal(old.status,308);assert.equal(old.headers.get('location'),'/?source=bookmark#');
    assert.equal(old.headers.get('cache-control'),'no-store');assert.equal(await old.text(),'','redirect never serves legacy markup');
  }
  assert.equal((await ask('/old-world')).status,404,'similar unknown paths do not redirect');
  assert.equal((await ask('/old',{method:'POST'})).status,404,'no legacy mutation endpoint is introduced');
  assert.equal((await ask('/assets/a.js')).status, 200);
  assert.equal((await ask('/assets/%2e%2e/%2e%2e/etc/passwd')).status, 404);
});
test('the public world list carries the CDN header without a token, not with one', async () => {
  assert.equal((await ask('/__sim/worlds.json')).headers.get('cloudflare-cdn-cache-control'), 'max-age=5, stale-while-revalidate=30');
  assert.equal((await ask('/__sim/worlds.json', { headers: ADA })).headers.get('cloudflare-cdn-cache-control'), null);
});

test('a world in the list: its address, its name and its template\'s', async () => {
  assert.equal(addWorld(S, 'Gene’s Valley', { template: 'hello-hamlet', entities: 3, timeZone: 'Asia/Tokyo' }), 'genes-valley');
  const list = await (await ask('/__sim/worlds.json')).json();
  assert.equal(list.contract, 'local-worlds/1'); assert.equal(list.launcher, 'world-launcher/1');
  const w = list.worlds.find((x) => x.slug === 'genes-valley');
  assert.equal(w.basePath, '/w/genes-valley'); assert.equal(w.name, 'Gene’s Valley'); assert.equal(w.templateName, 'Hello hamlet');
  assert.equal(w.entities, 3); assert.equal(w.god, false); assert.equal(w.timeZone, 'Asia/Tokyo');
  const again = await (await askNew({ name: "Gene's valley", template: 'empty' })).json();
  assert.equal(again.slug, 'genes-valley-2');
});
test('bad requests are refused with reasons', async () => {
  assert.equal((await askNew({ name: '' })).status, 400);
  assert.equal((await ask('/__sim/worlds', { method: 'POST', headers: ADA, body: '{' })).status, 400);
  assert.equal((await ask('/w/nobody/healthz')).status, 404);
  const html = await ask('/w/nobody/', { headers: { accept: 'text/html' } }); assert.equal(html.status, 404); assert.match(await html.text(), /No world called/);
  const r = await ask('/w/genes-valley?dev=1'); assert.equal(r.status, 308); assert.equal(r.headers.get('location'), '/w/genes-valley/?dev=1');
});
test('the list of worlds survives a launcher restart', async () => {
  const slugs = async () => (await (await ask('/__sim/worlds.json')).json()).worlds.map((w) => w.slug).sort();
  const before = await slugs(); assert.deepEqual(before, ['genes-valley', 'genes-valley-2']);
  await S.close(); S = await site();
  assert.deepEqual(await slugs(), before);
});


test('a flood refusal (P2) is held about a second and says to slow down', async () => {
  const F = await openLauncher({ listen: false, dataDir: join(dir, 'flood'), webDir, templatesDir, eager: 0, log: () => {}, floodLimits: { godTokenPerS: 0.001, godTokenBurst: 1 } });
  const slug = addWorld(F, 'Calm'), edits = () => asker(F)(`/w/${slug}/v1/god/edits?limit=1`, { headers: { authorization: 'Bearer god_ok' } });
  try {
    assert.equal((await edits()).status, 503, 'the first request is within the burst: the world\'s own answer, which no program runs');
    const t0 = Date.now(), r = await edits();
    assert.equal(r.status, 429); assert.ok(r.headers.get('retry-after')); assert.ok(Date.now() - t0 >= 900, 'held about a second');
    assert.match((await r.json()).message, /slow down/);
  } finally { await F.close(); }
});

// ---------- production mode (lane P3)
test('production settings refuse unsafe combinations', () => {
  const ok = { range: [1, 4] };
  assert.throws(() => productionSettings({ ...ok, devAuth: true, publicOrigin: 'https://sim.eden.art' }, 'http://127.0.0.1:1'), /dev auth on a public https origin/);
  assert.throws(() => productionSettings({ ...ok, devAuth: false }, 'http://127.0.0.1:1'), /--auth-env file is required/);
  assert.throws(() => productionSettings({ ...ok, authEnvFile: 'relative.env' }, 'http://127.0.0.1:1'), /absolute path/);
  assert.throws(() => productionSettings({ ...ok, maxRunning: 5 }, 'http://127.0.0.1:1'), /exceeds the 4 child ports/);
  assert.throws(() => productionSettings({ ...ok, publicOrigin: 'https://sim.eden.art/w' }, 'x'), /scheme:\/\/host/);
  const local = productionSettings(ok, 'http://127.0.0.1:1');
  assert.equal(local.devAuth, true); assert.equal(local.publicOrigin, 'http://127.0.0.1:1'); assert.equal(local.maxRunning, 4); assert.equal(local.maxWorlds, 200);
  assert.ok(shadowsExisting('mars') && shadowsExisting('eden-2') && shadowsExisting('toyland') && !shadowsExisting('my-mars') && !shadowsExisting('little-martians'));
});
test('children get edge minds, no model keys, the public origin; the auth file stays a path', () => {
  const envFile = join(dir, 'auth.env'); writeFileSync(envFile, 'FAKE_FROM_FILE=1\n');
  const s = productionSettings({ range: [1, 4], authEnvFile: envFile, publicOrigin: 'https://sim.eden.art', worldHeapMb: 768 }, 'http://127.0.0.1:1');
  assert.equal(s.devAuth, false);
  const c = decorateCommand({ cmd: 'node', args: ['world.mjs'], env: { DEV_AUTH: '1', MIND_DRIVER: 'central', ANTHROPIC_API_KEY: 'x', BRAIN_MODE: 'live' } }, s);
  assert.deepEqual(c.args, ['world.mjs'], 'decorate leaves args alone');
  assert.equal(c.env.MIND_DRIVER, 'edge'); assert.equal(c.env.DEV_AUTH, '0'); assert.equal(c.env.ANTHROPIC_API_KEY, ''); assert.equal(c.env.BRAIN_MODE, 'fake');
  assert.equal(c.env.PUBLIC_URL, 'https://sim.eden.art'); assert.equal(c.env.NODE_OPTIONS, '--max-old-space-size=768');
  assert.ok(!JSON.stringify(c).includes('FAKE_FROM_FILE'), 'the launcher never reads the file');
});
test('under --base /worlds: one prefix for page, assets, API and worlds; limits and health', async (t) => {
  const d = join(dir, 'based'), B = '/worlds'; mkdirSync(d);
  const L4 = await openLauncher({ listen: false, dataDir: join(d, 'data'), webDir, templatesDir, eager: 0, log: () => {}, base: B,
    publicOrigin: 'http://sim-worlds.localhost:4980', devAuth: true, worldHeapMb: 512, maxWorlds: 3, maxRunning: 2, idleMs: 60_000, createLimit: 3, ...makingWorlds(t.mock, d) });
  const go = asker(L4);
  try {
    const h = await (await go(`${B}/__sim/healthz`)).json();
    assert.equal(h.ok, true); assert.equal(h.auth, 'dev'); assert.equal(h.maxWorlds, 3); assert.equal(h.maxRunning, 2); assert.equal(typeof h.memAvailableMb, 'number');
    assert.equal((await (await go(`${B}/__sim/healthz`, { headers: { 'x-forwarded-for': '1.2.3.4' } })).json()).memAvailableMb, undefined);
    assert.equal((await go(B)).headers.get('location'), `${B}/`);
    assert.match(await (await go(`${B}/`)).text(), /<title>Sim/);
    assert.equal(await (await go(`${B}/assets/a.js`)).text(), 'console.log(1)');
    const a = await go(`${B}/__sim/worlds`, { method: 'POST', headers: ADA, body: JSON.stringify({ name: 'Mars', template: 'empty' }) }); assert.equal(a.status, 201);
    const { slug, url } = await a.json(); assert.ok(url.startsWith(`${B}/w/${slug}/`), url);
    const list = await (await go(`${B}/__sim/worlds.json`)).json();
    assert.equal(list.worlds[0].basePath, `${B}/w/${slug}`); assert.equal(list.limits.maxRunning, 2);
    // the other release's root paths are not ours: no launcher API, no worlds, no writes outside the base
    assert.equal((await go('/__sim/worlds', { method: 'POST', headers: ADA, body: '{"name":"x"}' })).status, 404);
    assert.equal((await go(`/w/${slug}/env`)).status, 404, 'a GET outside the base only reaches public static files');
    // diagnostics only for direct local requests, not through the reverse proxy
    assert.equal((await go(`${B}/__sim/launcher`, { headers: { 'x-forwarded-for': '1.2.3.4' } })).status, 404);
    assert.equal((await (await go(`${B}/__sim/launcher`)).json()).maxRunning, 2);
  } finally { await L4.close(); }
  assert.throws(() => productionSettings({ range: [1, 2], base: '/assets' }, 'http://x'), /belongs to the existing release/);
  assert.throws(() => productionSettings({ range: [1, 2], base: '/a/b' }, 'http://x'), /one path segment/);
});
test('the creation limit: one visitor makes so many worlds, then waits; another visitor still makes one', async (t) => {
  const d = join(dir, 'cap'); mkdirSync(d);
  const C = await openLauncher({ listen: false, dataDir: join(d, 'data'), webDir, templatesDir, eager: 0, log: () => {}, createLimit: 2, ...makingWorlds(t.mock, d) });
  const make = (name, ip = '9.9.9.9') => asker(C)('/__sim/worlds', { method: 'POST', headers: { ...ADA, 'x-forwarded-for': ip }, body: JSON.stringify({ name, template: 'empty' }) });
  try {
    for (const name of ['One', 'Two']) assert.equal((await make(name)).status, 201);
    const four = await make('Four'); assert.equal(four.status, 429); assert.equal((await four.json()).code, 'slow-down');
    assert.equal((await make('Four', '8.8.8.8')).status, 201);
  } finally { await C.close(); }
});
