// The launcher starts and serves with every argument a production host gives it, and with that host's settings file.
// Some of them set limits of world processes this launcher no longer starts; they stay accepted, so a host's arguments
// never have to change with a release, nor with a rollback. It runs as the keeper runs it (keeper.mjs): no port is opened.
// node --test tools/world-launcher/start-arguments.test.mjs
import assert from 'node:assert/strict';
import { fork } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';

const here = import.meta.dirname;
const ORIGIN = 'https://worlds.example';
/** The production line install.sh writes, with this test's folders in place of the host's. */
const productionLine = () => /^SIM_WORLDS_ARGS=(--base \/worlds .*--public-origin .*)$/m.exec(readFileSync(join(here, 'deploy/install.sh'), 'utf8'))[1].split(/\s+/);

/** In the launcher's own process: hands it a connection as the keeper does (`conn` and a socket), and asks over it. */
const ASKER = `
import { duplexPair } from 'node:stream'; import { request } from 'node:http';
process.on('message', (m) => {
  if (m?.t !== 'ask') return;
  const [mine, its] = duplexPair(); its.setTimeout = its.setNoDelay = its.setKeepAlive = mine.setTimeout = mine.setNoDelay = mine.setKeepAlive = () => its;
  request({ createConnection: () => mine, path: m.path, headers: { host: 'worlds.example', accept: m.accept ?? '*/*' } }, (r) => {
    const parts = []; r.on('data', (c) => parts.push(c)); r.on('end', () => process.send({ t: 'answer', id: m.id, status: r.statusCode, body: Buffer.concat(parts).toString('utf8') }));
  }).on('error', (e) => process.send({ t: 'answer', id: m.id, error: e.message })).end();
  process.emit('message', { t: 'conn' }, its);
});`;

test('the launcher starts and serves with every argument of a production host, and hands over', { timeout: 60_000 }, async (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'launcher-args-')), data = join(dir, 'data'), web = join(dir, 'web'), marsWeb = join(dir, 'mars-web');
  for (const d of [data, web, marsWeb]) mkdirSync(d, { recursive: true });
  writeFileSync(join(web, 'index.html'), '<!doctype html><title>Souls</title>home');
  writeFileSync(join(marsWeb, 'static-manifest.json'), '{"ok":true}');
  writeFileSync(join(data, 'launcher-settings.json'), '{"unloadStill":1}\n');
  // a world the old engine once ran, and no route for it: nothing may start for it, and the start may not wait for it
  writeFileSync(join(data, 'worlds.json'), JSON.stringify({ worlds: [{ slug: 'once', name: 'Once', template: 'empty', port: null, createdAt: 1, unlisted: false }] }));
  const auth = join(dir, 'auth.env');
  writeFileSync(auth, `CLERK_PUBLISHABLE_KEY=pk_test_${Buffer.from('clerk.worlds.example$').toString('base64')}\nCLERK_ISSUER_URL=https://clerk.worlds.example\nCLERK_AUTHORIZED_PARTIES=${ORIGIN}\n`);

  const args = productionLine(), put = (name, value) => { const i = args.indexOf(`--${name}`); assert.ok(i >= 0, `install.sh's production line has no --${name}`); args[i + 1] = value; };
  put('data', data); put('public-origin', ORIGIN); put('auth-env', auth); put('mars-web', marsWeb);
  for (const name of ['eager', 'world-heap-mb', 'max-running', 'min-free-mb', 'max-worlds', 'create-limit']) assert.ok(args.includes(`--${name}`), `install.sh's production line has no --${name}`);
  // a host sized by install.sh capacity has this one too
  args.push('--worlds-mem-mb', '8192', '--web', web);

  const child = fork(join(here, 'launcher.mjs'), args, { stdio: ['ignore', 'pipe', 'pipe', 'ipc'], execArgv: ['--import', `data:text/javascript,${encodeURIComponent(ASKER)}`],
    env: { PATH: process.env.PATH, HOME: dir, TMPDIR: process.env.TMPDIR, SIM_KEEPER: '1', SIM_PLACE_SHOTS_DRAW: '0', SOULS_CUTOVER_BINDING: join(dir, 'none.json') } });
  let said = ''; for (const s of [child.stdout, child.stderr]) s.on('data', (c) => { said += c; });
  const ended = new Promise((r) => child.once('exit', (code, signal) => r({ code, signal })));
  t.after(async () => { child.kill('SIGKILL'); await ended; rmSync(dir, { recursive: true, force: true }); });

  const heard = [], waiting = [];
  child.on('message', (m) => { heard.push(m); for (const w of waiting.splice(0)) w(); });
  const hear = async (is) => { for (;;) { const m = heard.find(is); if (m) return m; const done = await Promise.race([new Promise((r) => waiting.push(() => r(null))), ended]); assert.equal(done, null, `the launcher ended (${JSON.stringify(done)}):\n${said}`); } };
  let n = 0;
  const ask = (path, accept) => { const id = ++n; child.send({ t: 'ask', id, path, accept }); return hear((m) => m.t === 'answer' && m.id === id); };
  const tell = (message) => { const id = ++n; child.send({ ...message, id }); return hear((m) => m.t === `${message.t}-done` && m.id === id); };

  await hear((m) => m.t === 'ready');

  const health = await ask('/worlds/__sim/healthz');
  assert.equal(health.status, 200, said);
  const { ok, auth: signIn, worlds, running, maxWorlds } = JSON.parse(health.body);
  assert.deepEqual({ ok, signIn, worlds, running, maxWorlds }, { ok: true, signIn: 'clerk', worlds: 1, running: 0, maxWorlds: 60 });
  assert.match((await ask('/worlds/', 'text/html')).body, /home/);
  const list = JSON.parse((await ask('/worlds/__sim/worlds.json')).body);
  assert.deepEqual(list.worlds.map((w) => w.slug), ['once']);
  assert.equal(list.limits.maxWorlds, 60);
  assert.equal((await ask('/worlds/mars-assets/static-manifest.json')).body, '{"ok":true}');
  const once = await ask('/worlds/w/once/v1/world/souls');
  assert.equal(once.status, 503);
  assert.equal(JSON.parse(once.body).code, 'world.old-engine');

  // a release: the keeper that runs on the host asks each of these, whatever release it was started from
  const prepared = await tell({ t: 'prepare' });
  assert.deepEqual([prepared.ok, prepared.children], [true, []], JSON.stringify(prepared));
  child.send({ t: 'resume' });
  const taken = await tell({ t: 'take-over', canary: true });
  assert.deepEqual([taken.ok, taken.worlds, taken.canaryFailed], [true, {}, undefined], JSON.stringify(taken));
  assert.equal((await tell({ t: 'prepare' })).ok, true);
  child.send({ t: 'retire' });
  child.send({ t: 'exit' });
  assert.deepEqual(await ended, { code: 0, signal: null }, said);
});
