// #10888: a copy that stays, let at by another engine, and the way back, with a stand-in for the engine's programs.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, readlinkSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';
import { aside, back, copies, engineOf, goOn, kept, settle, well } from './before.mjs';
import { engineKey } from './engine-build.mjs';
import { note, noted } from './stays.mjs';

const BEFORE = join(import.meta.dirname, 'before.mjs'), tops = [];
after(() => { for (const d of tops) rmSync(d, { recursive: true, force: true }); });
const put = (f, what) => { mkdirSync(join(f, '..'), { recursive: true }); writeFileSync(f, what); };
const own = (n, more = {}) => ({ hash: `hash ${n}`, name: `your build of ${n}`, kit: null, commit: n, changed: 0, bin: `/none/${n}/bin`, pkg: `/none/${n}/pkg`, ...more });
const kit = (n) => own(n, { name: `kit ${n}`, kit: n, commit: null });
/** A world's folder that `engine` ran last. */
function world(engine = own('aaa')) {
  const top = mkdtempSync(join(tmpdir(), 'souls-before.')), d = join(top, 'my world');
  tops.push(top);
  for (const [f, what] of [['copy', 'pond-village\n'], ['world/world.json', '{"n":1}'], ['world/log/0', 'one'], ['accounts.sqlite', 'accounts one'], ['store/x/1', 'past'], ['logs/worldd.log', 'log'], ['tmp/x', 'x'], ['client/soul.mjs', 'x'], ['pids', '']]) put(join(d, f), what);
  put(join(d, 'stays'), JSON.stringify({ port: 7480 }));
  if (engine) note(d, { ...noted(d), engine });
  return d;
}
const RUNS = ['logs', 'tmp', 'client', 'pids', 'run'];
const files = (d, at = '') => readdirSync(join(d, at), { withFileTypes: true }).flatMap((e) => (!at && RUNS.includes(e.name) ? [] : e.isDirectory() ? files(d, join(at, e.name)) : [`${join(at, e.name)}: ${readFileSync(join(d, at, e.name), 'utf8')}`])).sort();
/** What an engine does to a folder that it then refuses, or runs. */
const touch = (d) => { put(join(d, 'world/world.json'), '{"n":2}'); put(join(d, 'world/log/1'), 'two'); put(join(d, 'accounts.sqlite'), 'accounts two'); put(join(d, 'logs/worldd.log'), 'cannot read it'); };
const lying = (d) => (existsSync(`${d}.before`) ? readdirSync(`${d}.before`).sort() : []);

test('the engine of the last start gets the folder as it is, and nothing is written beside it', async () => {
  const d = world(), was = files(d);
  assert.equal(await settle(d), '');
  assert.equal(aside(d, own('aaa')), '');
  well(d, own('aaa'));
  assert.deepEqual([files(d), lying(d)], [was, []]);
  assert.equal(await settle(join(d, 'none/yet')), '', 'nor of a folder still to be made');
});

test('a socket or a pipe a killed program left in the world is not in the copy, a link is, as it was', () => {
  const d = world();
  assert.equal(spawnSync('mkfifo', [join(d, 'world/ctl.sock')]).status, 0);
  symlinkSync(join(d, 'world/log'), join(d, 'world/link'));
  aside(d, own('bbb'));
  const c = join(`${d}.before`, copies(d)[0].name, 'world');
  assert.deepEqual([readdirSync(c), readlinkSync(join(c, 'link'))], [['link', 'log', 'world.json'], join(d, 'world/log')]);
});

test('an engine that writes into the folder and then refuses it leaves it as it was, and what it did is kept', async () => {
  const d = world(), was = files(d);
  assert.match(aside(d, own('bbb')), /^your build of bbb; the last time your build of aaa\. The world as it was is kept: .*1-build-aaa, /);
  assert.deepEqual(files(join(`${d}.before`, '1-build-aaa')), was);
  assert.deepEqual(readdirSync(join(`${d}.before`, '1-build-aaa')).filter((f) => RUNS.includes(f)), [], 'what is of one run is not in the copy');
  touch(d);
  const said = await settle(d, 'checkpoint-none-good');
  assert.match(said, /^your build of bbb cannot open this world: checkpoint-none-good\n  The folder is as it was; .*2-build-bbb-tried\n  To go on with your build of aaa: git checkout aaa && v2\/tools\/dev\/run\.sh --dir '/);
  assert.deepEqual(files(d), was);
  assert.deepEqual(lying(d), ['2-build-bbb-tried', '2-build-bbb-tried.json']);
  assert.equal(readFileSync(join(`${d}.before`, '2-build-bbb-tried/logs/worldd.log'), 'utf8'), 'cannot read it');
  assert.equal(await settle(d), '', 'once');
  aside(d, own('ccc')); touch(d); await settle(d, 'no');
  assert.deepEqual(copies(d).map((c) => c.name), ['4-build-ccc-tried'], 'of what was tried the newest is kept');
  assert.deepEqual(files(d), was);
});

test('a start that ended for another reason puts the world back too, and does not blame the engine', async () => {
  const d = world(null), was = files(d);
  assert.match(aside(d, own('bbb')), /the last time an engine it has no note of/, 'a folder with no note counts as another engine\'s');
  touch(d);
  const said = await settle(d);
  assert.match(said, /^the world had not opened with your build of bbb when that start ended\n/);
  assert.doesNotMatch(said, /cannot open/);
  assert.deepEqual(files(d), was);
});

test('an engine that opened the world has it; between own builds one copy a day is kept, and a kit\'s always', () => {
  const d = world();
  const next = (e) => { const said = aside(d, e); well(d, e); assert.equal(noted(d).engine.hash, e.hash); return said; };
  next(own('bbb'));
  assert.match(next(own('ccc')), /one of today is there already/);
  assert.deepEqual(copies(d).map((c) => c.name), ['1-build-aaa']);
  next(kit('2.50')); next(own('ddd')); next(kit('2.51'));
  assert.deepEqual(copies(d).map((c) => c.engine.name), ['your build of aaa', 'your build of ccc', 'kit 2.50', 'your build of ddd']);
  assert.ok(!lying(d).includes('note'));
});

test('--back says what there is, puts one in the folder\'s place, keeps the other, and says how to go on', async () => {
  const d = world(), was = files(d);
  assert.match(await back(d), /^there is no world from before/);
  aside(d, own('bbb')); well(d, own('bbb')); touch(d);
  const newer = files(d);
  assert.match(await back(d), /\n  1  .*, last run by your build of aaa, .*; to go through the time since then may take it .*\n.*--back <number>$/);
  await assert.rejects(back(d, 9), /there is no world number 9; there are:\n  1 /);
  const said = await back(d, '1');
  assert.match(said, /that world is kept, as number 2, in .*2-build-bbb\n.*\n  It was last run by your build of aaa\. To go on with that: git checkout aaa && /);
  assert.deepEqual(files(d), was);
  assert.deepEqual(files(join(`${d}.before`, '2-build-bbb')), newer);
  await back(d, 2);
  assert.deepEqual([files(d), copies(d).map((c) => c.name)], [newer, ['3-build-aaa']], 'and there again');
});

test('a world that runs is left alone by both', async () => {
  const d = world();
  aside(d, own('bbb'));
  touch(d);
  const { began } = await import('./copy.mjs'), now = files(d);
  writeFileSync(join(d, 'run'), JSON.stringify({ pid: process.ppid, began: began(process.ppid) }));
  assert.equal(await settle(d), '');
  await assert.rejects(back(d, 1), /runs: stop it first/);
  assert.deepEqual(files(d), now);
});

test('without room for a copy the engine is not let at the world', () => {
  const d = world(), b = `${d}.before`;
  let asked = 0;
  const go = () => aside(d, own('bbb'), () => { asked++; return 10; });
  // where files share their bytes a copy takes no room, and none is asked for
  try { go(); assert.equal(asked, 0); } catch (e) { assert.match(e.message, /needs .* free: make room, or go on with the last one: git checkout aaa/); assert.ok(!existsSync(join(b, 'note'))); }
});

test('the copy made before a try, deleted by a person since: said, and the folder left as it is', async () => {
  const d = world();
  aside(d, own('bbb')); touch(d);
  const now = files(d);
  rmSync(join(`${d}.before`, '1-build-aaa'), { recursive: true });
  assert.match(await settle(d), /is not there any more: the folder is as that start left it$/);
  assert.deepEqual([files(d), await settle(d)], [now, '']);
});

/** Runs `code` in a process that is killed, as by kill -9, just before its `n`th change of a name or removal. → whether it was */
function killed(code, n) {
  const hook = `import fs from 'node:fs'; import { syncBuiltinESMExports } from 'node:module'; let n = 0;
    for (const f of ['renameSync', 'rmSync', 'cpSync']) { const was = fs[f]; fs[f] = (...a) => { if (++n === ${n}) process.kill(process.pid, 'SIGKILL'); return was(...a); }; }
    syncBuiltinESMExports();`;
  const r = spawnSync(process.execPath, ['--import', `data:text/javascript,${encodeURIComponent(hook)}`, '--input-type=module', '-e', `import { aside, back, settle, well } from ${JSON.stringify(BEFORE)};\n${code}`], { encoding: 'utf8' });
  assert.ok(r.signal === 'SIGKILL' || r.status === 0, r.stderr);
  return r.signal === 'SIGKILL';
}
const all = (n, least) => assert.ok(n > least, `only ${n - 1} places to be killed at`);

test('killed at any moment, the next start finds the world whole: as it was, or as the engine that opened it left it', async () => {
  const B = JSON.stringify(own('bbb'));
  let n = 1;
  for (; ; n++) {   // while the copy is made
    const d = world(), was = files(d), D = JSON.stringify(d), hit = killed(`aside(${D}, ${B});`, n);
    await settle(d);
    assert.deepEqual(files(d), was, `making the copy, ${n}`);
    for (const c of copies(d)) assert.deepEqual(files(join(`${d}.before`, c.name)), was, `a copy that is listed is whole, ${n}`);
    if (!hit) break;
  }
  all(n, 4);
  for (n = 1; ; n++) {   // while a refused world is put back
    const d = world(), was = files(d);
    aside(d, own('bbb')); touch(d);
    const tried = files(d), hit = killed(`await settle(${JSON.stringify(d)}, 'no');`, n);
    await settle(d);
    assert.deepEqual(files(d), was, `putting it back, ${n}`);
    assert.deepEqual(copies(d).map((c) => files(join(`${d}.before`, c.name))), [tried], `what was tried is kept, ${n}`);
    assert.ok(!existsSync(join(`${d}.before`, 'note')) && !existsSync(join(d, 'run')), `nothing is left under way, ${n}`);
    if (!hit) break;
  }
  all(n, 6);
  for (n = 1; ; n++) {   // while a person's copy is put in its place
    const d = world(), was = files(d);
    aside(d, own('bbb')); well(d, own('bbb')); touch(d);
    const newer = files(d), hit = killed(`await back(${JSON.stringify(d)}, 1);`, n);
    await settle(d);
    const both = [files(d), ...copies(d).map((c) => files(join(`${d}.before`, c.name)))];
    assert.equal(both.length, 2, `both are there, ${n}`);
    assert.ok([[was, newer], [newer, was]].some((x) => JSON.stringify(x) === JSON.stringify(both)), `both are whole, ${n}`);
    if (!hit) { assert.deepEqual(both[0], was); break; }
  }
  all(n, 5);
  for (n = 1; ; n++) {   // while it is noted that the world has opened
    const d = world();
    aside(d, own('bbb')); well(d, own('bbb')); aside(d, own('ccc')); touch(d);
    const now = files(d).filter((f) => !f.startsWith('stays')), hit = killed(`well(${JSON.stringify(d)}, ${JSON.stringify(own('ccc'))});`, n);
    await settle(d);
    if (noted(d).engine.commit === 'ccc') assert.deepEqual(files(d).filter((f) => !f.startsWith('stays')), now, `it has opened, ${n}`);
    else assert.match(files(d).join('\n'), /"n":1/, `it had not been noted, ${n}`);
    for (const c of copies(d)) assert.ok(existsSync(join(`${d}.before`, c.name, 'world/world.json')), `a copy that is listed is whole, ${n}`);
    if (!hit) { assert.deepEqual(copies(d).map((c) => c.name), ['1-build-aaa']); break; }
  }
  all(n, 2);
});

test('--back counts from when that world last ran, not from when its copy was made', async () => {
  const d = world();
  put(join(d, 'world/health.json'), JSON.stringify({ at_unix_ms: Date.now() - 4 * 24 * 3_600_000 }));
  aside(d, own('bbb')); well(d, own('bbb'));
  assert.match(await back(d), /may take it 38 min$/m);
  const c = join(`${d}.before`, copies(d)[0].name, 'world/health.json'), was = readFileSync(c, 'utf8');
  writeFileSync(c, JSON.stringify({ at_unix_ms: Date.now() - 5 * 60_000, clock: { ahead_ms: -8 * 3_600_000 } }));
  assert.match(await back(d), /may take it 3 min$/m, 'and what it stood behind then');
  writeFileSync(c, was);
  assert.match(await back(d, 1), /as it was 96 h ago\..*\n.* may take 38 min\. A page that is still open shows the other world until you load it again\n/);
});

test('an engine is known by all its programs, and started from where no later build replaces them', () => {
  const top = realpathSync(mkdtempSync(join(tmpdir(), 'souls-before.'))), bin = join(top, 'target/release'), pkg = join(top, 'target/wasm-load/pkg'), WRITE = ['worldd', 'gatewayd', 'directoryd', 'register-world'];
  tops.push(top);
  const builds = process.env.SOULS_ENGINE_BUILDS, shared = join(top, 'my builds'), checkout = join(import.meta.dirname, '../../..');
  process.env.SOULS_ENGINE_BUILDS = shared;
  try {
    for (const p of WRITE) for (const at of [bin, join(shared, 'key-1/bin')]) put(join(at, p), p);
    for (const at of [pkg, join(shared, 'key-1/pkg')]) put(join(at, 'replica.js'), '');
    const alone = engineOf(bin, pkg);
    assert.deepEqual([alone.name, alone.kit, alone.commit, alone.bin], [`the programs in ${bin}`, null, null, bin]);
    for (const p of WRITE) { put(join(bin, p), 'of another day'); assert.notEqual(engineOf(bin, pkg).hash, alone.hash, p); put(join(bin, p), p); }
    put(join(top, 'target/engine-build.key'), 'key-1\n');
    put(join(shared, 'key-1/key.json'), '{"key":"key-1","kit":"2.50"}');
    const at = { bin: join(shared, 'key-1/bin'), pkg: join(shared, 'key-1/pkg') };
    assert.deepEqual(kept(bin, pkg), at);
    assert.deepEqual(kept(bin, join(top, 'mine')), { bin: at.bin, pkg: join(top, 'mine') }, 'a package named by hand stays');
    for (const e of [engineOf(bin, pkg), engineOf(at.bin, at.pkg)]) assert.deepEqual([e.name, e.kit, e.bin, e.hash], ['kit 2.50', '2.50', at.bin, alone.hash], 'a kit is one wherever it is started from');
    put(join(shared, 'key-1/key.json'), '{"key":"key-1"}');
    assert.equal(engineOf(bin, pkg).commit, null, 'a build of other sources than this checkout\'s has no commit here');
    put(join(shared, 'key-1/key.json'), JSON.stringify({ key: engineKey(checkout) }));
    assert.match(engineOf(bin, pkg).name, /^your build of [0-9a-f]{10}( and \d+ changed file\(s\))?$/);
    put(join(bin, 'worldd'), 'built since, and not shared');
    assert.deepEqual(kept(bin, pkg), { bin, pkg }, 'other programs than the shared ones are run where they are');
    const said = goOn('/tmp/a b', { ...own('x'), ...at });
    assert.equal(said, `V2_BIN='${at.bin}' V2_REPLICA_PKG='${at.pkg}' v2/tools/dev/run.sh --dir '/tmp/a b'`);
  } finally { if (builds === undefined) delete process.env.SOULS_ENGINE_BUILDS; else process.env.SOULS_ENGINE_BUILDS = builds; }
});
