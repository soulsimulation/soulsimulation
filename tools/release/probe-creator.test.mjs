// The release probe's creator (#9551): seated in the checks' own standing world, or a public reason why not.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { main, publicWhy } from './probe-creator.mjs';

const seatOf = (connected = true, words = []) => async (world, dir, owner) => { words.push(world); const god = async (...w) => { words.push(w.join(' ')); return { ok: true, connected }; }; god.quit = async () => { words.push('quit'); }; return god; };
const ownerOf = (worlds, status = 200) => { const o = { closed: false, post: async (path) => { assert.equal(path, '/v1/worlds/mine'); return { status, body: { worlds: worlds.map((name) => ({ name })) } }; }, close: async () => { o.closed = true; } }; return o; };
async function run(t, { owner = ownerOf(['another', 'release-look']), seat = seatOf(), signIn = async () => owner } = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'probe-creator-')); t.after(() => rmSync(dir, { recursive: true, force: true }));
  const said = [], code = await main(['--dir', dir, '--site', 'https://site.test/'], {}, { signIn, seat, say: (l) => said.push(l) });
  return { code, said, seat: JSON.parse(readFileSync(join(dir, 'seat.json'), 'utf8')), owner };
}

test('the test person\'s standing world, its creator seated, the client ended and the sign-in closed', async (t) => {
  const words = [], r = await run(t, { seat: seatOf(true, words) });
  assert.deepEqual([r.code, r.seat, r.owner.closed], [0, { ok: true }, true]);
  assert.deepEqual(words, ['https://site.test/w/release-look/', 'status', 'quit']);
});

test('no standing world, no sign-in, no connection: exit 1, and the folder says which', async (t) => {
  assert.deepEqual((await run(t, { owner: ownerOf(['another']) })).seat, { ok: false, why: 'the test person owns no world named release-look' });
  assert.match((await run(t, { owner: ownerOf([], 401) })).seat.why, /could not be read \(http 401\)/);
  const out = await run(t, { signIn: async () => { throw new Error('CLERK_SECRET_KEY is not set'); } });
  assert.deepEqual([out.code, out.seat.why], [1, 'CLERK_SECRET_KEY is not set']);
  assert.match((await run(t, { seat: seatOf(false) })).seat.why, /did not connect/);
});

test('a reason carries no code, grant or address', () => {
  assert.equal(publicWhy(new Error(`pair https://site.test/w/x/ --creator creator-${'a'.repeat(32)}-1: ABCD-EFGH\nmore`)), 'pair <address> --creator <creator>: <code>');
});
