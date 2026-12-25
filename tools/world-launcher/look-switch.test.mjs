// A world's new look switched on or off without a release (look-switch.mjs): what the launcher tells the page, and what it does with a file it cannot use.
//   node --test tools/world-launcher/look-switch.test.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { openLauncher } from './launcher.mjs';
import { lookSwitch } from './look-switch.mjs';
import { testPort } from '../lib/test-port.ts';

const folder = (t) => { const dir = mkdtempSync(join(tmpdir(), 'look-switch-')); t.after(() => rmSync(dir, { recursive: true, force: true })); return dir; };
const UNUSABLE = /cannot be used .*every world follows its page's own default/;

test('no file, an empty, damaged or strange one: the page\'s own default, one line in the log, and never an error', (t) => {
  const file = join(folder(t), 'look.json'), said = []; let at = 0;
  const s = lookSwitch({ file, log: (l) => said.push(l), now: () => at }), of = (slug) => { at += 1001; return s.of(slug); };
  assert.deepEqual([of('eden'), of('eden')], [{}, {}]); assert.deepEqual(said, [], 'no file is the usual state: nothing to say');
  const good = () => { rmSync(file, { recursive: true, force: true }); writeFileSync(file, '{"eden":"off"}'); assert.deepEqual(of('eden'), { look: 'off' }); said.length = 0; };
  for (const text of ['', '{', '[]', 'null', '"off"', '7', `{"eden":"off","x":"${'x'.repeat(70_000)}"}`]) {
    good(); writeFileSync(file, text);
    assert.deepEqual([of('eden'), of('eden'), of('mars')], [{}, {}, {}], text.slice(0, 20)); assert.equal(said.length, 1, text.slice(0, 20)); assert.match(said[0], UNUSABLE);
  }
  good(); rmSync(file); mkdirSync(file); assert.deepEqual([of('eden'), of('eden')], [{}, {}], 'a folder in its place'); assert.equal(said.length, 1); assert.match(said[0], UNUSABLE);
  // saved so that only its owner may read it, then mended: the same file, size and time, and yet it counts again (root may read anything)
  if (process.getuid?.() !== 0) { good(); chmodSync(file, 0o000); assert.deepEqual([of('eden'), of('eden')], [{}, {}]); assert.equal(said.length, 1); assert.match(said[0], UNUSABLE); chmodSync(file, 0o644); assert.deepEqual(of('eden'), { look: 'off' }); }
  good(); rmSync(file); assert.deepEqual([of('eden'), of('eden')], [{}, {}]); assert.deepEqual([said.length, /is gone/.test(said[0])], [1, true]);
});

test('only on and off are taken, each world by its own name; the rest is left out and counted', (t) => {
  const file = join(folder(t), 'look.json'), said = [], s = lookSwitch({ file, log: (l) => said.push(l) });
  writeFileSync(file, JSON.stringify({ eden: 'off', mars: 'on', a: true, b: 'OFF', c: '</script><script>alert(1)</script>', d: { look: 'off' }, e: 'toString' }));
  assert.deepEqual(['eden', 'mars', 'a', 'b', 'c', 'd', 'e', 'nobody', 'constructor', '__proto__'].map((x) => s.of(x)), [{ look: 'off' }, { look: 'on' }, {}, {}, {}, {}, {}, {}, {}, {}]);
  assert.deepEqual(said, ['look switch: 2 world(s) named; 5 neither "on" nor "off", left out']);
});

test('the launcher\'s page says what the file says, follows a change without a restart, and is served whole whatever the file holds', async (t) => {
  const dir = folder(t), data = join(dir, 'data'), clientDir = join(dir, 'served'), routesFile = join(dir, 'routes.json'), webDir = join(dir, 'web'), file = join(dir, 'look.json');
  for (const d of [data, clientDir, webDir]) mkdirSync(d);
  writeFileSync(join(webDir, 'index.html'), '<!doctype html><html><head><title>Souls</title><link rel="canonical" href="https://x/"></head><body></body></html>');
  writeFileSync(join(data, 'worlds.json'), JSON.stringify({ schema: 'world-launcher-registry/1', legacyBases: ['/worlds'], worlds: [] }));
  const route = (slug) => ({ gateway: 'http://127.0.0.1:7312', stream: `/s/${slug}/`, canonical: true });
  writeFileSync(routesFile, JSON.stringify({ schema: 'souls/world-routes/1', worlds: { fresh: route('fresh'), other: route('other') } }));
  const said = [], P = await testPort(3);
  const launcher = await openLauncher({ port: P, range: [P + 1, P + 2], dataDir: data, webDir, eager: 0, base: '/', log: (l) => { if (/look switch/.test(l)) said.push(l); }, lookSwitchFile: file,
    cutoverBinding: { oldWorldId: 'eden-original-1', canonicalSlug: 'eden', routesFile, clientDir }, command: () => { throw Error('no old process in this test'); } });
  t.after(() => launcher.close());
  const page = async (slug) => { const r = await fetch(`http://127.0.0.1:${P}/w/${slug}/`, { headers: { accept: 'text/html' } }); assert.equal(r.status, 200); return r.text(); };
  const look = async (slug) => JSON.parse(/<script>window\.__simConfig=(\{.*?\})<\/script>/s.exec(await page(slug))[1]).look;
  const put = async (text) => { writeFileSync(file, text); await new Promise((r) => setTimeout(r, 1050)); };
  assert.equal(await look('fresh'), undefined, 'no file: the page\'s own default');
  await put('{"fresh":"off"}'); assert.deepEqual([await look('fresh'), await look('other')], ['off', undefined]);
  await put('{"fresh":"on","other":"off"}'); assert.deepEqual([await look('fresh'), await look('other')], ['on', 'off'], 'read again without a restart');
  await put('{"fresh":"</script><b>x","nobody":"off"}'); const html = await page('fresh');
  assert.ok(!html.includes('<b>x') && !html.includes('nobody'), 'nothing of the file reaches the page as text'); assert.equal(await look('fresh'), undefined);
  said.length = 0; await put('{"fresh":'); assert.equal(await look('fresh'), undefined); await page('other'); assert.equal(said.length, 1); assert.match(said[0], UNUSABLE);
});

test('the command writes one world, keeps the others, turns on only a world that is here, and always turns off', (t) => {
  const dir = folder(t), file = join(dir, 'look.json'), binding = join(dir, 'binding.json'), routesFile = join(dir, 'routes.json');
  writeFileSync(routesFile, JSON.stringify({ worlds: { fresh: {} } })); writeFileSync(join(dir, 'worlds.json'), JSON.stringify({ worlds: [{ slug: 'old' }] }));
  writeFileSync(binding, JSON.stringify({ schema: 'souls/cutover-binding/2', worlds: [{ canonicalSlug: 'eden', routesFile }] }));
  const args = (...a) => [new URL('./look-switch.mjs', import.meta.url).pathname, '--file', file, '--binding', binding, '--data', dir, ...a], run = (...a) => JSON.parse(execFileSync(process.execPath, args(...a), { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }));
  assert.deepEqual(run(), {}); assert.deepEqual(run('eden', 'off'), { eden: 'off' }); assert.equal(statSync(file).mode & 0o777, 0o644, 'the launcher, another user, can read it');
  assert.deepEqual(run('fresh', 'on'), { eden: 'off', fresh: 'on' }); assert.deepEqual(run('old', 'off'), { eden: 'off', fresh: 'on', old: 'off' });
  assert.deepEqual(run('eden', 'default'), { fresh: 'on', old: 'off' }); const kept = readFileSync(file, 'utf8');
  for (const [a, status] of [[['edne', 'on'], 1], [['eden', 'maybe'], 2], [['eden'], 2], [['</script>', 'off'], 2], [['__proto__', 'off'], 2]]) assert.equal(spawnSync(process.execPath, args(...a)).status, status, a.join(' '));
  assert.equal(readFileSync(file, 'utf8'), kept, 'a refusal writes nothing');
  const damaged = '{"fresh":"on","old":"off",}'; writeFileSync(file, damaged); const mended = spawnSync(process.execPath, args('eden', 'off'), { encoding: 'utf8' });
  assert.deepEqual([mended.status, JSON.parse(mended.stdout)], [0, { eden: 'off' }]); assert.match(mended.stderr, /\.damaged/); assert.equal(readFileSync(`${file}.damaged`, 'utf8'), damaged, 'what the others were set to is kept');
  // the way back does not hang on lists that may be damaged or gone: it is done, with a warning
  for (const spoil of [() => { writeFileSync(binding, '{'); writeFileSync(join(dir, 'worlds.json'), '{"worlds":7}'); }, () => writeFileSync(binding, '{"worlds":[null,7,{"canonicalSlug":"x","routesFile":7}]}'), () => { rmSync(binding); rmSync(join(dir, 'worlds.json')); rmSync(routesFile); }]) {
    spoil(); const off = spawnSync(process.execPath, args('mars', 'off'), { encoding: 'utf8' });
    assert.deepEqual([off.status, JSON.parse(off.stdout)], [0, { eden: 'off', mars: 'off' }]); assert.match(off.stderr, /^warning: no world "mars" found/);
    assert.equal(spawnSync(process.execPath, args('mars', 'on')).status, 1); assert.deepEqual(run('mars', 'default'), { eden: 'off' });
  }
});
