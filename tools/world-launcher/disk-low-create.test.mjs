// node --test tools/world-launcher/disk-low-create.test.mjs
// #2538 A1/A2: under --disk-min-free-mb (a faked free-space reading), POST /__sim/worlds answers 503 host.disk-low with
// Retry-After and healthz raises the host code `disk`; without the setting a world is made even on a full disk reading.
// Temp data dirs, a stand-in directory, no ports.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { asker, makingWorlds } from './ask-launcher.mjs';
import { openLauncher } from './launcher.mjs';

/** A site where New world works, on `dir` of its own. */
async function open(t, extra) {
  const dir = mkdtempSync(join(tmpdir(), 'disk-low-create-'));
  const l = await openLauncher({ listen: false, dataDir: join(dir, 'data'), eager: 0, log: () => {}, ...makingWorlds(t.mock, dir), ...extra }), ask = asker(l);
  t.after(async () => { await l.close(); rmSync(dir, { recursive: true, force: true }); });
  return { ask, create: (name) => ask('/__sim/worlds', { method: 'POST', headers: { 'content-type': 'application/json', authorization: 'Bearer dev:ada' }, body: JSON.stringify({ name }) }) };
}

test('disk under the floor: world creation is refused with a named, retriable answer and healthz says disk', async (t) => {
  const { ask, create } = await open(t, { diskMinFreeMb: 2048, diskFreeMb: () => 100 });
  const r = await create('Full disk');
  assert.equal(r.status, 503); assert.equal(r.headers.get('retry-after'), '600');
  const b = await r.json();
  assert.equal(b.code, 'host.disk-low'); assert.equal(b.retry_after, 600); assert.deepEqual(b.limit, { scope: 'disk' });
  assert.match(b.message, /disk is nearly full.*Try again in 10 minutes/);
  const worlds = await (await ask('/__sim/worlds.json')).json();
  assert.deepEqual(worlds.worlds, [], 'nothing was made');
  const h = await (await ask('/__sim/healthz')).json();
  assert.equal(h.hostOk, false); assert.ok(h.hostCodes.includes('disk'), JSON.stringify(h));
});

test('without --disk-min-free-mb the free-space reading is never consulted and a world is made', async (t) => {
  let reads = 0;
  const { ask, create } = await open(t, { diskFreeMb: () => { reads++; return 0; } });
  const r = await create('Laptop world');
  assert.equal(r.status, 201, await r.clone().text());
  const h = await (await ask('/__sim/healthz')).json();
  assert.ok(!(h.hostCodes ?? []).includes('disk')); assert.equal(reads, 0);
});
