// node --test tools/world-launcher/listing.test.mjs — the public world list (listing.mjs; QA2 F4), on no port.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, writeFileSync } from 'node:fs';
import { isUnlisted, publicWorlds } from './listing.mjs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { addWorld, asker, godStore } from './ask-launcher.mjs';
import { openLauncher } from './launcher.mjs';

const dir = mkdtempSync(join(tmpdir(), 'launcher-listing-test-'));
const templatesDir = join(dir, 'templates'); mkdirSync(templatesDir);
writeFileSync(join(templatesDir, 'plain.json'), JSON.stringify({ schema: 'genesis/1', name: 'Plain', description: 'x', batches: [] }));
writeFileSync(join(templatesDir, 'hidden-proof.json'), JSON.stringify({ schema: 'genesis/1', hidden: true, name: 'Hidden proof', batches: [] }));
const webDir = join(dir, 'web'); mkdirSync(webDir); writeFileSync(join(webDir, 'index.html'), '<!doctype html>');
let L, api;
before(async () => { L = await openLauncher({ listen: false, dataDir: join(dir, 'data'), webDir, templatesDir, eager: 0, log: () => {} }); api = asker(L); });
after(async () => { await L?.close(); });
const post = (p, body, headers = {}) => api(p, { method: 'POST', headers: { 'content-type': 'application/json', ...headers }, body: JSON.stringify(body) });
const list = async () => (await (await api('/__sim/worlds.json')).json()).worlds;

test('listing order and defaults on the live roster of 2026-10-21: bench worlds hidden, flagships first, then Souls, then newest', () => {
  const live = [['bench-eden', 'Bench Eden (scratch)', 5, 0], ['bench-hamlet', 'Bench hamlet (scratch)', 4, 1], ['eden-2026', 'Eden 2026', 3, 0], ['godmode-lab', 'Godmode Lab', 2, 0],
    ['my-mars-college-2026-3', 'Mars College 2026', 1, 0], ['little-martians-arium', 'Little Martians (Arium)', 0, 2]].map(([slug, name, createdAt, souls]) => ({ slug, name, createdAt, souls }));
  assert.deepEqual(publicWorlds(live).map((w) => w.slug), ['eden-2026', 'my-mars-college-2026-3', 'little-martians-arium', 'godmode-lab']);
  assert.equal(isUnlisted({ slug: 'bench-hamlet', name: 'Bench hamlet (scratch)', unlisted: false }), false, 'an explicit flag wins');
  assert.equal(isUnlisted({ slug: 'garden', name: 'Garden', unlisted: true }), true);
  assert.equal(isUnlisted({ slug: 'garden', name: 'Garden' }), false);
  // first day, 25 Nov: a local stack's `dev` world and test worlds are never on the public list unless someone lists them
  for (const slug of ['dev', 'dev-2', 'test', 'test-rack-bay']) assert.equal(isUnlisted({ slug, name: slug }), true, slug);
  for (const slug of ['devon', 'testament', 'my-dev']) assert.equal(isUnlisted({ slug, name: slug }), false, slug);
  assert.equal(isUnlisted({ slug: 'dev', name: 'dev', unlisted: false }), false, 'an explicit flag wins');
});

test('unlisted worlds (QA2 F4): bench slugs and "(scratch)" names stay off the public list but answer at their URL; owner or operator flips it; flagships lead', async () => {
  for (const [name, slug, createdAt] of [['Bench Eden (copy)', 'bench-eden', 1], ['Scratch pad (scratch)', undefined, 2], ['Eden 2026', 'eden-2026', 3], ['Later', undefined, 4]])
    godStore(L, addWorld(L, name, { template: 'plain', createdAt, ...(slug ? { slug } : {}) }), 'dev:gene', `god_gene_${createdAt}`);
  let slugs = (await list()).map((x) => x.slug);
  assert.ok(!slugs.includes('bench-eden') && !slugs.includes('scratch-pad-scratch'), 'bench and scratch worlds are unlisted');
  assert.equal(slugs[0], 'eden-2026', 'a featured world leads even when newer worlds exist');
  assert.ok(slugs.indexOf('later') > 0);
  // still an address, and the world page learns it is unlisted
  assert.equal((await (await api('/__sim/worlds/bench-eden')).json()).world.unlisted, true);
  // operator only from this machine; validated
  assert.equal((await post('/__sim/op/set-unlisted', { slug: 'later', unlisted: true }, { 'x-forwarded-for': '1.2.3.4' })).status, 403);
  assert.equal((await post('/__sim/op/set-unlisted', { slug: 'later', unlisted: 'yes' })).status, 400);
  assert.equal((await post('/__sim/op/set-unlisted', { slug: 'nope', unlisted: true })).status, 404);
  assert.equal((await post('/__sim/op/set-unlisted', { slug: 'later', unlisted: true })).status, 200);
  assert.ok(!(await list()).some((x) => x.slug === 'later'));
  // an explicit false lists a bench world again
  assert.equal((await post('/__sim/op/set-unlisted', { slug: 'bench-eden', unlisted: false })).status, 200);
  assert.ok((await list()).some((x) => x.slug === 'bench-eden'));
  // the owner's agent may flip it; strangers may not
  assert.equal((await post('/__sim/worlds/later/unlisted', { unlisted: false })).status, 403);
  assert.equal((await post('/__sim/worlds/later/unlisted', { unlisted: false }, { authorization: 'Bearer god_gene_3' })).status, 403, 'another world\'s god');
  assert.equal((await post('/__sim/worlds/later/unlisted', { unlisted: false }, { authorization: 'Bearer dev:mallory' })).status, 403);
  let r = await post('/__sim/worlds/later/unlisted', { unlisted: false }, { authorization: 'Bearer god_gene_4' });
  assert.equal(r.status, 200); assert.deepEqual(await r.json(), { ok: true, slug: 'later', unlisted: false });
  assert.ok((await list()).some((x) => x.slug === 'later'));
  assert.equal((await api('/__sim/worlds/later/unlisted')).status, 405);
});

test('hidden templates stay out of public catalogs', async () => {
  for (const path of ['/__sim/templates.json', '/__sim/worlds.json']) {
    const body = await (await api(path)).json();
    assert.ok(body.templates.some(t => t.id === 'plain') && !body.templates.some(t => t.id === 'hidden-proof'), path);
  }
});
