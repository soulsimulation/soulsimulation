// node --test tools/world-launcher/site-switches.test.mjs
// #2540 A1/A2: the operator's site switches (op.mjs set-site). Uploads off refuses POST to the four upload routes with
// 503 site.uploads-paused and nothing else; creation off refuses POST /__sim/worlds with 503 site.creation-paused and
// nothing else; acts, viewing and asset reads pass; each change is an audit row and survives a launcher restart.
// A temp data dir, a stand-in directory, no ports.
import { test, after, mock } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { addWorld, asker, makingWorlds } from './ask-launcher.mjs';
import { openLauncher } from './launcher.mjs';

const dir = mkdtempSync(join(tmpdir(), 'site-switches-')), making = makingWorlds(mock, dir);
const open = () => openLauncher({ listen: false, dataDir: join(dir, 'data'), eager: 0, log: () => {}, ...making });
let L = await open();
const base = L.url, fetch = (...a) => asker(L)(...a), maker = { authorization: 'Bearer dev:ada' };
after(async () => { await L?.close(); rmSync(dir, { recursive: true, force: true }); });
const post = (p, body, headers = {}) => fetch(`${base}${p}`, { method: 'POST', headers: { 'content-type': 'application/json', ...headers }, body: typeof body === 'string' || body instanceof Uint8Array ? body : JSON.stringify(body ?? {}) });
const setSite = async (b) => { const r = await post('/__sim/op/set-site', b); assert.equal(r.status, 200); return (await r.json()).site; };
const site = async () => (await (await fetch(`${base}/__sim/healthz`)).json()).site;
async function paused(r, code) {
  assert.equal(r.status, 503); assert.equal(r.headers.get('retry-after'), '600');
  const b = await r.json(); assert.equal(b.code, code); assert.equal(b.retry_after, 600); assert.deepEqual(b.limit, { scope: 'site' }); assert.match(b.message, /paused on this site.*Try again in 10 minutes/);
}
const notPaused = async (r) => { const t = await r.text(); assert.doesNotMatch(t, /paused/, `${r.status} ${t.slice(0, 120)}`); return r.status; };

test('uploads off refuses the four upload routes and nothing else; creation off refuses creation and nothing else', async () => {
  assert.deepEqual(await site(), { uploads: true, creation: true }, 'both on by default');
  const slug = addWorld(L, 'Switch world'), w = `/w/${slug}`;   // an old engine's world: its reads and acts pass the switch, and no program answers them
  const sha = 'a'.repeat(64), bytes = new Uint8Array([1, 2, 3]);
  const uploads = () => [post(`${w}/v1/god/assets`, bytes, { authorization: 'Bearer god_x' }), post(`${w}/v1/art/media`, bytes, { authorization: 'Bearer god_x' }), post(`${w}/v1/edge/body/uploads`, bytes, { authorization: 'Bearer s_x' }), post(`/__sim/worlds/${slug}/thumbnail`, bytes)];
  const others = () => [fetch(`${base}${w}/assets/${sha}.glb`), fetch(`${base}${w}/v1/god/assets/${sha}`), fetch(`${base}${w}/art/${sha}.png`), fetch(`${base}${w}/v1/world/snapshot`), post(`${w}/v1/edge/act`, { capability: 'wave' }, { authorization: 'Bearer sim_s_soul1_secret' })];

  assert.deepEqual(await setSite({ uploads: false }), { uploads: false, creation: true });
  for (const r of await Promise.all(uploads())) await paused(r, 'site.uploads-paused');
  const passes = async () => assert.deepEqual(await Promise.all(others().map(async (p) => (await (await p).json()).code)), Array(5).fill('world.old-engine'), 'viewing passes, and an act');
  await passes();
  assert.equal(await notPaused(await fetch(`${base}/__sim/worlds/${slug}/thumbnail`, { method: 'DELETE' })), 401, 'clearing a thumbnail is not an upload');
  const second = await post('/__sim/worlds', { name: 'Still made' }, maker); assert.equal(second.status, 201, 'creation is not refused by the uploads switch');
  assert.deepEqual(await site(), { uploads: false, creation: true });

  assert.deepEqual(await setSite({ uploads: true, creation: false }), { uploads: true, creation: false });
  await paused(await post('/__sim/worlds', { name: 'Not made' }, maker), 'site.creation-paused');
  for (const r of await Promise.all(uploads())) await notPaused(r);
  await passes();
  assert.deepEqual(await site(), { uploads: true, creation: false });
  assert.equal((await post('/__sim/op/set-site', { uploads: 'off' })).status, 400, 'only booleans');
  assert.equal((await post('/__sim/op/set-site', { uploads: false }, { 'x-forwarded-for': '203.0.113.9' })).status, 403, 'operator only');
});

test('each change is an audit row and survives a launcher restart', async () => {
  const rows = (await (await post('/__sim/op/audit', {})).json()).audit.filter((x) => x.op === 'set-site');
  assert.deepEqual(rows.map((x) => [x.by, x.before, x.site]), [
    ['operator', { uploads: true, creation: true }, { uploads: false, creation: true }],
    ['operator', { uploads: false, creation: true }, { uploads: true, creation: false }],
  ]);
  await L.close(); L = await open();
  assert.deepEqual(await site(), { uploads: true, creation: false }, 'read back from worlds.json');
  await paused(await post('/__sim/worlds', { name: 'After restart' }, maker), 'site.creation-paused');
  assert.deepEqual(await setSite({ creation: true }), { uploads: true, creation: true });
  assert.equal((await post('/__sim/worlds', { name: 'Open again' }, maker)).status, 201);
});
