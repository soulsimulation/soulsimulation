// #9623: what ends a copy, thrown away or one that stays (#10887), with stand-ins for its programs (the real ones:
// copy.smoke.mjs).
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';
import { began, clean, end, holder, rules, running, script, watch } from './copy.mjs';
import { fresh, keyOf, record } from './copy-page.mjs';
import { kept, leftWords, readExport, takeModels } from './export-file.mjs';
import { at, born, hold, past, weighs } from './stays.mjs';

const COPY = join(import.meta.dirname, 'copy.mjs'), STAYS = join(import.meta.dirname, 'stays.mjs'), RUN = join(import.meta.dirname, 'run.sh');
const mine = [], folders = [];
after(() => { for (const p of mine) p.kill('SIGKILL'); for (const d of folders) rmSync(d, { recursive: true, force: true }); });
const ended = (p) => p.exitCode !== null || p.signalCode !== null;
const until = async (what, ok, ms = 20_000) => { for (const end = Date.now() + ms; !ok();) { assert.ok(Date.now() < end, what); await new Promise((r) => setTimeout(r, 50)); } };
/** A stand-in program: its command line holds `word`; `deaf` ignores a SIGTERM. Resolved once it runs. */
async function program(word, deaf = false) {
  const p = spawn(process.execPath, ['-e', `${deaf ? 'process.on("SIGTERM", () => {});' : ''}console.log("up");setInterval(() => {}, 1000)`, word], { stdio: ['ignore', 'pipe', 'ignore'] });
  mine.push(p);
  await new Promise((ok) => p.stdout.once('data', ok));
  return p;
}
function folder() {
  const d = mkdtempSync(join(tmpdir(), 'souls-copy.'));
  folders.push(d);
  writeFileSync(join(d, 'copy'), 'pond-village\n');
  return d;
}

test('clean ends the programs of the copy, one that ignores being asked and its Soul\'s client too, and nothing else', async () => {
  const d = folder(), lock = join(d, 'home/.souls/souls/s_1-0/runtime');
  const [asked, deaf, client, reused, unlisted] = [await program(join(d, 'world')), await program(join(d, 'w.sock'), true), await program(join(d, 'home/.souls')), await program('another'), await program(join(d, 'logs/x'))];
  writeFileSync(join(d, 'pids'), `${asked.pid}\n${deaf.pid}\n${reused.pid}\n1\n\n`);
  mkdirSync(lock, { recursive: true });
  writeFileSync(join(lock, 'daemon.lock'), JSON.stringify({ pid: client.pid }));
  assert.deepEqual(running(d).sort(), [asked.pid, deaf.pid, client.pid].sort());
  await clean(d, { graceMs: 500 });
  await until('the copy\'s programs end', () => [asked, deaf, client].every(ended));
  assert.deepEqual([asked.signalCode, deaf.signalCode, client.signalCode], ['SIGTERM', 'SIGKILL', 'SIGTERM']);
  assert.ok(!ended(reused), 'an id now another program\'s is left alone');
  assert.ok(!ended(unlisted), 'a program that only names the folder is left alone');
  assert.ok(!existsSync(d));
});

test('clean refuses a folder that is not a copy\'s', async () => {
  const plain = mkdtempSync(join(tmpdir(), 'kept-')), unmarked = mkdtempSync(join(tmpdir(), 'souls-copy.'));
  folders.push(plain, unmarked);
  writeFileSync(join(plain, 'copy'), 'pond-village\n');
  for (const d of [plain, unmarked]) { await assert.rejects(clean(d), /is not a copy's folder/); assert.ok(existsSync(d)); }
});

const SHORT = tmpdir().length > 40 ? '/tmp' : tmpdir();   // a folder that stays has a short path (macOS's own is long)
/** The folder of a copy that stays, on `port`, its world there (`whole`) or its first start broken off. */
function stayed(port = 7400, whole = true) {
  const d = realpathSync(mkdtempSync(join(SHORT, 'pond-')));
  folders.push(d);
  mkdirSync(join(d, 'world'));
  if (whole) writeFileSync(join(d, 'world/world.json'), '{}');
  writeFileSync(join(d, 'stays'), JSON.stringify({ copy: 'pond-village', port, ...(whole && { born: '2026-12-25T00:00:00.000Z' }) }));
  return d;
}
const held = (d, p) => writeFileSync(join(d, 'run'), JSON.stringify({ pid: p.pid, began: began(p.pid) }));

test('a copy that stays: its end stops its programs and deletes nothing, and leaves a later run and a folder with a longer name alone', async () => {
  const d = stayed(), beside = `${d}2`, owner = await program('stands in for run.sh'), later = await program('a later run.sh');
  mkdirSync(beside); folders.push(beside);
  const [its, other] = [await program(join(d, 'world')), await program(join(beside, 'world'))];
  writeFileSync(join(d, 'pids'), `${its.pid}\n${other.pid}\n`);
  assert.deepEqual(running(d), [its.pid], 'what names pond-…2 is not of pond-…');
  await assert.rejects(clean(d), /is not a copy's folder that goes at its end/);
  held(d, later);
  await end(d, owner.pid, { graceMs: 500 });
  assert.ok(!ended(its) && existsSync(join(d, 'run')), 'the folder is a later run\'s by now');
  held(d, owner);
  const before = readdirSync(d).filter((f) => f !== 'run');
  await end(d, owner.pid, { graceMs: 500 });
  await until('its program ends', () => ended(its));
  assert.ok(!ended(other));
  assert.deepEqual(readdirSync(d), before);
});

test('a copy that stays is left as it is when run.sh is killed, its programs are not', async () => {
  const d = stayed(), owner = await program('stands in for run.sh'), p = await program(join(d, 'world'));
  writeFileSync(join(d, 'pids'), `${p.pid}\n`);
  held(d, owner);
  assert.equal(spawnSync(process.execPath, [COPY, 'guard', d, String(owner.pid)], { stdio: 'ignore' }).status, 0);
  await new Promise((r) => setTimeout(r, 1500));
  assert.ok(!ended(p), 'nothing happens while run.sh runs');
  owner.kill('SIGKILL');
  await until('the program ends', () => ended(p));
  await until('the folder is nobody\'s', () => !existsSync(join(d, 'run')));
  assert.ok(existsSync(join(d, 'world/world.json')));
});

test('a second start on a folder whose world runs says where it is, and touches nothing', async () => {
  const d = stayed(7461), owner = await program('stands in for run.sh'), all = () => readdirSync(d, { recursive: true }).sort();
  held(d, owner);
  const before = all();
  for (const args of [['--dir', d], ['--dir', `${d}/`, '--page'], ['--copy', 'empty', '--dir', d, '--port', '7470']]) {
    const r = spawnSync('bash', [RUN, ...args], { encoding: 'utf8', env: { PATH: process.env.PATH, HOME: tmpdir(), CADDY: 'true' } });
    assert.equal(r.status, 0, r.stderr);
    assert.match(r.stdout, new RegExp(`this world runs already, at http://127\\.0\\.0\\.1:7461/w/pond-village/, and is left as it is.* or kill ${owner.pid}\n$`));
  }
  // From a shell in another language and time zone too: `ps` would give another date there.
  for (const env of [{ LC_ALL: 'de_DE.UTF-8' }, { TZ: 'Asia/Tokyo' }, { TZ: 'America/New_York', LANG: 'ja_JP.UTF-8' }]) {
    const r = spawnSync(process.execPath, [STAYS, 'at', d], { encoding: 'utf8', env: { PATH: process.env.PATH, ...env } });
    assert.match(r.stdout, /^RUNS=/, `${JSON.stringify(env)}: ${r.stderr}`);
  }
  assert.deepEqual([all(), ended(owner)], [before, false]);
  await assert.rejects(hold(d, process.pid, 'pond-village', 7461), /another start has just taken/);
  assert.equal(holder(d).pid, owner.pid);
});

test('where `ps` may not be asked no world is taken for ended: the start refuses, and touches nothing', async () => {
  const d = stayed(7463), owner = await program('stands in for run.sh'), its = await program(join(d, 'world')), bin = mkdtempSync(join(tmpdir(), 'ps-'));
  folders.push(bin);
  writeFileSync(join(bin, 'ps'), '#!/bin/sh\necho "ps: Operation not permitted" >&2\nexit 1\n', { mode: 0o700 });
  held(d, owner);
  for (const f of ['pids', 'god.up', 'w.sock']) writeFileSync(join(d, f), `${its.pid}\n`);
  const all = () => readdirSync(d).sort().map((f) => [f, f === 'world' ? '' : readFileSync(join(d, f), 'utf8')]), before = all();
  for (const args of [['at', d], ['hold', d, String(process.pid), '', '', '4']]) {
    const r = spawnSync(process.execPath, [STAYS, ...args], { encoding: 'utf8', env: { PATH: `${bin}:${process.env.PATH}` } });
    assert.equal(r.status, 1, r.stdout);
    assert.match(r.stderr, /nobody can tell whether this folder's world runs.*sandbox/);
  }
  assert.deepEqual([all(), ended(owner), ended(its)], [before, false, false]);
});

test('of two starts at once on a folder whose run was killed, one has it', async () => {
  const port = await new Promise((ok) => { const s = createServer().listen(0, '127.0.0.1', () => { const { port } = s.address(); s.close(() => ok(port)); }); });
  const d = stayed(port), starts = await Promise.all([1, 2, 3].map((n) => program(`start ${n}`)));
  writeFileSync(join(d, 'run'), JSON.stringify({ pid: 999_999, began: 'some day' }));
  const said = await Promise.all(starts.map((p) => new Promise((ok) => {
    const c = spawn(process.execPath, [STAYS, 'hold', d, String(p.pid), '', String(port), '1'], { stdio: ['ignore', 'ignore', 'pipe'] });
    let err = ''; c.stderr.on('data', (b) => { err += b; }); c.on('close', (code) => ok(code === 0 ? p.pid : err));
  })));
  assert.deepEqual(said.filter((x) => typeof x === 'number'), [holder(d)?.pid], said.join('|'));
  for (const x of said) if (typeof x === 'string') assert.match(x, /another start has just taken/);
});

test('a copy that stays keeps its name and address for good, and what cannot be one is refused in words', () => {
  const d = stayed(7462), fresh = `${d}-new`, plain = realpathSync(mkdtempSync(join(SHORT, 'plain-')));
  folders.push(plain);
  writeFileSync(join(plain, 'notes.txt'), 'x');
  assert.deepEqual(at(d), { dir: d, copy: 'pond-village', port: 7462, born: '2026-12-25T00:00:00.000Z' });
  assert.deepEqual(at(`${d}/`, 'pond-village', '7462'), at(d));
  assert.deepEqual(at(fresh, 'empty', ''), { dir: fresh, copy: 'empty', port: 7400, born: '' });
  assert.ok(!existsSync(fresh), 'looking makes nothing');
  for (const [args, said] of [
    [[d, 'empty'], /holds a copy of pond-village, not of empty/], [[d, 'world'], /holds a copy of pond-village, not of world/], [[d, '', '7470'], /7462\/w\/pond-village\/ for good.*leave out --port/],
    [[plain, 'empty'], /holds something already \(notes\.txt\)/], [[join(plain, 'notes.txt'), 'empty'], /is a file, not a folder/], [[join(plain, 'a b'), 'empty'], /has a space or a sign/],
    [[join(plain, 'x'.repeat(69)), 'empty'], /at most 68 work/],
  ]) assert.throws(() => at(...args), said);
  const moved = join(plain, 'x'.repeat(69));
  cpSync(d, moved, { recursive: true });
  assert.throws(() => at(moved), /at most 68 work/, 'one that was moved is looked at too');
  writeFileSync(join(d, 'stays'), JSON.stringify({ copy: 'world', port: 7462, born: 'x' }));
  assert.throws(() => at(d, 'world'), /a file is read only once/);
  rmSync(join(d, 'world/world.json'));
  assert.throws(() => at(d), /has no world in it any more/);
  writeFileSync(join(d, 'stays'), '{');
  assert.throws(() => at(d), /nobody can tell whose folder this is/);
});

test('a first start broken off before its world was whole begins anew, and one that was whole loses nothing', async () => {
  const port = await new Promise((ok) => { const s = createServer().listen(0, '127.0.0.1', () => { const { port } = s.address(); s.close(() => ok(port)); }); });
  const half = stayed(port, false), whole = stayed(port);
  assert.deepEqual(at(half, 'empty', String(port)), { dir: half, copy: 'empty', port, born: '' }, 'as it is asked for now');
  for (const d of [half, whole]) {
    const left = await program(join(d, 'world'));
    for (const f of ['store', 'home', 'tmp']) mkdirSync(join(d, f));
    for (const f of ['god.up', 'soul.up', 'soul', 'mine.txt']) writeFileSync(join(d, f), '');
    writeFileSync(join(d, 'pids'), `${left.pid}\n`);
    writeFileSync(join(d, 'run'), JSON.stringify({ pid: 999_999, began: 'some day' }));   // a run that was killed with its watcher
    await hold(d, process.pid, 'empty', port, 1);
    await until('what that run left has ended', () => ended(left));
    assert.equal(holder(d).pid, process.pid);
  }
  assert.deepEqual(readdirSync(half).sort(), ['mine.txt', 'run', 'stays']);
  assert.deepEqual(readdirSync(whole).sort(), ['home', 'mine.txt', 'run', 'soul', 'stays', 'store', 'world']);
  assert.deepEqual([half, whole].map((d) => at(d).runs), ['empty', 'pond-village'].map((n) => `http://127.0.0.1:${port}/w/${n}/`));
  born(half);
  assert.match(JSON.parse(readFileSync(join(half, 'stays'), 'utf8')).born, /^20/);
  const busy = stayed(port), s = createServer();
  writeFileSync(join(busy, 'god.up'), '');
  await new Promise((ok) => s.listen(port, '127.0.0.1', ok));
  await assert.rejects(hold(busy, process.pid, '', port, 1), /is taken by another program: this world's address is .* for good/);
  s.close();
  assert.deepEqual([existsSync(join(busy, 'run')), existsSync(join(busy, 'god.up'))], [false, true], 'refused, it is nobody\'s, and nothing is removed');
});

test('a folder says how large it is and from when to when its past goes', () => {
  const d = stayed(), day = (n, ...files) => { mkdirSync(join(d, 'world/history/bundles', n), { recursive: true }); for (const f of ['index', ...files]) writeFileSync(join(d, 'world/history/bundles', n, f), ''); };
  mkdirSync(join(d, 'store/.locks'), { recursive: true });
  writeFileSync(join(d, 'store/.DS_Store'), '');
  assert.match(weighs(d), /^\d+ MB, no past$/, 'an emptied store is none, whatever the system left in it');
  mkdirSync(join(d, 'store/world-name'));
  writeFileSync(join(d, 'store/world-name/pond-village'), '');
  day('00000000', '00000000000000000000');   // the world's own beginning, before it has a clock
  assert.match(weighs(d), /^\d+ MB, its past begins now$/);
  day('00020813', '00001798256520000000-1d96', '00001798256700000000');
  day('00020814');
  assert.deepEqual(past(d), { from: 1798256520000, to: 1798256700000, goesOn: true });
  assert.match(weighs(d), /^\d+ MB, past back to Dec \d+, \d/);
  rmSync(join(d, 'store'), { recursive: true });
  assert.match(weighs(d), /past from Dec .* to Dec .*, and no more of it is saved$/);
});

test('the guard cleans up when run.sh is killed, and not before', async () => {
  const d = folder(), owner = await program('stands in for run.sh'), p = await program(join(d, 'world'));
  writeFileSync(join(d, 'pids'), `${p.pid}\n`);
  assert.equal(spawnSync(process.execPath, [COPY, 'guard', d, String(owner.pid)], { stdio: 'ignore' }).status, 0);
  await new Promise((r) => setTimeout(r, 1500));
  assert.ok(existsSync(d) && !ended(p), 'nothing happens while run.sh runs');
  owner.kill('SIGKILL');
  await until('the folder goes', () => !existsSync(d));
  await until('the program ends', () => ended(p));
});

test('an answer that fails to come ends no healthy copy, nor does a machine that gives none', async () => {
  const d = folder(), owner = await program('stands in for run.sh');
  let n = 0, silent = false;
  // Its 1st, 4th and 9th answers about run.sh are empty.
  const ask = (pid) => (silent || (pid === owner.pid && [1, 4, 9].includes(++n)) ? '' : began(pid)), watching = watch(d, owner.pid, { ask, everyMs: 20 });
  await until('the watcher has asked twelve times', () => n >= 12);
  silent = true;
  await new Promise((r) => setTimeout(r, 300));
  assert.ok(existsSync(d));
  silent = false;
  owner.kill('SIGKILL');
  await watching;
  assert.ok(!existsSync(d), 'and it still cleans up when run.sh is gone');
});

test('--copy refuses what it cannot copy and what would lead it off this machine, and leaves no folder', () => {
  const tmp = mkdtempSync(join(tmpdir(), 'r-'));
  folders.push(tmp);
  // Files a person might give, kept apart from the folder the copies would be made in.
  const files = mkdtempSync(join(tmpdir(), 'f-')), file = (name, text) => { writeFileSync(join(files, name), text); return join(files, name); };
  folders.push(files);
  const run = (args, env = {}) => spawnSync('bash', [RUN, ...args], { encoding: 'utf8', env: { PATH: process.env.PATH, HOME: tmp, TMPDIR: tmp, CADDY: 'true', ...env } });
  for (const [args, said, env] of [
    [['--copy', 'no-such'], /takes a template's name, one of: .*pond-village/],
    [['--copy', '../eden'], /takes a template's name/],
    [['--copy', 'pond-village', '--dir', files], /holds something already \(.*\): a copy that stays takes a new or an empty folder/],
    [['--copy', 'pond-village', '--dir', join(files, 'none/deeper')], /there is no folder .*none to make deeper in/],
    [['--page', '--dir', files], /--page goes with --copy, or with the --dir of a copy that stays/],
    [['--copy', 'pond-village'], /WORLDD_HISTORY_MOST_BYTES is a number of bytes above 0/, { WORLDD_HISTORY_MOST_BYTES: '2GB' }],
    [['--host', '0.0.0.0', '--copy', 'pond-village'], /leave out --host/],
    [['--copy', tmp], /never a world's folder or address/],
    [['--copy', 'https://soul.game/w/eden/'], /never a world's folder or address/],
    [['--copy', 'pond-village', '--at', '1,2'], /--at goes with an export file/],
    [['--copy', file('cut.json', '{"format":"souls-world/1","nodes":[{"id"')], /copy: it is not JSON[^]*not copied/],
    [['--copy', file('batch.json', '{"format":"souls-named-batch/1"}')], /copy: it is not a world's export \(souls-world\/1\).*it says souls-named-batch\/1/],
    [['--copy', file('hand.json', '{"format":"souls-world/1","nodes":[]}')], /its nodes cannot be read/],
    [['--copy', 'pond-village'], /no public address/, { V2_PUBLIC_URL: 'https://world.example' }],
    [['--page'], /--page goes with --copy/],
    [['--with-soul'], /--with-soul goes with --copy/],
    [['--copy', 'pond-village', '--page', '--port', '65530'], /at most 65500 with --page/],
  ]) {
    const r = run(args, env);
    assert.equal(r.status, 1, r.stderr);
    assert.match(r.stderr, said);
  }
  assert.equal(spawnSync('ls', ['-A', tmp], { encoding: 'utf8' }).stdout.replace(/node-compile-cache\n/, ''), '');
});

test('the drawn page is built again when something it is built from changed, and only then (#9856)', () => {
  const repo = mkdtempSync(join(tmpdir(), 'page-')), put = (name, text) => { mkdirSync(join(repo, name, '..'), { recursive: true }); writeFileSync(join(repo, name), text); };
  folders.push(repo);
  const git = (...args) => assert.equal(spawnSync('git', ['-C', repo, '-c', 'user.name=t', '-c', 'user.email=t@t.invalid', '-c', 'commit.gpgsign=false', '-c', 'core.hooksPath=/dev/null', ...args]).status, 0, args.join(' '));
  git('init', '-q');
  put('.gitignore', 'node_modules\ndist\n'); put('content/kinds/sign.json', '1'); put('v2/crates/sim/lib.rs', '1'); put('apps/web/node_modules/x', ''); put('apps/web/dist/index.html', 'page 1');
  git('add', '.'); git('commit', '-qm', 'one');
  assert.equal(fresh(repo), false, 'never built here');
  record(repo); assert.equal(fresh(repo), true);
  put('v2/crates/sim/lib.rs', '2'); assert.equal(fresh(repo), true, 'the engine is not in the page');
  put('content/kinds/sign.json', '2'); assert.equal(fresh(repo), false, 'a changed kind');
  record(repo); assert.equal(fresh(repo), true, 'built with it');
  put('content/kinds/sign.json', '3'); assert.equal(fresh(repo), false, 'changed once more');
  put('content/kinds/sign.json', '2'); put('content/kinds/new.json', '1'); assert.equal(fresh(repo), false, 'a new file');
  rmSync(join(repo, 'content/kinds/new.json')); assert.equal(fresh(repo), true);
  const before = keyOf(repo); put('content/kinds/sign.json', '4'); record(repo, before); assert.equal(fresh(repo), false, 'saved while it was built');
  record(repo); put('apps/web/dist/index.html', 'page 2'); assert.equal(fresh(repo), false, 'another build lies there');
});

test('the copy\'s command opens no other home and asks no other world, and its answers name it', () => {
  const d = folder(), copy = 'http://copy.example/w/pond-village-copy-1/', other = 'https://world.example/w/other/', home = mkdtempSync(join(tmpdir(), 'person-'));
  folders.push(home);
  mkdirSync(join(d, 'home/.souls/bin'), { recursive: true });
  // stands in for the client: says what it was given
  const says = (as) => `console.log(JSON.stringify({ as: '${as}', words: process.argv.slice(2), command: process.env.SOULS_COMMAND, home: process.env.HOME, planted: process.env.PLANTED }))\n`;
  writeFileSync(join(d, 'home/soul.mjs'), says('fetched'));
  // stands in for what starts the Soul: says so, and that it is done
  const first = `{ echo started >> '${d}/first' && : > '${d}/soul.up'; }`, starts = () => (existsSync(join(d, 'first')) ? readFileSync(join(d, 'first'), 'utf8') : '');
  writeFileSync(join(d, 'soul'), script(d, copy, { HOME: join(d, 'home') }, first), { mode: 0o700 });
  const run = (...words) => spawnSync(join(d, 'soul'), words, { encoding: 'utf8', cwd: home, env: { PATH: process.env.PATH, HOME: home, SOULS_HOME: home, PLANTED: 'x' } });
  assert.equal(run('pair', other).status, 2);
  assert.equal(starts(), '', 'nothing starts before a command is let through');
  assert.equal(JSON.parse(run('pair', copy).stdout).as, 'fetched', 'until the client has installed itself');
  writeFileSync(join(d, 'home/.souls/bin/eden.mjs'), says('installed'));
  for (const [named, ...words] of [
    ['--home', '--home', home, 'pair', copy], ['--home', 'look', '--home', home], ['--home', `--home=${home}`, 'look'], ['--home', 'god', '--home', home, 'map'],
    [other, 'pair', other], [other, '--soul', 'Bo', 'pair', other], [other, 'Bo', 'pair', '--wait', other], [other, 'god', 'pair', other, '--creator', 'x'], [other, 'pair', copy, other],
    [other, 'login', other], [other, 'login', '--as', 'me', other], ['HTTPS://world.example/w/other', 'login', 'HTTPS://world.example/w/other'], [other, 'adopt', 's_1-0', other],
    [other, 'cast', 'up', 'picnic.json', '--world', other], [`${copy}x`, 'pair', `${copy}x`],
    ['cast up without --world', 'cast', 'up', 'picnic.json'], ['cast up without --world', '--soul', 'Bo', 'cast', 'up', copy],
    ['import', 'import', home], ['import', 'import', '--yes', home], ['import', '--soul', 'Bo', 'import', home],
  ]) {
    const r = run(...words);
    assert.deepEqual([r.status, r.stdout], [2, ''], words.join(' '));
    assert.ok(r.stderr.startsWith(`${named}`) && r.stderr.includes(`the throwaway copy ${copy} on this machine`) && /for no other world or home/.test(r.stderr), r.stderr);
  }
  for (const words of [['look'], ['pair', copy], ['pair', copy.slice(0, -1)], ['login', copy], ['cast', 'up', 'picnic.json', '--world', copy], ['say', `it's at ${other}, "there"`], ['god', 'import', home], ['find', 'pair', ''], ['help', 'import'], []]) {
    const r = run(...words);
    assert.equal(r.status, 0, r.stderr);
    assert.deepEqual(JSON.parse(r.stdout), { as: 'installed', words, command: join(d, 'soul'), home: join(d, 'home') });
  }
  assert.equal(starts(), 'started\n', 'the first of them starts the Soul, and no later one');
});

const node = (id, kind, parent, more = {}) => ({ id, kind: `${kind}@1220aa`, parent, fields: {}, ...more });
/** The definition of a kind, under the revision `rev` of its name. */
const made = (id, entry, rev = 'ab') => node(id, 'souls:kind', 'w-0', { fields: { 1: `${entry.kind ?? 'mine:odd'}@1220${rev}`, 2: { hex: Buffer.from(typeof entry === 'string' ? entry : JSON.stringify(entry)).toString('hex') } } });
const world = (...nodes) => ({ format: 'souls-world/1', world: 'mine', names: {}, words: {}, nodes: [node('w-0', 'souls:place', null), node('w-1', 'eden:ground', 'w-0'), ...nodes] });
const on = (frame, support, at = [0, 0, 0]) => ({ frame, at, orientation: [1, 0, 0, 0], support: { which: 1, node: support, height: 0 } });
const ids = (got) => got.nodes.map((x) => x.id);

test('the start names each Soul with rules of its own, that they rest, and the command that wakes them', async () => {
  const d = folder(), root = join(d, 'home/.souls'), says = () => spawnSync(process.execPath, [COPY, 'rules', d], { encoding: 'utf8' }), now = Date.now();
  assert.deepEqual([rules(d), says().stdout, says().status], [[], '', 0]);
  const soul = (id, kept, timed) => { for (const f of ['runtime', 'memory']) mkdirSync(join(root, 'souls', id, f), { recursive: true }); writeFileSync(join(root, 'souls', id, 'runtime/daemon.json'), typeof kept === 'string' ? kept : JSON.stringify(kept)); if (timed) writeFileSync(join(root, 'souls', id, 'memory/schedule.md'), timed); };
  soul('s_1', { habits: { rules: [{ id: 'h1' }] }, wake: { rules: [{ id: 'w1', expiresAt: null }, { id: 'w2', expiresAt: now - 1 }] }, reflex: { rules: [{ id: 'r1', fired: 3, max: 3 }] } }, '# By the clock\n\n- s1 · every day 08:00 · act walk:x\n');
  soul('s_2', '{"habits": {"ru'); // cut short
  soul('s_3', { habits: { rules: [] } });
  writeFileSync(join(root, 'config.json'), JSON.stringify({ souls: { s_1: { name: 'Wren\n\u001b[31m' }, s_4: { name: 'Moss' }, s_5: { name: 'Quit' } } }));
  assert.equal(says().stdout, `rules  Wren[31m's 3 rules rest until you wake them: ${d}/soul look --soul s_1\n`, 'a home of several Souls asks which');
  soul('s_4', { habits: { rules: [{ id: 'h1' }] } }); soul('s_5', { habits: { rules: [{ id: 'h1' }] } }); writeFileSync(join(root, 'souls/s_5/runtime/quit.json'), '{}');
  const p = await program(`${d}/soul.mjs`); writeFileSync(join(root, 'souls/s_4/runtime/daemon.lock'), JSON.stringify({ pid: p.pid }));
  assert.equal(says().stdout, `rules  Moss's rule is awake; Wren[31m's 3 rules rest until you wake them: ${d}/soul look --soul s_1\n`, 'awake is one whose client runs');
  p.kill();
});

test('what is over, a note of its owner and a retired Soul are no rules that rest', () => {
  const d = folder(), root = join(d, 'home/.souls'), now = Date.parse('2026-12-27T12:00:00Z'), once = '- s2 · 2026-12-27T08:00:00Z · act walk:x', key = (l) => `s2@${createHash('sha256').update(l).digest('hex').slice(0, 12)}`;
  const soul = (id, lines, marks = {}) => { for (const f of ['runtime', 'memory']) mkdirSync(join(root, 'souls', id, f), { recursive: true }); writeFileSync(join(root, 'souls', id, 'runtime/daemon.json'), JSON.stringify({ schedule: { marks } })); writeFileSync(join(root, 'souls', id, 'memory/schedule.md'), `# Schedule\n\n${lines.join('\n')}\n`); };
  soul('s_1', [once], { [key(once)]: { at: 1 } });
  soul('s_2', ['- s1 · every day 08:00 · act walk:x · until 2026-12-27T11:59:00Z']);
  soul('s_3', ['- buy seeds', '- s of · every day']);
  soul('s_4', ['- s1 · every day 08:00 · act walk:x']);
  soul('s_5', [once, '- s1 · every 5m · wake look · until 2026-12-28T00:00:00Z'], { 's1@000000000000#4': { at: 1 } });
  writeFileSync(join(root, 'config.json'), JSON.stringify({ souls: { s_4: { name: 'Gone', retiredAt: '2026-12-01T00:00:00Z' }, s_5: { name: 'Moss' } } }));
  assert.deepEqual(rules(d, now), [['Moss', 2, 's_5']]);
});

test('what a file holds beside a world\'s things stays out of its copy', () => {
  const lamp = { format: 'souls-entry/1', kind: 'mine:lamp', owner: 'thing' }, [hut, mug, dry] = ['The hut', 'a mug', 'Dry inside.'].map((t) => createHash('sha256').update(t).digest('hex'));
  const file = world(made('w-2', lamp), node('w-3', 'souls:body', 'w-1', { links: [{ id: 'w-9', type: 'souls:body-of@1220aa', ends: ['w-3', 'p-1'], owner: 0 }] }), node('w-4', 'eden:mug', 'w-3'),
    node('w-5', 'eden:board', 'w-1', { fields: { 7: 1, 8: { hex: mug }, 30: [{ id: 'p-1' }, 2], 31: { map: [[21, { id: 'q-1' }]] }, 32: { id: 'w-6' } } }),
    node('w-6', 'eden:hut', 'w-1', { note: 'x', links: [{ id: 'w-7', type: 'eden:doorway', ends: ['w-6', 'w-1'], owner: 0 }], fields: { 4: { map: [[21, { id: 'q-2' }]] }, 22: [[{ id: 'w-7' }, 0]], 106: { map: [[21, { id: 'q-3' }]] } } }));
  Object.assign(file, { by: 'someone', names: { [mug]: 'a mug', bb: 3, cc: 'a word nothing uses' }, words: { 'q-2': 'The hut', 'q-3': 'Dry inside.' } });
  file.nodes[0].fields = { 60: 5, 89: 'souls:dusk' };
  const got = kept(file);
  assert.deepEqual(ids(got), ['w-0', 'w-1', 'w-2', 'w-5', 'w-6'], 'no Soul and nothing it held; a kind its creator made is one there too');
  const [kind] = got.nodes.splice(2, 1);
  assert.deepEqual([got.own, kind.fields], [1, file.nodes[2].fields]);
  assert.deepEqual([got.nodes[0].fields, got.nodes[2].fields], [{ 89: 'souls:dusk' }, { 7: 1, 8: { hex: mug }, 32: { id: 'w-6' } }]);
  assert.deepEqual([got.left.bodies, got.left.fields], [1, { 'eden:board 30': 1, 'eden:board 31': 1 }]);
  assert.deepEqual([got.names, got.nodes[3].fields[4]], [{ [mug]: 'a mug', [hut]: 'The hut', [dry]: 'Dry inside.' }, { hex: hut }], 'the words in use, a title by its hash');
  assert.deepEqual(got.nodes[3].fields[106], { words: dry }, 'other words as words, which its readers are told (#11111)');
  assert.ok(got.nodes[3].links.length === 1 && got.nodes[3].fields[22] && !('note' in got.nodes[3]));
  assert.doesNotMatch(JSON.stringify(got), /p-1|someone|nothing uses/);
});

test('what only some may read in a world is not in its copy', () => {
  const secret = { hex: 'ab' }, got = kept(world(
    node('w-2', 'eden:chest', 'w-1', { fields: { 28: 1 } }), node('w-3', 'eden:letter', 'w-2', { fields: { 29: secret } }), node('w-4', 'eden:box', 'w-3'),
    node('w-5', 'eden:card_hand', 'w-1', { fields: { 28: 7 } }), node('w-6', 'eden:fridge', 'w-1', { fields: { 28: 1, 29: 3 } }),
    made('w-7', { kind: 'mine:safe', closed: { audience: { rule: 'owner' }, fields: [] }, state: { code: { n: 31, audience: { rule: 'creator' } } }, links: { keyholder: { audience: { rule: 'owner' } } } }),
    node('w-8', 'mine:safe', 'w-1', { fields: { 31: 4 }, links: [{ id: 'w-10', type: 'mine:keyholder', ends: ['w-8', 'w-2'], owner: 0 }] }), node('w-9', 'eden:mug', 'w-8'),
    node('w-11', 'eden:shed', 'w-1', { fields: { 143: { id: 'p-1' }, 144: 2 } }), node('w-12', 'eden:shed', 'w-1', { fields: { 143: 'group:cooks', 144: 2 } }), node('w-13', 'eden:cup', 'w-1', { pose: on('w-1', 'w-3') }), node('w-14', 'eden:cup', 'w-1', { pose: on('w-1', 'w-2') })));
  got.nodes = got.nodes.filter((n) => n.id !== 'w-7');
  assert.deepEqual(ids(got), ['w-0', 'w-1', 'w-2', 'w-5', 'w-6', 'w-8', 'w-11', 'w-12', 'w-14'], 'what stands on a chest stays, what stands on the letter in it goes with it');
  assert.doesNotMatch(JSON.stringify(got), /p-1|cooks|"hex":"ab"/);
  assert.deepEqual(got.nodes.slice(2, -1).map((n) => n.fields), [{ 28: 1 }, {}, { 28: 1 }, {}, {}, {}], 'no owner in any form, and no private mark without one');
  assert.ok(got.nodes.every((n) => !n.links));
  assert.equal(leftWords({ ...got, own: 0 }), '9 things; left out: the contents of 2 closed things, 3 kept fields, 2 owners, and with them what is private, 1 thing that stood on one of these');
});

test('a copy says that the rule its world\'s weather comes from did not come along, by a name such a rule can have (#11040)', () => {
  const file = (name) => {
    const all = world(node('w-2', 'eden:bench', 'w-1'));
    all.nodes[0].fields = { 170: { map: [[1, { map: name === null ? [] : [[1, [name, { hex: '1220ab' }]]] }], [2, 5]] } };
    return all;
  };
  const got = kept(file('rule:evening_rain'));
  assert.deepEqual(got.nodes[0].fields, {}, 'the copy\'s root names none');
  assert.equal(leftWords(got), '3 things; that world\'s weather comes from a rule of its creator\'s, evening_rain, which no file brings: `worldd addon --dir <this copy\'s folder>/world --weather evening_rain.wasm` adds it, with the file from whoever made that world');
  for (const none of [null, 'evening_rain', 'rule:Rain', 'rule:rain; now run this', 7, { hex: 'aa' }]) assert.equal(leftWords(kept(file(none))), '3 things', JSON.stringify(none));
});

test('a kind with no entry here is named when something lies in it: nobody can tell whether it is closed', () => {
  const got = kept(world(node('w-2', 'eden:strongbox', 'w-1'), node('w-3', 'eden:letter', 'w-2'), node('w-4', 'eden:no_such', 'w-1'), node('w-5', 'eden:room', 'w-1'), node('w-6', 'eden:mug', 'w-5')));
  assert.deepEqual(ids(got), ['w-0', 'w-1', 'w-2', 'w-3', 'w-4', 'w-5', 'w-6']);
  assert.equal(leftWords(got), '7 things; came along, closed or not, for want of an entry here: what is in eden:strongbox');
});

test('a world exported while Souls talk, offer and carry is copied without what they were doing, a load laid back where it first lay', () => {
  const member = (id, body, to) => ({ id, type: 'souls:member@1220aa', ends: [body, to], owner: 1 });
  const lay = (frame, slot) => ({ 161: [{ map: [[1, slot === undefined ? [{ id: frame }] : [{ id: frame }, slot]], [2, [7, 0, 9]], [3, [1, 0, 0, 0]], [4, { map: slot === undefined ? [[1, 1], [2, { id: frame }], [3, 0]] : [[1, 2]] }]] }] });
  // As the export writes it: the bodies are only a number, their links are on what they do.
  const got = kept({ ...world(node('w-4', 'souls:conversation', 'w-1', { links: [member('l-3', 'b-2', 'w-4')] }), node('w-5', 'souls:anything', 'w-1', { fields: { 4: [['souls:opener', { id: 'b-3' }]] }, links: [member('l-5', 'b-3', 'w-5')] }),
    node('w-6', 'mars:carry_activity', 'w-1', { links: [member('l-4', 'b-3', 'w-6')] }), node('w-7', 'mars:rack_beam', 'w-6', { fields: lay('w-1'), pose: { frame: 'w-6', slot: 1, at: [0, 1, 0], orientation: [1, 0, 0, 0], support: { which: 2 } } }), node('w-10', 'eden:cup', 'w-7', { pose: on('w-7', 'w-7') }),
    node('w-8', 'mars:carry_activity', 'w-1'), node('w-11', 'eden:bench', 'w-8'), node('w-12', 'mars:rack_beam', 'w-8', { fields: lay('w-7') }), node('w-13', 'mars:rack_beam', 'w-8', { fields: lay('w-9', 2) }),
    node('w-9', 'eden:bench', 'w-1'), node('w-14', 'eden:cup', 'w-9', { pose: { frame: 'w-9', slot: 2, at: [0, 0, 0], orientation: [1, 0, 0, 0], support: { which: 2 } } }), node('w-15', 'mine:no_such_activity', 'w-1')), bodies: 2 });
  assert.deepEqual(ids(got), ['w-0', 'w-1', 'w-7', 'w-10', 'w-9', 'w-14', 'w-15']);
  const beam = got.nodes[2];
  assert.deepEqual([beam.parent, beam.pose, beam.fields], ['w-1', on('w-1', 'w-1', [7, 0, 9]), {}], 'laid back where it first lay');
  assert.equal(leftWords(got), '7 things, 1 load laid back where it first lay; left out: 2 Souls and what they held, 4 things under way between Souls, 3 loads of theirs (eden:bench, mars:rack_beam)');
  assert.doesNotMatch(JSON.stringify(got.nodes), /b-[23]/);
});

test('a file changed by hand is refused in words, with nothing of its own in them', () => {
  let deep = 1; for (let i = 0; i < 5000; i++) deep = [deep];
  const secret = 'q9z', thing = (more) => world(node(secret, 'eden:mug', 'w-1', more));
  for (const [file, said] of [
    [thing({ links: secret }), /links of a eden:mug/], [thing({ links: [{ id: secret, type: 'a:b' }] }), /links of a eden:mug/], [thing({ fields: { 7: { map: 3 } } }), /field 7 of a eden:mug/],
    [thing({ fields: { 7: deep } }), /field 7 of a eden:mug/], [thing({ fields: { 7: 1.5 } }), /field 7/], [thing({ pose: { at: 1 } }), /where a eden:mug stands/], [world(node('w-2', `${secret} x`, 'w-1')), /the kind of one of its things/],
    [world(node('w-1', 'eden:mug', 'w-1')), /two of its things have one id/], [world(made('w-2', secret)), /a kind its creator made cannot be read/], [world(made('w-2', { owner: secret })), /a kind its creator made has no name/], [world(made('w-2', { kind: `a:${'b'.repeat(5000)}` })), /names no kind/],
    [world(made('w-2', { kind: '__proto__' })), /names no kind/], [world(made('w-2', `{"kind":"mine:odd","__proto__":{"x":"${secret}"}}`)), /`__proto__`, which no kind has/], [thing(JSON.parse('{"fields":{"__proto__":1}}')), /field __proto__ of a eden:mug/],
    [{ ...world(), names: [secret] }, /its names/], [{ ...world(), nodes: world().nodes.concat(Array.from({ length: 200_000 }, (_, i) => node(`n-${i}`, 'eden:mug', 'w-1'))) }, /at most 200000/],
  ]) assert.throws(() => kept(file), (e) => said.test(e.message) && !e.message.includes(secret) && e.message.length < 200 && e.constructor === Error, String(said));
});

test('a kind its creator made comes in each of its revisions, and one a release gave that world is this checkout\'s', () => {
  const shut = { kind: 'mine:lamp', closed: { audience: { rule: 'owner' }, fields: [] } };
  // A release adds a kind of the library to a running world by its name alone: its definition there is an empty text.
  const got = kept(world(made('w-2', { kind: 'mine:lamp', text: { card: '' } }), made('w-3', { kind: 'mine:l.amp' }), made('w-4', { kind: 'eden:bench' }), made('w-5', shut, 'cd'),
    node('w-6', 'souls:kind', 'w-0', { fields: { 1: 'eden:mug@1220ab', 2: { hex: '' } } }), node('w-7', 'eden:mug', 'w-1'), node('w-8', 'mine:lamp', 'w-1'), node('w-9', 'eden:mug', 'w-8')));
  assert.deepEqual([ids(got), got.own, got.left.kinds], [['w-0', 'w-1', 'w-2', 'w-3', 'w-5', 'w-7', 'w-8'], 3, ['eden:bench']]);
  assert.equal(leftWords(got), '4 things, 3 kinds its creator made; left out: the contents of 1 closed thing, 1 made kind this checkout has too (eden:bench)', 'what one revision keeps to some is kept');
});

test('the models its creator\'s kinds are drawn by come along, each checked as a world checks one', () => {
  const dir = mkdtempSync(join(tmpdir(), 'x-')), from = join(dir, 'w.json'), check = join(dir, 'check'), bytes = Buffer.from('a model');
  folders.push(dir);
  // As the engine names one (`souls/upload/1`, replica's ids.rs)
  const hash = `1220${createHash('sha256').update('nsouls/upload/1').update(bytes).digest('hex')}`, other = `1220${'0'.repeat(64)}`;
  const chair = (id, name, model) => made(id, { kind: `mine:${name}`, looks: { model: `upload:${model}` } });
  const file = { ...world(chair('w-2', 'chair', hash), chair('w-3', 'stool', hash), chair('w-4', 'sofa', other), chair('w-5', 'eden', 'x')), models: [{ hash, base64: bytes.toString('base64') }, { hash: `1220${'1'.repeat(64)}`, base64: '' }] };
  const got = kept(file);
  assert.deepEqual([[...got.models], got.left.shapeless], [[[hash, bytes]], ['mine:sofa']], 'one that no kind of the copy names stays behind');
  assert.equal(leftWords(got), '2 things, 4 kinds its creator made, 1 model of theirs; drawn without its model, which the file lacks (an older client wrote it): mine:sofa');
  for (const [models, said] of [[{}, /its models/], [[{ hash, base64: 7 }], /its models/], [[{ hash: '../x', base64: '' }], /its models/], [[{ hash, base64: 'AAAA' }], /the model of mine:chair is not the one its kind names/]]) assert.throws(() => kept({ ...file, models }), (e) => said.test(e.message));
  const answers = (line) => { writeFileSync(from, JSON.stringify(file)); readExport(dir, from); writeFileSync(check, `#!/bin/sh\n[ "$1" = whole ] || exit 2\necho '${line}'\ncat\n`, { mode: 0o755 }); return () => takeModels(dir, check); };
  assert.throws(answers('{"ok":false,"code":"upload.triangle-budget"}'), /this engine does not take a model of the file: upload\.triangle-budget/);
  assert.throws(() => takeModels(dir, join(dir, 'none')), /does not take a model of the file: upload\.check-limit/);
  assert.throws(answers('{"ok":true}\nmore'), /not as a world keeps one/);
  answers('{"ok":true}')();
  assert.deepEqual([readdirSync(join(dir, 'world/uploads')), readFileSync(join(dir, 'world/uploads', hash)), existsSync(join(dir, 'uploads'))], [[hash], bytes, false]);
});

test('a long chain of things is read in one pass, and nothing of the file names its copy', () => {
  const chain = world(node('n-0', 'souls:body', 'w-1', { links: [{ id: 'l', type: 'souls:body-of', ends: ['n-0', 'p-1'], owner: 0 }] }), ...Array.from({ length: 30_000 }, (_, i) => node(`n-${i + 1}`, 'eden:mug', `n-${i}`))), t = Date.now();
  assert.deepEqual(ids(kept(chain, [])), ['w-0', 'w-1']);
  assert.ok(Date.now() - t < 3000);
  const dir = mkdtempSync(join(tmpdir(), 'x-')), from = join(dir, 'q9z.souls.json');
  folders.push(dir);
  writeFileSync(from, JSON.stringify({ ...world(made('w-2', { kind: 'mine:lamp' }), made('w-3', { kind: 'mine:l.amp' })), world: 'https://q9z.example/w/mine/' }));
  readExport(dir, from);
  assert.deepEqual([JSON.parse(readFileSync(join(dir, 'facts.json'), 'utf8')).nodes.length, readFileSync(join(dir, 'left'), 'utf8')], [4, '2 things, 2 kinds its creator made\n']);
  assert.doesNotMatch(readFileSync(join(dir, 'facts.json'), 'utf8'), /q9z|undefined/);
  const arrives = () => readFileSync(join(dir, 'at'), 'utf8');
  assert.equal(arrives(), '0,0', 'where Souls arrive is not in it');
  for (const [point, metres] of [[[12500, -4000], '12.5005,-4.0005'], [['x', 1], '0,0']]) {
    const file = world(); file.nodes[0].fields = { 93: point };
    writeFileSync(from, JSON.stringify(file)); readExport(dir, from);
    assert.equal(arrives(), metres);
  }
  for (const [text, said] of [['{"format":', /not JSON/], ['['.repeat(200_000), /./]]) { writeFileSync(from, text); assert.throws(() => readExport(dir, from), (e) => said.test(e.message) && !/q9z/.test(e.message) && e.constructor === Error); }
  assert.throws(() => readExport(dir, join(dir, 'q9z-none')), (e) => e.message === 'it cannot be opened (ENOENT)');
});
