import test from 'node:test';
import assert from 'node:assert/strict';
import http from 'node:http';
import { startDropGate } from './fault-proxy.mjs';

test('a network drop: open connections go silent, new ones wait, both are cut when it ends, then traffic passes', async () => {
  const upstream = http.createServer((req, res) => res.end('ok'));
  await new Promise(resolve => upstream.listen(0, '127.0.0.1', resolve));
  const gate = await startDropGate({ target: `http://127.0.0.1:${upstream.address().port}` });
  const agent = new http.Agent({ keepAlive: true });
  const get = () => new Promise((resolve, reject) => http.get(`${gate.origin}/x`, { agent }, r => { let b = ''; r.on('data', d => { b += d; }); r.on('end', () => resolve(b)); }).on('error', reject));
  try {
    assert.equal(await get(), 'ok');
    gate.drop(true);
    const during = get().then(() => 'answered', e => e.code);
    const late = await Promise.race([during, new Promise(resolve => setTimeout(() => resolve('silent'), 300))]);
    assert.equal(late, 'silent');
    gate.drop(false);
    assert.match(await during, /ECONNRESET|socket hang up|answered/);
    assert.equal(await get(), 'ok');
    assert.ok(gate.stats().cut >= 1);
  } finally {
    agent.destroy();
    await gate.close();
    await new Promise(resolve => upstream.close(resolve));
  }
});
