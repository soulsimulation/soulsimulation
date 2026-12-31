// node --test tools/world-launcher/worldops.test.mjs — world housekeeping (lane WORLDOPS). The launchers are asked on no port.
import { test, before, after, mock } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, mkdtempSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { DatabaseSync } from 'node:sqlite';
import { addGodToken, audit, readAudit } from './worldops.mjs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { openLauncher } from './launcher.mjs';
import { addWorld, asker, clerkPeople, godStore, makingWorlds } from './ask-launcher.mjs';

const dir = mkdtempSync(join(tmpdir(), 'launcher-worldops-test-'));
const templatesDir = join(dir, 'templates'); mkdirSync(templatesDir);
writeFileSync(join(templatesDir, 'plain.json'), JSON.stringify({ schema: 'genesis/1', name: 'Plain', description: 'x', batches: [] }));
const webDir = join(dir, 'web'); mkdirSync(webDir); writeFileSync(join(webDir, 'index.html'), '<!doctype html>');
let L;
before(async () => { L = await openLauncher({ listen: false, dataDir: join(dir, 'data'), webDir, templatesDir, eager: 0, log: () => {}, ...makingWorlds(mock, dir) }); });
after(async () => { await L?.close(); });
const api = (p, o) => asker(L)(p, o);
const post = (p, body, headers = {}) => api(p, { method: 'POST', headers: { 'content-type': 'application/json', ...headers }, body: JSON.stringify(body) });
const list = async () => (await (await api('/__sim/worlds.json')).json()).worlds;

test('same-name worlds are told apart by slug; a unique name carries no tag', async () => {
  for (const name of ['Mars', 'mars', 'Garden']) addWorld(L, name, { template: 'plain' });
  const w = await list();
  const tags = Object.fromEntries(w.map((x) => [x.slug, x.nameTag]));
  assert.deepEqual(tags, { 'my-mars': 'my-mars', 'my-mars-2': 'my-mars-2', garden: null });
  assert.ok(w.every((x) => x.claimable === true), 'claimable by default');
});
test('site admin marks a godless world not claimable: the card stops inviting claims', async () => {
  let r = await post('/__sim/op/set-claimable', { slug: 'garden', claimable: false }, { 'x-forwarded-for': '1.2.3.4' });
  assert.equal(r.status, 403, 'not through the reverse proxy');
  r = await post('/__sim/op/set-claimable', { slug: 'garden', claimable: 'no' }); assert.equal(r.status, 400);
  r = await post('/__sim/op/set-claimable', { slug: 'nope', claimable: false }); assert.equal(r.status, 404);
  r = await post('/__sim/op/set-claimable', { slug: 'garden', claimable: false }); assert.equal(r.status, 200);
  assert.deepEqual(await r.json(), { ok: true, slug: 'garden', claimable: false, hasGod: false });
  const card = (await list()).find((x) => x.slug === 'garden'); assert.equal(card.claimable, false);
  assert.equal((await (await api('/__sim/worlds/garden')).json()).world.claimable, false, 'the world page learns it too');
  // other worlds are untouched, and the flag can be lifted
  assert.equal((await list()).find((x) => x.slug === 'my-mars').claimable, true);
  assert.equal((await post('/__sim/op/set-claimable', { slug: 'garden', claimable: true })).status, 200);
  assert.equal((await list()).find((x) => x.slug === 'garden').claimable, true);
});
const data = join(dir, 'data');
/** A New world of this name, made as a person makes one. */
const make = (name) => post('/__sim/worlds', { name, template: 'empty' }, { authorization: 'Bearer dev:ada' });
test('the operator flags a scratch world as a test world, and unflags it; a product world and an unknown one are refused', async () => {
  const slug = addWorld(L, 'Scratch', { template: 'plain' }), set = async (body, headers) => { const r = await post('/__sim/op/set-test', body, headers); return [r.status, (await r.json()).code ?? null]; };
  assert.deepEqual(await set({ slug, test: true }), [200, null]); assert.equal(L.registry.get(slug).test, true);
  assert.deepEqual(await set({ slug, test: false }), [200, null]); assert.equal(L.registry.get(slug).test, false);
  assert.deepEqual(await set({ slug, test: 'yes' }), [400, 'invalid']);
  assert.deepEqual(await set({ slug: 'nobody', test: true }), [404, 'not-found']);
  assert.deepEqual(await set({ slug, test: true }, { 'x-forwarded-for': '1.2.3.4' }), [403, 'local-only']);
  assert.deepEqual(await set({ slug: addWorld(L, 'Eden', { template: 'plain', slug: 'eden-2026' }), test: true }), [403, 'op.not-test-world']);
  L.registry.remove(slug); L.registry.remove('eden-2026');
});
test('archive-first delete: the owner archives (via their agent; signed in: the handoff row), nothing is deleted, one command restores it', async () => {
  // the owner's own agent (a god token of this world) may archive it
  const db = godStore(L, addWorld(L, 'Keepsake', { template: 'plain' }), 'dev:gene', 'god_owneragent');
  writeFileSync(join(data, 'worlds/keepsake/marker.txt'), 'built by hand');
  // strangers and missing confirmation are refused
  assert.equal((await post('/__sim/worlds/keepsake/archive', { confirm: 'keepsake' })).status, 403);
  assert.equal((await post('/__sim/worlds/keepsake/archive', { confirm: 'keepsake' }, { authorization: 'Bearer god_notarealtoken' })).status, 403);
  let r = await post('/__sim/worlds/keepsake/archive', {}, { authorization: 'Bearer god_owneragent' }); assert.equal(r.status, 400); assert.equal((await r.json()).code, 'confirm');
  r = await post('/__sim/worlds/keepsake/archive', { confirm: 'keepsake', reason: 'tidying up' }, { authorization: 'Bearer god_owneragent' });
  const a = await r.json(); assert.equal(r.status, 200, JSON.stringify(a)); assert.match(a.id, /^keepsake-\d{8}T\d{6}Z$/);
  assert.ok(!(await list()).some((x) => x.slug === 'keepsake'), 'gone from the list');
  assert.equal((await api('/w/keepsake/healthz')).status, 404, 'not served');
  assert.ok(!existsSync(join(data, 'worlds/keepsake')), 'moved out of the live folder');
  assert.equal(readFileSync(join(data, 'archive', a.id, 'world/marker.txt'), 'utf8'), 'built by hand', 'data kept whole');
  // the slug stays reserved while archived
  r = await make('Keepsake'); assert.equal((await r.json()).slug, 'keepsake-2');
  const arch = (await (await post('/__sim/op/list-archive', {})).json()).archive;
  assert.deepEqual(arch.map((x) => [x.id, x.slug, x.by, x.hasData, x.restoredAt]), [[a.id, 'keepsake', 'dev:gene', true, null]]);
  // restore: same slug, same data, same owner, served again
  assert.equal((await post('/__sim/op/restore-world', { id: a.id }, { 'x-forwarded-for': '1.2.3.4' })).status, 403);
  r = await post('/__sim/op/restore-world', { id: a.id }); assert.equal(r.status, 200, JSON.stringify(await r.clone().json()));
  assert.equal(readFileSync(join(data, 'worlds/keepsake/marker.txt'), 'utf8'), 'built by hand');
  assert.equal((await (await api('/w/keepsake/healthz')).json()).code, 'world.old-engine', 'its address is a world\'s again');
  const d = new DatabaseSync(db, { readOnly: true }); assert.equal(JSON.parse(d.prepare('SELECT body FROM world_meta_v1').get().body).owner, 'dev:gene'); d.close();
  assert.equal((await post('/__sim/op/restore-world', { id: a.id })).status, 409, 'a restore happens once');
  const log = (await (await post('/__sim/op/audit', { slug: 'keepsake' })).json()).audit;
  assert.deepEqual(log.map((x) => [x.op, x.by]), [['archive', 'dev:gene'], ['restore', 'operator']]);
  assert.equal(log[0].reason, 'tidying up');
});
test('the operator archives any world (a godless one too); restore refuses an occupied slug', async () => {
  addWorld(L, 'Orphan', { template: 'plain' });
  let r = await post('/__sim/op/archive-world', { slug: 'orphan' }); const a = await r.json(); assert.equal(r.status, 200);
  assert.equal((await post('/__sim/op/archive-world', { slug: 'orphan' })).status, 404);
  mkdirSync(join(data, 'worlds/orphan'), { recursive: true });
  r = await post('/__sim/op/restore-world', { id: a.id }); assert.equal(r.status, 409); assert.equal((await r.json()).code, 'occupied');
  assert.equal((await post('/__sim/op/restore-world', { id: '../etc' })).status, 400);
});

test('#9989: an archived world whose record was cut short is listed as one that cannot be read, and its name stays taken', async () => {
  let r; addWorld(L, 'Attic', { template: 'plain' });
  const { id } = await (await post('/__sim/op/archive-world', { slug: 'attic' })).json();
  const record = join(data, 'archive', id, 'archived.json'), whole = readFileSync(record, 'utf8');
  mkdirSync(join(data, 'archive', 'nothing-20260101T000000Z'));   // an archiving that stopped before it began
  for (const cut of ['', whole.slice(0, whole.length / 2), 'null']) {
    writeFileSync(record, cut);
    const { archive } = await (await post('/__sim/op/list-archive', {})).json();
    assert.deepEqual(archive.filter((x) => x.unreadable), [{ id, slug: 'attic', name: 'attic', archivedAt: null, by: null, restoredAt: null, hasData: true, unreadable: true }]);
    r = await post('/__sim/op/restore-world', { id }); assert.equal(r.status, 409); assert.equal((await r.json()).code, 'unreadable');
  }
  r = await make('Attic'); assert.equal((await r.json()).slug, 'attic-2');
  assert.equal((await post('/__sim/op/restore-world', { id: 'nowhere-20260101T000000Z' })).status, 404);
  writeFileSync(record, whole);
  assert.equal((await post('/__sim/op/restore-world', { id })).status, 200, 'with its record back it is restored');
});
test('#9989: a line of the audit log after one cut short can be read', () => {
  const at = join(dir, 'audit-cut'); mkdirSync(at);
  audit(at, { op: 'archive', slug: 'one' });
  writeFileSync(join(at, 'audit.jsonl'), readFileSync(join(at, 'audit.jsonl'), 'utf8') + '{"at":"2026-12');
  audit(at, { op: 'restore', slug: 'one' }); audit(at, { op: 'archive', slug: 'two' });
  assert.deepEqual(readAudit(at).map((x) => [x.op, x.slug]), [['archive', 'one'], ['restore', 'one'], ['archive', 'two']]);
});

const tokenCount = (slug, prefix = '') => { const d = new DatabaseSync(join(data, 'worlds', slug, 'sim.db'), { readOnly: true }); try { return d.prepare('SELECT count(*) n FROM god_tokens_v1 WHERE world_id=? AND label LIKE ?').get(`${slug}-1`, `${prefix}%`).n; } finally { d.close(); } };
const ownerOf = (slug) => { const d = new DatabaseSync(join(data, 'worlds', slug, 'sim.db'), { readOnly: true }); try { return JSON.parse(d.prepare('SELECT body FROM world_meta_v1').get().body).owner; } finally { d.close(); } };
// Here people sign in with Clerk: Gene owns the world, Victor builds with him and takes it over, Mallory is nobody.
let people, G, V, M, GENE, VICTOR;
const reopen = async (more = {}) => { await L.close(); L = await openLauncher({ listen: false, webDir, templatesDir, eager: 0, log: () => {}, ...people.auth, ...more }); };
before(async () => { people = await clerkPeople(dir); [G, V, M] = await Promise.all(['gene', 'victor', 'mallory'].map(people.as)); GENE = await people.idOf('gene'); VICTOR = await people.idOf('victor'); });
test('co-builders: owner invites, the invited person accepts, pairs their own agent, and is removed with their tokens', async () => {
  await reopen({ cobuilders: true });   // the kept-for-later feature (Gene 2026-10-16)
  let r; godStore(L, addWorld(L, 'Arium', { template: 'plain' }), GENE);
  assert.equal((await post('/__sim/worlds/arium/cobuilders/invite', {}, M)).status, 403, 'only the owner invites');
  r = await post('/__sim/worlds/arium/cobuilders/invite', { to: VICTOR }, G); const inv = await r.json();
  assert.equal(r.status, 200); assert.match(inv.url, /\/w\/arium\/#worldoffer\//);
  assert.equal((await (await api(`/__sim/worlds/arium/offer?code=${inv.code}`)).json()).kind, 'cobuild');
  assert.equal((await post('/__sim/worlds/arium/offer/accept', { code: inv.code })).status, 401, 'consent needs a sign-in');
  assert.equal((await post('/__sim/worlds/arium/offer/accept', { code: inv.code }, M)).status, 403, 'an invitation for another account');
  r = await post('/__sim/worlds/arium/offer/accept', { code: inv.code }, V); assert.equal(r.status, 200);
  assert.equal((await post('/__sim/worlds/arium/offer/accept', { code: inv.code }, V)).status, 404, 'used once');
  // the co-builder's agent pairs; only that co-builder approves it
  r = await post('/__sim/worlds/arium/cobuild/pair/start', { agent: 'victor-claude' }); const pair = await r.json();
  assert.equal((await (await post('/__sim/worlds/arium/cobuild/pair/poll', { poll_token: pair.poll_token })).json()).approved, false);
  assert.equal((await post('/__sim/worlds/arium/cobuild/pair/approve', { code: pair.user_code }, M)).status, 403);
  assert.equal((await post('/__sim/worlds/arium/cobuild/pair/approve', { code: pair.user_code }, V)).status, 200);
  const got = await (await post('/__sim/worlds/arium/cobuild/pair/poll', { poll_token: pair.poll_token })).json();
  assert.equal(got.approved, true); assert.match(got.token, /^god_/);
  assert.equal(tokenCount('arium', `cobuilder:${VICTOR}:`), 1);
  // the co-builder's token cannot archive, invite or hand the world on
  const VT = { authorization: `Bearer ${got.token}` };
  assert.equal((await post('/__sim/worlds/arium/archive', { confirm: 'arium' }, VT)).status, 403);
  assert.equal((await post('/__sim/worlds/arium/cobuilders/invite', {}, VT)).status, 403);
  assert.equal((await post('/__sim/worlds/arium/transfer', {}, VT)).status, 403);
  const listed = await (await api('/__sim/worlds/arium/cobuilders', { headers: G })).json();
  assert.deepEqual(listed.cobuilders.map((c) => c.account), [VICTOR]);
  r = await post('/__sim/worlds/arium/cobuilders/remove', { account: VICTOR }, G);
  assert.deepEqual(await r.json(), { ok: true, account: VICTOR, tokensRevoked: 1 });
  assert.equal(tokenCount('arium', 'cobuilder:'), 0);
});
test('handoff: the world changes owner only when the receiving person accepts; every old god token is revoked; audited', async () => {
  addGodToken(join(data, 'worlds/arium/sim.db'), 'arium-1', 'god_geneagent', 'claude-code');
  assert.equal((await post('/__sim/worlds/arium/transfer', { to: VICTOR }, M)).status, 403);
  let r = await post('/__sim/worlds/arium/transfer', { to: VICTOR }, { authorization: 'Bearer god_geneagent' }); const off = await r.json();
  assert.equal(r.status, 200, 'the owner\'s own agent may offer it'); assert.equal(off.kind, 'transfer');
  assert.equal(ownerOf('arium'), GENE, 'nothing changes before consent');
  assert.equal((await post('/__sim/worlds/arium/offer/accept', { code: off.code }, M)).status, 403);
  r = await post('/__sim/worlds/arium/offer/accept', { code: off.code }, V); const d = await r.json();
  assert.equal(r.status, 200, JSON.stringify(d)); assert.equal(d.owner, VICTOR); assert.equal(d.tokensRevoked, 1);
  assert.equal(ownerOf('arium'), VICTOR); assert.equal(tokenCount('arium'), 0);
  // the old owner is now just a visitor; the new owner can archive it
  assert.equal((await post('/__sim/worlds/arium/cobuilders/invite', {}, G)).status, 403);
  assert.equal((await post('/__sim/worlds/arium/cobuilders/invite', {}, V)).status, 200);
  assert.equal((await post('/__sim/worlds/arium/offers/cancel', {}, V)).status, 200);
  const log = (await (await post('/__sim/op/audit', { slug: 'arium' })).json()).audit.map((x) => x.op);
  assert.deepEqual(log, ['cobuilder-invite', 'cobuilder-add', 'cobuilder-pair', 'cobuilder-remove', 'transfer-offer', 'transfer', 'cobuilder-invite', 'offers-cancel']);
  assert.equal((await post('/__sim/worlds/arium/archive', { confirm: 'arium' }, G)).status, 403, 'the old owner cannot archive it');
  assert.equal((await post('/__sim/worlds/arium/archive', { confirm: 'arium' }, V)).status, 200, 'the new one can, signed in');
});

test('co-builders are off by default (one god per world): invite, accept and pairing are refused with a reason; handover still works', async () => {
  await reopen();
  let r; godStore(L, addWorld(L, 'Solo', { template: 'plain' }), GENE);
  for (const [path, body, headers] of [['cobuilders/invite', { to: VICTOR }, G], ['cobuild/pair/start', { agent: 'victor-claude' }, {}], ['cobuild/pair/poll', { poll_token: 'x' }, {}], ['cobuild/pair/approve', { code: 'ABCDEFGH' }, V]]) {
    r = await post(`/__sim/worlds/solo/${path}`, body, headers); const d = await r.json();
    assert.equal(r.status, 403, path); assert.equal(d.code, 'cobuilders-off', path); assert.match(d.message, /one god/, path);
  }
  const listed = await (await api('/__sim/worlds/solo/cobuilders', { headers: G })).json();
  assert.equal(listed.enabled, false); assert.deepEqual(listed.cobuilders, []);
  assert.equal((await post('/__sim/worlds/solo/cobuilders/invite', {}, M)).status, 403);
  // handover to a new single owner is unchanged
  r = await post('/__sim/worlds/solo/transfer', { to: VICTOR }, G); const off = await r.json(); assert.equal(r.status, 200, JSON.stringify(off));
  assert.equal((await (await api(`/__sim/worlds/solo/offer?code=${off.code}`)).json()).kind, 'transfer');
  r = await post('/__sim/worlds/solo/offer/accept', { code: off.code }, V); const d = await r.json(); assert.equal(r.status, 200, JSON.stringify(d)); assert.equal(d.owner, VICTOR);
  assert.equal(ownerOf('solo'), VICTOR);
});
