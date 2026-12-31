// node --test tools/world-launcher/old-engine-refusal.test.mjs
// #6380, #6563: the launcher runs no world. A registry world no route sends to the new engine has its page and the web
// build's files, and answers 503 world.old-engine for everything else.
// #6403: the operator routes that made old-engine worlds, or reached a Soul or a god's pairing in one, answer 410
// world.old-engine; a New world with the directory unbound answers 503 world.old-engine. None of them makes anything.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { asker } from './ask-launcher.mjs';
import { openLauncher } from './launcher.mjs';

const openWith = async (worlds) => {
  const dir = mkdtempSync(join(tmpdir(), 'old-engine-')), data = join(dir, 'data'), webDir = join(dir, 'web');
  mkdirSync(data, { recursive: true }); mkdirSync(join(webDir, 'assets'), { recursive: true });
  writeFileSync(join(webDir, 'index.html'), '<!doctype html><html><head><title>Souls</title><link rel="canonical" href="https://x/"></head><body></body></html>'); writeFileSync(join(webDir, 'assets', 'a.js'), 'console.log(1)');
  writeFileSync(join(data, 'worlds.json'), JSON.stringify({ schema: 'world-launcher-registry/1', legacyBases: [], worlds }));
  const L = await openLauncher({ listen: false, dataDir: data, webDir, devAuth: true, publicOrigin: 'http://sim.test', log: () => {} });
  return { L, ask: asker(L), data, done: async () => { await L.close(); rmSync(dir, { recursive: true, force: true }); } };
};
const OLD = { slug: 'old', name: 'Old', template: 'empty', createdAt: 1 };
const FORK = { slug: 'mars', name: 'Mars', template: 'fork', fork: { of: 'mars', descriptor: '/nonexistent/mars.json', accounts: '/nonexistent/accounts.sqlite' }, createdAt: 1 };
const post = (body) => ({ method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) });

test('the launcher: a registry world, a fork too, answers 503 world.old-engine, a held listen as soon as any other call', async () => {
  const { ask, done } = await openWith([OLD, FORK]);
  try {
    for (const slug of ['old', 'mars']) for (const path of ['/v1/config', '/healthz', '/v1/edge/inbox/listen?timeoutMs=20000', '/v1/edge/live']) {
      const t0 = Date.now(), r = await ask(`/w/${slug}${path}`, { headers: { authorization: 'Bearer sim_s_a_secret' } });
      assert.equal(r.status, 503, slug + path);
      assert.equal((await r.json()).code, 'world.old-engine', slug + path);
      assert.equal(r.headers.get('retry-after'), '3');
      assert.match(r.headers.get('server-timing'), /^launcher;dur=\d+\.\d;desc=answered$/, 'the launcher says it answered itself (#1750)');
      assert.ok(Date.now() - t0 < 4000, slug + path);
    }
  } finally { await done(); }
});

test('its page and the web build\'s files are served without it, to a crawler too, who is sent away from everything else for an hour (#2304)', async () => {
  const { ask, done } = await openWith([OLD]);
  try {
    for (const ua of ['Mozilla/5.0', 'Mozilla/5.0 (compatible; Googlebot/2.1)']) {
      const page = await ask('/w/old/', { headers: { 'user-agent': ua, accept: 'text/html' } });
      assert.equal(page.status, 200, ua); assert.match(await page.text(), /<title>Old/, 'under its own name');
      const file = await ask('/w/old/assets/a.js', { headers: { 'user-agent': ua } });
      assert.equal(file.status, 200, ua); assert.match(file.headers.get('cache-control'), /immutable/);
    }
    const r = await ask('/w/old/v1/config', { headers: { 'user-agent': 'Googlebot/2.1' } });
    assert.deepEqual([r.status, (await r.json()).code, r.headers.get('retry-after')], [503, 'world.unloaded', '3600']);
  } finally { await done(); }
});

test('#6403: the operator commands that made or reached a world of the old engine answer 410 world.old-engine and change nothing', async () => {
  const { L, ask, data, done } = await openWith([FORK]);
  try {
    for (const [op, body] of [['create-world', { name: 'X', template: 'empty', owner: 'dev:gene' }], ['register-fork', { slug: 'eden', descriptor: '/nonexistent/eden.json' }], ['remove-fork', { slug: 'mars' }],
      ['soul-pending', { slug: 'mars' }], ['soul-approve', { slug: 'mars', approvalId: 'ap_1', name: 'TestOne' }], ['god-approve', { slug: 'mars', code: 'ABCD-EFGH' }]]) {
      const r = await ask(`/__sim/op/${op}`, post(body));
      assert.equal(r.status, 410, op);
      assert.equal((await r.json()).code, 'world.old-engine', op);
      const far = await ask(`/__sim/op/${op}`, { ...post(body), headers: { 'content-type': 'application/json', 'x-forwarded-for': '1.2.3.4' } });
      assert.deepEqual([far.status, (await far.json()).code], [403, 'local-only'], `${op} through a reverse proxy`);
    }
    assert.deepEqual(L.registry.worlds.map((w) => w.slug), ['mars'], 'nothing registered, nothing removed');
    assert.ok(!existsSync(join(data, 'worlds')) || readdirSync(join(data, 'worlds')).length === 0, 'no world directory made');
  } finally { await done(); }
});

test('#6403: a New world with the directory unbound answers 503 world.old-engine and makes nothing', async () => {
  const { L, ask, data, done } = await openWith([]);
  try {
    const r = await ask('/__sim/worlds', post({ name: 'Fresh', template: 'empty' }));
    assert.equal(r.status, 503);
    assert.equal((await r.json()).code, 'world.old-engine');
    assert.equal(L.registry.worlds.length, 0, 'no world registered');
    assert.ok(!existsSync(join(data, 'worlds')) || readdirSync(join(data, 'worlds')).length === 0, 'no world directory made');
  } finally { await done(); }
});
