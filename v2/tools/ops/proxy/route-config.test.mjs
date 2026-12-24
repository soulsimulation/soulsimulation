// The file every world is reached by: its writers' lock when a writer dies, and its readers when the file is damaged.
// Real processes are killed and held between taking the lock and giving it back; no world runs.
import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { once } from 'node:events';
import { existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, readlinkSync, rmSync, unlinkSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { join } from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { worldRoutes } from '../../origin/world-routes.mjs';
import { cutoverFence } from '../../../../tools/world-launcher/cutover.mjs';
import { v2Switch } from '../../../../tools/world-launcher/v2-switch.mjs';
import { look, routesFile } from '../watch/look.mjs';
import { gone } from '../../../../tools/world-launcher/world-machines.mjs';
import { updateWorldRoute } from './route-config.mjs';

let dir;
before(() => { const scratch = fileURLToPath(new URL('../../../../.local/', import.meta.url)); mkdirSync(scratch, { recursive: true }); dir = mkdtempSync(join(scratch, 'route-config-')); });
after(() => rmSync(dir, { recursive: true, force: true }));

const row = (name, more = {}) => ({ gateway: 'http://127.0.0.1:1', stream: `/s/${name}/`, canonical: true, ...more });
const worldsOf = (file) => JSON.parse(readFileSync(file, 'utf8')).worlds;
const pause = (ms) => new Promise((r) => setTimeout(r, ms));
async function until(what, ms = 10_000) { for (const end = Date.now() + ms; !what();) { if (Date.now() > end) throw Error(`never: ${what}`); await pause(5); } }
/** A writer in its own process that writes `names`; with `signal`, it sends itself that signal once it holds the lock. */
function writer(file, names, signal) {
  const code = `import { lstatSync } from 'node:fs'; import { updateWorldRoute } from ${JSON.stringify(new URL('./route-config.mjs', import.meta.url).href)};
    const file = ${JSON.stringify(file)}; let sent = !${JSON.stringify(signal ?? null)};
    const held = () => { try { lstatSync(file + '.lock'); } catch { return false; } return true; };
    const see = () => { if (sent) return; if (held()) { sent = true; process.kill(process.pid, ${JSON.stringify(signal ?? 'SIGKILL')}); } setImmediate(see); }; see();
    await Promise.all(${JSON.stringify(names)}.map((n) => updateWorldRoute(file, n, { gateway: 'http://127.0.0.1:1', stream: '/s/' + n + '/', canonical: true })));`;
  const child = spawn(process.execPath, ['--input-type=module', '-e', code], { stdio: ['ignore', 'ignore', 'pipe'] });
  child.said = ''; child.stderr.on('data', (d) => { child.said += d; }); child.ended = once(child, 'close');
  return child;
}
/** What this process says on stderr while `run` runs. */
async function heard(run) {
  const lines = [], was = console.error; console.error = (...a) => lines.push(a.join(' '));
  try { await run(); } finally { console.error = was; }
  return lines;
}

test('a writer killed while it holds the lock: the next ones take it over once, say so, and lose no row', async () => {
  const file = join(dir, 'killed.json');
  await updateWorldRoute(file, 'eden', row('eden'));
  const dead = writer(file, ['never'], 'SIGKILL'); await dead.ended;
  const held = JSON.parse(readlinkSync(`${file}.lock`));
  assert.equal(held.pid, dead.pid, 'the lock it left names it');
  const names = [1, 2, 3, 4].map((i) => [1, 2, 3].map((k) => `w${i}-${k}`)), others = names.map((n) => writer(file, n));
  await Promise.all(others.map((o) => o.ended));
  for (const o of others) assert.equal(o.exitCode, 0, o.said);
  assert.deepEqual(Object.keys(worldsOf(file)).filter((n) => n !== 'never').sort(), ['eden', ...names.flat()].sort());
  assert.equal(others.map((o) => o.said).join('').match(/taken over from a writer that is gone/g).length, 1, 'by one of them, once');
  assert.match(others.map((o) => o.said).join(''), new RegExp(`pid ${dead.pid}`));
  assert.deepEqual(readdirSync(dir).filter((n) => n.startsWith('killed.json')).sort(), ['killed.json', 'killed.json.before'], 'no lock and no half-written file left');
});

test('a living writer\'s lock is never taken, however long it holds it', async () => {
  const file = join(dir, 'living.json');
  await updateWorldRoute(file, 'eden', row('eden'));
  const slow = writer(file, ['slow'], 'SIGSTOP');
  try {
    await until(() => existsSync(file) && (() => { try { return lstatSync(`${file}.lock`); } catch { return null; } })());
    await pause(100);
    await assert.rejects(updateWorldRoute(file, 'garden', row('garden')), /world-route-update-busy/);
    assert.equal(JSON.parse(readlinkSync(`${file}.lock`)).pid, slow.pid);
  } finally { slow.kill('SIGCONT'); }
  await slow.ended; assert.equal(slow.exitCode, 0, slow.said);
  await updateWorldRoute(file, 'garden', row('garden'));
  assert.deepEqual(Object.keys(worldsOf(file)).sort(), ['eden', 'garden', 'slow']);
});

test('an owner is gone only when that is sure; what cannot be told is a living one', () => {
  const me = { pid: 9, boot: 'b1', ns: 'n1', machine: 'm1' }, dead = { alive: () => false, started: () => null }, living = { alive: () => true, started: () => '100' };
  const words = (o) => JSON.stringify({ pid: 7, start: '100', boot: 'b1', ns: 'n1', machine: 'm1', at: 1, id: 'x', ...o });
  assert.equal(gone(words(), me, dead), true, 'no such process');
  assert.equal(gone(words(), me, living), false, 'the same process');
  assert.equal(gone(words({ start: '50' }), me, living), true, 'its pid is another process\'s now');
  assert.equal(gone(words(), me, { alive: () => true, started: () => null }), false, 'there, and hidden from this user');
  assert.equal(gone(words({ boot: 'b0' }), me, living), true, 'the machine started again since');
  assert.equal(gone(words({ boot: 'b0', machine: 'm2' }), me, dead), false, 'another machine: its processes are not seen here');
  assert.equal(gone(words({ ns: 'n2' }), me, dead), false, 'another container: its pids are not these');
  assert.equal(gone(words(), { ...me, boot: null }, dead), false, 'this boot is not known');
  for (const w of ['', '{', '7', 'null', '/some/path', words({ pid: 0 }), words({ boot: null }), words({ ns: null })]) assert.equal(gone(w, me, dead), false, w);
  assert.equal(gone(JSON.stringify({ pid: process.pid, boot: me.boot, ns: me.ns }), me), false, 'asked of the system: this process');
});

test('a folder an older writer left is refused, not taken, and the look tells its age', async () => {
  const file = join(dir, 'old.json');
  await updateWorldRoute(file, 'eden', row('eden'));
  mkdirSync(`${file}.lock`);
  await assert.rejects(updateWorldRoute(file, 'garden', row('garden')), /world-route-update-busy/);
  assert.deepEqual({ ...routesFile(file, Date.now() + 600_000).lock, age_ms: null }, { age_ms: null, pid: null });
  assert.ok(routesFile(file, Date.now() + 600_000).lock.age_ms >= 599_000);
  rmSync(`${file}.lock`, { recursive: true });
});

test('the table before each change stays beside it; a lost or a bad table is never written over', async () => {
  const file = join(dir, 'before.json');
  await assert.rejects(updateWorldRoute(file, 'eden', row('eden'), { begin: false }), /world-routes-missing/, 'the caller knows of other worlds');
  await updateWorldRoute(file, 'eden', row('eden'));
  assert.equal(existsSync(`${file}.before`), false, 'there was none');
  const first = readFileSync(file, 'utf8');
  await updateWorldRoute(file, 'garden', row('garden'));
  assert.equal(readFileSync(`${file}.before`, 'utf8'), first);
  // a bad row: refused, and what is kept beside the file is still the last good one
  const bad = JSON.stringify({ schema: 'souls/world-routes/1', worlds: { ...worldsOf(file), broken: { stream: 7 } } });
  writeFileSync(file, bad);
  await assert.rejects(updateWorldRoute(file, 'third', row('third')), /world-routing-unconfigured/);
  assert.equal(readFileSync(file, 'utf8'), bad, 'the bad row is not dropped in silence'); assert.equal(readFileSync(`${file}.before`, 'utf8'), first);
  unlinkSync(file);
  await assert.rejects(updateWorldRoute(file, 'third', row('third')), /world-routes-missing/);
  assert.equal(existsSync(file), false); assert.equal(existsSync(`${file}.lock`), false);
  // the switch of an old world's page writes the table too, and refuses alike; with none ever there it begins one
  for (const n of ['replica.js', 'replica_bg.wasm', 'soul-client.json', 'bodies.json']) writeFileSync(join(dir, n), '{}');
  const binding = join(dir, 'binding.json'), turn = (routes) => v2Switch({ binding, slug: 'eden', stream: '/s/eden/', routes, client: dir, staticDir: join(dir, 'static'), bodies: dir, unit: false });
  assert.throws(() => turn(file), /v2-switch.routes-missing/); assert.equal(existsSync(file), false);
  turn(join(dir, 'first.json')); assert.deepEqual(Object.keys(worldsOf(join(dir, 'first.json'))), ['eden']);
  const lost = join(dir, 'first.json'); writeFileSync(`${lost}.before`, first); unlinkSync(lost);
  assert.throws(() => v2Switch({ binding, slug: 'eden', back: true }), /v2-switch.routes-missing/, 'and so does its way back'); assert.equal(existsSync(lost), false);
});

test('the switch of an old world\'s page takes the writers\' lock: it loses no row, waits for a living writer and refuses, and begins no table where a world is bound', async () => {
  const file = join(dir, 'switched.json'), binding = join(dir, 'switched-binding.json');
  for (const n of ['replica.js', 'replica_bg.wasm', 'bodies.json']) writeFileSync(join(dir, n), '{}');
  const command = (...args) => { const c = spawn(process.execPath, [fileURLToPath(new URL('../../../../tools/world-launcher/v2-switch.mjs', import.meta.url)), '--binding', binding, '--no-unit', ...args], { stdio: ['ignore', 'pipe', 'pipe'] });
    c.said = ''; c.stdout.on('data', (d) => { c.said += d; }); c.stderr.on('data', (d) => { c.said += d; }); c.ended = once(c, 'close'); return c; };
  const on = (slug) => command('--slug', slug, '--stream', `/s/${slug}/`, '--routes', file, '--client', dir, '--static', join(dir, `static-${slug}`), '--bodies', dir);
  // rows as placed: the switch adds none by itself that a writer would refuse to publish beside
  await updateWorldRoute(file, 'garden', row('garden')); await updateWorldRoute(file, 'eden', row('eden', { canonical: false }));
  const names = [1, 2].map((i) => [1, 2, 3, 4].map((k) => `v${i}-${k}`));
  const all = [on('eden'), ...names.map((n) => writer(file, n))]; await Promise.all(all.map((c) => c.ended));
  for (const c of all) assert.equal(c.exitCode, 0, c.said);
  assert.deepEqual(Object.keys(worldsOf(file)).sort(), ['eden', 'garden', ...names.flat()].sort()); assert.equal(worldsOf(file).eden.canonical, true);
  // a writer that lives and holds the lock
  const slow = writer(file, ['slow'], 'SIGSTOP');
  try {
    await until(() => { try { return lstatSync(`${file}.lock`); } catch { return null; } });
    await pause(100); const table = readFileSync(file, 'utf8'), back = command('--back'); await back.ended;
    assert.equal(back.exitCode, 1); assert.match(back.said, /world-route-update-busy/); assert.equal(readFileSync(file, 'utf8'), table);
  } finally { slow.kill('SIGCONT'); }
  await slow.ended; assert.equal(slow.exitCode, 0, slow.said);
  const was = readFileSync(file, 'utf8'), back = command('--back'); await back.ended; assert.equal(back.exitCode, 0, back.said);
  assert.equal(worldsOf(file).eden.canonical, false); assert.equal(readFileSync(`${file}.before`, 'utf8'), was, 'and keeps the table as it was');
  // the table lost, with no copy of it yet: the bound world's own switch begins none either (garden was only placed)
  rmSync(file); rmSync(`${file}.before`); const bound = readFileSync(binding, 'utf8');
  for (const again of [on('eden'), on('meadow'), command('--back')]) { await again.ended; assert.equal(again.exitCode, 1); assert.match(again.said, /v2-switch.routes-missing/); }
  assert.equal(existsSync(file), false); assert.equal(readFileSync(binding, 'utf8'), bound, 'nothing written'); assert.equal(existsSync(`${file}.lock`), false);
});

test('the origin: good, then cut, empty, missing, then one bad row: the good worlds answer 200 throughout', async () => {
  const file = join(dir, 'origin.json'), write = (worlds) => writeFileSync(file, JSON.stringify({ schema: 'souls/world-routes/1', worlds }));
  const worlds = worldRoutes(file, join(dir, 'no-machines.json'));
  const server = createServer((req, res) => { if (!worlds.handle(req, res)) res.writeHead(404).end(); });
  await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
  const ask = async (world) => (await fetch(`http://127.0.0.1:${server.address().port}/w/${world}/v1/bootstrap`)).status;
  try {
    const said = await heard(async () => {
      assert.equal(await ask('eden'), 503, 'no table yet: refused as before, not `no such world`');
      write({ eden: row('eden'), garden: row('garden'), gone: row('gone', { archived: true }) });
      assert.deepEqual([await ask('eden'), await ask('garden'), await ask('gone'), await ask('nobody')], [200, 200, 410, 404]);
      for (const damage of [() => writeFileSync(file, readFileSync(file, 'utf8').slice(0, 90)), () => writeFileSync(file, ''), () => writeFileSync(file, '{"schema":"other"}'), () => unlinkSync(file)]) {
        damage();
        assert.deepEqual([await ask('eden'), await ask('garden'), await ask('gone'), await ask('nobody')], [200, 200, 410, 404], `${damage}`);
      }
      // a table that reads again rules at once: garden's row is bad and is not filled from the kept one; gone stays gone
      write({ eden: row('eden'), garden: { ...row('garden'), gateway: 'https://elsewhere.example' }, gone: row('gone', { archived: true }) });
      assert.deepEqual([await ask('eden'), await ask('garden'), await ask('gone')], [200, 503, 410]);
      write({ eden: row('eden', { archived: true }) });
      assert.deepEqual([await ask('eden'), await ask('garden')], [410, 404], 'never beside a good table');
    });
    assert.equal(said.filter((l) => /cannot be read/.test(l)).length, 2, `once when it began, before and after the first table: ${said.join('\n')}`);
    assert.equal(said.filter((l) => /reads again/.test(l)).length, 2);
  } finally { server.close(); }
});

test('the launcher\'s list keeps both worlds while the file is cut; with none ever read it says so, not `no worlds`', () => {
  const file = join(dir, 'launcher.json'), logged = [];
  const make = () => cutoverFence({ binding: { oldWorldId: 'old', canonicalSlug: 'old', routesFile: file, clientDir: dir }, log: (l) => logged.push(l) });
  const good = JSON.stringify({ schema: 'souls/world-routes/1', worlds: { eden: row('eden'), garden: row('garden'), gone: row('gone', { archived: true }) } });
  writeFileSync(file, good.slice(0, 80));
  const cold = make(); assert.equal(cold.unread(), true); assert.deepEqual(cold.routeOnly(), []);
  writeFileSync(file, good);
  assert.equal(cold.unread(), false); assert.deepEqual(cold.routeOnly(), ['eden', 'garden']);
  writeFileSync(file, good.slice(0, 80));
  assert.deepEqual(cold.routeOnly(), ['eden', 'garden']); assert.deepEqual(cold.archived(), ['gone']); assert.equal(cold.unread(), false);
  assert.equal(logged.filter((l) => /cannot be read/.test(l)).length, 2);
  writeFileSync(file, JSON.stringify({ schema: 'souls/world-routes/1', worlds: { eden: row('eden'), garden: 7 } }));
  assert.deepEqual(cold.routeOnly(), ['eden'], 'a bad row costs its own world');
});

test('the look tells of a file that cannot be read, of bad rows by their number, and of a held lock', async () => {
  const file = join(dir, 'look.json');
  assert.equal(routesFile(file), null, 'no routes on this machine');
  await updateWorldRoute(file, 'eden', row('eden')); await updateWorldRoute(file, 'garden', row('garden'));
  assert.deepEqual(routesFile(file), { file: null, bad_rows: 0, lock: null });
  writeFileSync(file, JSON.stringify({ schema: 'souls/world-routes/1', worlds: { eden: row('eden'), garden: { stream: 7 } } }));
  assert.equal(routesFile(file).bad_rows, 1);
  writeFileSync(file, '{"sch'); assert.equal(routesFile(file).file, 'cut or damaged');
  unlinkSync(file); assert.equal(routesFile(file).file, 'missing');
  assert.deepEqual((await look(join(dir, 'no-worlds'), { routes: file, mark: false, pause: async () => {}, systemctl: null, statfs: () => { throw Error('none'); } })).routes, { file: 'missing', bad_rows: 0, lock: null });
});

test('beside 0.197\'s origin, as a move back to it leaves them until its placement has run, the placing, archiving and host programs load and write the table; so do 0.197\'s beside this origin', (t) => {
  const repo = fileURLToPath(new URL('../../../../', import.meta.url)), was = '5273d9e3dad3f52667ef3ba0e2769a3de75eda2a'; // v0.197
  const git = (...args) => execFileSync('git', ['-C', repo, ...args], { maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'ignore'] });
  try { git('cat-file', '-e', `${was}^{commit}`); } catch { if (process.env.CI) throw Error('the checkout does not hold v0.197'); return t.skip('this clone does not hold v0.197'); }
  const old = join(dir, 'v0.197'); mkdirSync(old);
  execFileSync('tar', ['-xf', '-', '-C', old], { input: git('archive', was, 'v2/tools/ops', 'v2/tools/origin', 'v2/client/served', 'tools/world-launcher', 'tools/lib') });
  for (const [name, ops, origin] of [['back', repo, old], ['forward', old, repo]]) {
    const lib = join(dir, name); mkdirSync(lib);
    for (const [part, from] of [['ops', ops], ['origin', origin]]) execFileSync('bash', [join(from, 'v2/tools/ops/install.sh'), part, join(lib, part)], { stdio: 'pipe' });
    const file = join(lib, 'worlds.json');
    execFileSync(process.execPath, ['--input-type=module', '-e', `for (const f of ['place-created-world', 'archive-world', 'host-agent/host']) await import(${JSON.stringify(lib)} + '/ops/' + f + '.mjs');
      const { updateWorldRoute } = await import(${JSON.stringify(lib)} + '/ops/proxy/route-config.mjs');
      for (const w of ['eden', 'garden']) await updateWorldRoute(${JSON.stringify(file)}, w, { gateway: 'http://127.0.0.1:7401', stream: '/s/' + w + '/', canonical: true });`], { stdio: 'pipe' });
    assert.deepEqual(Object.keys(worldsOf(file)), ['eden', 'garden'], name); assert.equal(existsSync(`${file}.lock`), false, name);
  }
});
