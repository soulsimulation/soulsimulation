// #11394: which red release may be checked again and published (ship/go-on.mjs), and what `release-client.mjs feed` says
// when the feed has its item for today, and what it needs to run.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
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

/** `release-client.mjs feed` of `program`'s tree against a stand-in launcher: its exit code, what it said, what it posted. */
async function feed(status, body, program = fileURLToPath(new URL('./deploy/ship/release-client.mjs', import.meta.url))) {
  const posted = [], site = createServer(async (q, r) => {
    const post = q.method === 'POST'; let sent = ''; for await (const c of q) sent += c;
    if (post) posted.push({ to: q.url, item: JSON.parse(sent) });
    r.writeHead(post ? status : 200, { 'content-type': 'application/json' }); r.end(JSON.stringify(post ? body : { items: [] }));
  });
  await new Promise((ok) => site.listen(0, '127.0.0.1', ok));
  try {
    const p = spawn(process.execPath, [program, 'feed', '--version', '0.201', '--origin', 'https://soul.test', '--port', String(site.address().port)]);
    let out = ''; p.stdout.on('data', (d) => { out += d; }); p.stderr.on('data', (d) => { out += d; });
    return { code: await new Promise((ok) => p.on('close', ok)), out, posted };
  } finally { site.close(); }
}

test('#11394: a feed that has its item for today answers with exit 3 and says so; any other refusal is exit 1', async () => {
  const full = await feed(409, { code: 'one-a-day', message: "f50 is today's item" });
  assert.equal(full.code, 3, full.out); assert.match(full.out, /one-a-day/); assert.match(full.out, /takes one a day \(UTC\)/);
  assert.equal((await feed(400, { code: 'title' })).code, 1);
  assert.equal((await feed(201, { id: 'f51' })).code, 0);
});

// release.yml's feed step puts the two files it names into the tree of a tag, older or newer than they are, so they may
// import nothing else of the launcher's.
test('#12300: the feed runs in a tree that holds only the files its step brings, the client pin and the tags', async (t) => {
  const step = /for f in ([^;]+); do [^\n]*GITHUB_SHA:\$D/.exec(readFileSync(new URL('../../.github/workflows/release.yml', import.meta.url), 'utf8'))[1].split(' ');
  assert.deepEqual(step, ['release-client.mjs', 'release-item.mjs']);
  const tree = realpathSync(mkdtempSync(join(tmpdir(), 'release-feed-'))), ship = 'tools/world-launcher/deploy/ship';
  t.after(() => rmSync(tree, { recursive: true, force: true }));
  const git = (...a) => execFileSync('git', ['-C', tree, '-c', 'user.name=t', '-c', 'user.email=t@example.test', ...a], { stdio: 'pipe' });
  const release = (tag, pin) => { writeFileSync(join(tree, 'v2/client/release.json'), JSON.stringify(pin)); git('add', '-A'); git('commit', '-qm', tag); git('tag', tag); };
  mkdirSync(join(tree, ship), { recursive: true }); mkdirSync(join(tree, 'v2/client'), { recursive: true });
  for (const f of step) copyFileSync(new URL(`./deploy/ship/${f}`, import.meta.url), join(tree, ship, f));
  git('init', '-q'); release('v0.200', { version: '0.6.43', minVersion: '0.6.10' }); release('v0.201', { version: '0.6.44', minVersion: '0.6.10' });
  const r = await feed(201, { id: 'f51' }, join(tree, ship, 'release-client.mjs'));
  assert.equal(r.code, 0, r.out);
  assert.equal(r.posted.length, 1); assert.equal(r.posted[0].to, '/__sim/op/feed-post');
  const { body, ...item } = r.posted[0].item;
  assert.deepEqual(item, { kind: 'release', version: '0.6.44', line: 'soul', title: 'Soul 0.201', url: 'https://soul.test/changelog#v0.201', minClient: '0.6.10' });
  assert.match(body, /^Release 0\.201 is live\. Soul client 0\.6\.44 on the soul line\. A home/, 'the pin moved since v0.200, the release before it');
});
