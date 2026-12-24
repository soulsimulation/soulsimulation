// check.mjs on a new, large world in which nothing has happened: its stream has a baseline and no part yet.
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { test } from 'node:test';
import { check } from './check.mjs';
import { sha256 } from './readers.mjs';

const baseline = Buffer.from('a baseline'), id = sha256(baseline);
// {2: 500000, 8: the generation's id}: a pointer that names no newest part (field 1)
const pointer = Buffer.concat([Buffer.from([0xa2, 0x02, 0x1a, 0x00, 0x07, 0xa1, 0x20, 0x08, 0x58, 0x20]), Buffer.from(id, 'hex')]);

async function served(body, run) {
  const asked = [], kept = { 'cache-control': 'public, max-age=31536000, immutable, no-transform' };
  const server = createServer((req, res) => {
    asked.push(req.url);
    if (req.url === '/s/pointer') res.writeHead(200, { 'cache-control': 'public, max-age=1' }).end(pointer);
    else if (req.url === `/s/g/${id}/baseline`) res.writeHead(200, kept).end(body);
    else res.writeHead(404, { 'cache-control': 'no-store' }).end();
  });
  await new Promise((ok) => server.listen(0, 'localhost', ok));
  try { return await run(await check(`http://localhost:${server.address().port}`, 's'), asked); }
  finally { server.closeAllConnections(); await new Promise((ok) => server.close(ok)); }
}

test('a world that has no part yet is said to have none, and its baseline is checked', async () => {
  await served(baseline, (r, asked) => {
    assert.deepEqual(r.failures, []);
    assert.equal(r.pass, true);
    assert.match(r.noPartYet, /^no part yet/);
    assert.ok(!asked.some((path) => /undefined|NaN/.test(path)), 'no part is asked for');
  });
});

test('a baseline that is not the one its address says is a fault there too', async () => {
  await served(Buffer.from('another'), (r) => {
    assert.equal(r.pass, false);
    assert.deepEqual(r.failures, ['baseline checksum']);
  });
});
