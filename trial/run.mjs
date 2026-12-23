// TRIAL (#9551), never merged: the release probe's edits against ONE real local world (this release's programs), before
// and after, and with planted faults. The page is a stand-in: only the edits are looked at.
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { startWorld, stopWorld } from '../tools/playtest/arena/new-engine/world.mjs';
import { testOwner } from '../tools/playtest/rack-bay/staged.mjs';
import { main as seat } from '../tools/release/probe-creator.mjs';
import { sharedRun } from '../tools/playtest/lib/served-run.mjs';
const dir = resolve(process.env.RUNNER_TEMP ?? '.local', 'trial-9551');
const web = join(dir, 'web'); mkdirSync(web, { recursive: true }); writeFileSync(join(web, 'index.html'), '<!doctype html><title>x</title>');
const say = (s) => console.log(`[trial ${new Date().toISOString().slice(11, 19)}] ${s}`);
const world = await startWorld({ template: 'worlds/templates/empty/genesis.json', dir: join(dir, 'world'), env: { V2_WEB: web } });
say('world up');
const B = 'we-aaaaaaaaaaaa';
const page = createServer((q, r) => { if (q.url.startsWith('/__sim/healthz')) { r.writeHead(200, { 'content-type': 'application/json' }); r.end(JSON.stringify({ build: B })); return; }
  r.writeHead(200, { 'content-type': 'text/html' }); r.end('<!doctype html><title>p</title><body>Eden<script>window.__soulsV2={newestTo:1,error:null};setInterval(()=>{window.__soulsV2.newestTo+=5e4},200)</script></body>'); });
await new Promise((y) => page.listen(0, '127.0.0.1', y));
let bad = 0;
const expect = (what, ok) => { say(`${ok ? 'OK  ' : 'BAD '} ${what}`); if (!ok) bad++; };
async function probe(name, script, cli, release, { every = '1', before = 20_000 } = {}) {
  const out = join(dir, `probe-${name}`);
  const p = spawn(process.execPath, [`tools/world-launcher/deploy/${script}`, '--origin', `http://127.0.0.1:${page.address().port}`, '--pages', '/w/eden/', '--phone-pages', '/w/eden/', '--expect-build', B,
    '--out', out, '--settle-s', '1', '--after-s', '20', '--cli', cli, '--cli-every', every, '--max-min', '6'], { stdio: ['ignore', 'ignore', 'inherit'] });
  const done = new Promise((y) => p.on('exit', y));
  while (!existsSync(join(out, 'ready')) && p.exitCode === null) await new Promise((y) => setTimeout(y, 200));
  await new Promise((y) => setTimeout(y, before)); await release?.(); writeFileSync(join(out, 'released'), '');
  const code = await done, rep = JSON.parse(readFileSync(join(out, 'report.json'), 'utf8')), b = rep.bar;
  say(`== ${name}: exit ${code}, pass ${b.pass}; ` + JSON.stringify(Object.fromEntries(['cliCalls', 'cliPlaced', 'cliFailures', 'cliFailureCodes', 'cliRetries', 'lost', 'duplicates', 'unclean', 'editsNotMeasured', 'cliLeftAfterCleanup', 'cliSlowestMs', 'watchedAfterReleaseMs'].map((k) => [k, b[k]]))));
  for (const c of rep.cli) say(`   first failures: ${JSON.stringify(c.failures.slice(0, 2).map((f) => ({ code: f.code, out: String(f.out).slice(-260) })))}; first placed: ${JSON.stringify(c.placed.slice(0, 1))}; in the world ${c.inWorld}; cleanup ${JSON.stringify(c.cleanup)}`);
  return { code, b, rep };
}
try {
  // this stack's directory does not keep the owner's list of worlds: it names the one world
  const signIn = async () => { const o = testOwner(world.base); return { ...o, post: (path, body) => (path === '/v1/worlds/mine' ? Promise.resolve({ status: 200, body: { worlds: [{ name: world.world }] } }) : o.post(path, body)) }; };
  const folder = join(dir, 'a-folder-as-deep-as-the-runner-keeps-its-own', 'release-probe');
  expect('the creator is seated', (await seat(['--dir', folder, '--site', world.base], process.env, { signIn, world: world.world })) === 0);
  // before: main's probe with its old tool, and a god folder of the old kind for this world
  const old = join(dir, 'old-god'); mkdirSync(old, { recursive: true }); writeFileSync(join(old, '.eden-god.json'), JSON.stringify({ world: `${world.base}/w/${world.world}`, token: 'x'.repeat(40) }));
  const before = await probe('before', 'old-probe.mjs', old);
  expect('main: 0 placed, and it passes', before.b.cliPlaced === 0 && before.b.pass === true && before.code === 0);
  const after = await probe('after', 'release-probe.mjs', folder);
  expect('now: edits placed before and after the release, none lost, none twice, none left', after.code === 0 && after.b.cliPlaced >= 10 && after.b.lost === 0 && after.b.duplicates === 0 && after.b.cliLeftAfterCleanup === 0 && !after.b.editsNotMeasured.length);
  // fault 1: a token the world does not take
  const revoked = join(dir, 'revoked'); cpSync(folder, revoked, { recursive: true }); const cred = join(revoked, '.souls/credentials.json');
  const was = readFileSync(cred, 'utf8'), now = was.replace(/[0-9a-f]{8}"/g, '00000000"'); if (was === now) throw new Error('the token was not changed');
  writeFileSync(cred, now, { mode: 0o600 });
  const f1 = await probe('fault-token', 'release-probe.mjs', revoked);
  expect('fault, a token the world does not take: red, not measured', f1.code === 1 && f1.b.cliPlaced === 0 && f1.b.editsNotMeasured.length === 1 && !f1.b.cliFailureCodes['relation-unknown']);
  // fault 2: the edits work until the release and stop there
  const cut = join(dir, 'cut'); cpSync(folder, cut, { recursive: true });
  const f2 = await probe('fault-at-release', 'release-probe.mjs', cut, () => writeFileSync(join(cut, 'eden.mjs'), 'console.log(JSON.stringify({ ok: false, code: "planted" })); process.exit(1);'));
  expect('fault, edits stop at the release: red, though some were placed before', f2.code === 1 && f2.b.cliPlaced > 0 && f2.b.editsNotMeasured.length === 1);
  // the next release: that run's barrels still stand and its client still holds the seat; a new folder is paired, as the job does
  const next = join(dir, 'next-release');
  expect('the next run is seated over the old one', (await seat(['--dir', next, '--site', world.base], process.env, { signIn, world: world.world })) === 0);
  const f4 = await probe('next-release', 'release-probe.mjs', next);
  say(`   swept ${JSON.stringify(f4.rep.cli[0].swept)}`);
  expect('the next run takes the left barrels away and measures its own', f4.code === 0 && f4.b.cliPlaced >= 10 && f4.b.lost === 0 && f4.b.cliLeftAfterCleanup === 0 && f4.rep.cli[0].swept?.found === f2.b.cliPlaced && !f4.rep.cli[0].swept.refused.length);
  const none = join(dir, 'no-seat');
  expect('no standing world: the seat program says so', (await seat(['--dir', none, '--site', world.base], process.env, { signIn })) === 1);
  const f3 = await probe('no-seat', 'release-probe.mjs', none);
  expect('no seat: red, with the reason', f3.code === 1 && /owns no world named release-look/.test(f3.b.editsNotMeasured[0] ?? ''));
} catch (e) { say(`BAD  ${e.stack}`); bad++; } finally { page.close(); await sharedRun().stop(); await stopWorld(world); }
say(bad ? `${bad} BAD` : 'all as expected'); process.exit(bad ? 1 : 0);
