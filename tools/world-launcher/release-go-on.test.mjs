// #11394: which red release may be checked again and published (ship/go-on.mjs), and what `release-client.mjs feed` says
// when the feed has its item for today.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { fileURLToPath } from 'node:url';
import { against } from './deploy/ship/go-on.mjs';

// release 0.201, run 52066330044, attempt 2: the page live, one browser check red on a busy machine
const SHA = '40228b7f18296a6d4f6b1b880326c4dd8f922aa5', BUILD = 'we-40228b7f1829';
const red = () => ({
  run: { path: '.github/workflows/release.yml', head_branch: 'main', head_sha: SHA, status: 'completed', conclusion: 'failure', display_title: `release 0.201 at ${SHA}` },
  jobs: Object.entries({
    preflight: 'success', receipts: 'skipped', 'v2 / preflight': 'success', 'v2 / kit / kit': 'success', 'v2 / front-check': 'skipped', 'v2 / release': 'success',
    'v2-move / preflight': 'success', 'v2-move / kit': 'skipped', 'v2-move / release': 'success', 'v2-move / front-check': 'success', ship: 'failure', eyes: 'failure', publish: 'skipped',
  }).map(([name, conclusion]) => ({ name, conclusion })),
  ship: { label: '0.201', sha: SHA, build: BUILD, status: 'live', detail: 'every step passed', edenEyes: 'ok' },
  eyes: { run: '52066330044.2', sha: SHA, mode: 'ship', served: BUILD, candidate: BUILD, status: 'fail', failed: ['stall-verdict'] },
  build: BUILD,
});

test('#11394: a live release whose browser check was red goes on', () => {
  assert.deepEqual(against(red(), '0.201'), []);
  const page = red(); page.jobs = page.jobs.filter((j) => !j.name.startsWith('v2'));
  assert.deepEqual(against(page, '0.201'), [], 'a release of the page alone (v2=false) moves no engine');
  const look = red(); look.eyes = { ...look.eyes, status: 'pass', failed: [] };
  assert.deepEqual(against(look, '0.201'), [], 'the look or the controls were red, not the eyes');
});

test('#11394: it refuses what checking the live build again cannot make up for', () => {
  const no = (change, why, version = '0.201') => { const f = red(); change(f); const all = against(f, version); assert.equal(all.length, 1, all.join(' | ')); assert.match(all[0], why); };
  no((f) => { f.eyes.failed = ['probe(edits)', 'stall-verdict']; }, /can't be checked again once the page is live: probe\(edits\)$/);
  no((f) => { f.eyes = null; }, /eyes job left no result/);
  no((f) => { f.eyes.mode = 'no-switch'; }, /eyes job left no result/);
  no((f) => { f.build = 'we-0123456789ab'; }, /the site serves we-0123456789ab, not we-40228b7f1829/);
  no((f) => { f.ship.status = 'stopped'; f.ship.detail = 'healthz exit 1'; }, /ship says stopped \(healthz exit 1\)/);
  no((f) => { f.ship = null; }, /nothing went live/);
  no((f) => { f.jobs.find((j) => j.name === 'v2-move / front-check').conclusion = 'failure'; }, /v2-move \/ front-check failure/);
  no((f) => { f.jobs = f.jobs.filter((j) => !j.name.startsWith('v2-move')); }, /staged and not moved/);
  no((f) => { f.run.conclusion = 'success'; }, /it ended success, not red/);
  no((f) => { f.run.path = '.github/workflows/ci.yml'; }, /not a run of release\.yml/);
  no(() => {}, /not release 0\.202/, '0.202');
});

test('#11394: a feed that has its item for today answers with exit 3 and says so; any other refusal is exit 1', async () => {
  const post = async (status, body) => {
    const site = createServer((q, r) => { const post = q.method === 'POST'; r.writeHead(post ? status : 200, { 'content-type': 'application/json' }); r.end(JSON.stringify(post ? body : { items: [] })); });
    await new Promise((ok) => site.listen(0, '127.0.0.1', ok));
    try {
      const p = spawn(process.execPath, [fileURLToPath(new URL('./deploy/ship/release-client.mjs', import.meta.url)), 'feed', '--version', '0.201', '--origin', 'https://soul.test', '--port', String(site.address().port)]);
      let out = ''; p.stdout.on('data', (d) => { out += d; }); p.stderr.on('data', (d) => { out += d; });
      return { code: await new Promise((ok) => p.on('close', ok)), out };
    } finally { site.close(); }
  };
  const full = await post(409, { code: 'one-a-day', message: "f50 is today's item" });
  assert.equal(full.code, 3, full.out); assert.match(full.out, /one-a-day/); assert.match(full.out, /takes one a day \(UTC\)/);
  assert.equal((await post(400, { code: 'title' })).code, 1);
  assert.equal((await post(201, { id: 'f51' })).code, 0);
});
