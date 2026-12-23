// #9623: what ends a throwaway copy, with stand-ins for its programs (the real ones: copy.smoke.mjs).
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';
import { clean, running, script } from './copy.mjs';
import { fresh, keyOf, record } from './copy-page.mjs';
import { kept, leftWords, readExport } from './export-file.mjs';

const COPY = join(import.meta.dirname, 'copy.mjs'), RUN = join(import.meta.dirname, 'run.sh');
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

test('one `ps` that gives no answer ends no healthy copy', async () => {
  const d = folder(), owner = await program('stands in for run.sh'), bin = mkdtempSync(join(tmpdir(), 'ps-')), n = join(bin, 'n');
  folders.push(bin);
  // Its 1st, 4th and 9th answers are empty.
  writeFileSync(join(bin, 'ps'), `#!/bin/sh\necho x >> ${n}\ncase $(wc -l < ${n} | tr -d ' ') in 1 | 4 | 9) exit 1 ;; esac\nPATH=/bin:/usr/bin exec ps "$@"\n`, { mode: 0o700 });
  spawnSync(process.execPath, [COPY, 'guard', d, String(owner.pid)], { stdio: 'ignore', env: { ...process.env, PATH: `${bin}:${process.env.PATH}` } });
  await until('the guard has asked twelve times', () => existsSync(n) && readFileSync(n, 'utf8').length >= 24);
  assert.ok(existsSync(d));
  owner.kill('SIGKILL');
  await until('and it still cleans up when run.sh is gone', () => !existsSync(d));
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
    [['--copy', 'pond-village', '--dir', tmp], /leave out --dir/],
    [['--host', '0.0.0.0', '--copy', 'pond-village'], /leave out --host/],
    [['--copy', tmp], /never a world's folder or address/],
    [['--copy', 'https://soul.game/w/eden/'], /never a world's folder or address/],
    [['--copy', 'pond-village', '--at', '1,2'], /--at goes with an export file/],
    [['--copy', file('cut.json', '{"format":"souls-world/1","nodes":[{"id"')], /copy: it is not JSON[^]*not copied/],
    [['--copy', file('batch.json', '{"format":"souls-named-batch/1"}')], /copy: it is not a world's export \(souls-world\/1\).*it says souls-named-batch\/1/],
    [['--copy', file('hand.json', '{"format":"souls-world/1","nodes":[]}')], /its nodes cannot be read/],
    [['--copy', 'pond-village'], /no public address/, { V2_PUBLIC_URL: 'https://world.example' }],
    [['--page'], /--page goes with --copy/],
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
  writeFileSync(join(d, 'soul'), script(d, copy, { HOME: join(d, 'home') }), { mode: 0o700 });
  const run = (...words) => spawnSync(join(d, 'soul'), words, { encoding: 'utf8', cwd: home, env: { PATH: process.env.PATH, HOME: home, SOULS_HOME: home, PLANTED: 'x' } });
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
});

const node = (id, kind, parent, more = {}) => ({ id, kind: `${kind}@1220aa`, parent, fields: {}, ...more });
const made = (id, entry) => node(id, 'souls:kind', 'w-0', { fields: { 1: 'x', 2: { hex: Buffer.from(typeof entry === 'string' ? entry : JSON.stringify(entry)).toString('hex') } } });
const world = (...nodes) => ({ format: 'souls-world/1', world: 'mine', names: {}, words: {}, nodes: [node('w-0', 'souls:place', null), node('w-1', 'eden:ground', 'w-0'), ...nodes] });
const on = (frame, support, at = [0, 0, 0]) => ({ frame, at, orientation: [1, 0, 0, 0], support: { which: 1, node: support, height: 0 } });
const ids = (got) => got.nodes.map((x) => x.id);

test('what a file holds beside a world\'s things stays out of its copy', () => {
  const lamp = { format: 'souls-entry/1', kind: 'mine:lamp', owner: 'thing' }, hut = createHash('sha256').update('The hut').digest('hex'), mug = createHash('sha256').update('a mug').digest('hex');
  const file = world(made('w-2', lamp), node('w-3', 'souls:body', 'w-1', { links: [{ id: 'w-9', type: 'souls:body-of@1220aa', ends: ['w-3', 'p-1'], owner: 0 }] }), node('w-4', 'eden:mug', 'w-3'),
    node('w-5', 'eden:board', 'w-1', { fields: { 7: 1, 8: { hex: mug }, 30: [{ id: 'p-1' }, 2], 31: { map: [[21, { id: 'q-1' }]] }, 32: { id: 'w-6' } } }),
    node('w-6', 'eden:hut', 'w-1', { note: 'x', links: [{ id: 'w-7', type: 'eden:doorway', ends: ['w-6', 'w-1'], owner: 0 }], fields: { 4: { map: [[21, { id: 'q-2' }]] }, 22: [[{ id: 'w-7' }, 0]] } }));
  Object.assign(file, { by: 'someone', names: { [mug]: 'a mug', bb: 3, cc: 'a word nothing uses' }, words: { 'q-2': 'The hut' } });
  file.nodes[0].fields = { 60: 5, 89: 'souls:dusk' };
  const got = kept(file);
  assert.deepEqual(ids(got), ['w-0', 'w-1', 'w-5', 'w-6'], 'no Soul, nothing it held, and a made kind is an entry');
  assert.deepEqual(got.entries, [lamp]);
  assert.deepEqual([got.nodes[0].fields, got.nodes[2].fields], [{ 89: 'souls:dusk' }, { 7: 1, 8: { hex: mug }, 32: { id: 'w-6' } }]);
  assert.deepEqual([got.left.bodies, got.left.fields], [1, { 'eden:board 30': 1, 'eden:board 31': 1 }]);
  assert.deepEqual([got.names, got.nodes[3].fields[4]], [{ [mug]: 'a mug', [hut]: 'The hut' }, { hex: hut }], 'the words in use, a title by its hash');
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
  assert.deepEqual(ids(got), ['w-0', 'w-1', 'w-2', 'w-5', 'w-6', 'w-8', 'w-11', 'w-12', 'w-14'], 'what stands on a chest stays, what stands on the letter in it goes with it');
  assert.doesNotMatch(JSON.stringify(got), /p-1|cooks|"hex":"ab"/);
  assert.deepEqual(got.nodes.slice(2, -1).map((n) => n.fields), [{ 28: 1 }, {}, { 28: 1 }, {}, {}, {}], 'no owner in any form, and no private mark without one');
  assert.ok(got.nodes.every((n) => !n.links));
  assert.equal(leftWords(got.nodes.length, got.left), '9 things; left out: the contents of 2 closed things, 3 kept fields, 2 owners, and with them what is private, 1 thing that stood on one of these');
});

test('a kind with no entry here is named when something lies in it: nobody can tell whether it is closed', () => {
  const got = kept(world(node('w-2', 'eden:strongbox', 'w-1'), node('w-3', 'eden:letter', 'w-2'), node('w-4', 'eden:no_such', 'w-1'), node('w-5', 'eden:room', 'w-1'), node('w-6', 'eden:mug', 'w-5')));
  assert.deepEqual(ids(got), ['w-0', 'w-1', 'w-2', 'w-3', 'w-4', 'w-5', 'w-6']);
  assert.equal(leftWords(got.nodes.length, got.left), '7 things; came along, closed or not, for want of an entry here: what is in eden:strongbox');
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
  assert.equal(leftWords(got.nodes.length, got.left), '7 things, 1 load laid back where it first lay; left out: 2 Souls and what they held, 4 things under way between Souls, 3 loads of theirs (eden:bench, mars:rack_beam)');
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
  const got = kept(world(made('w-2', { kind: 'mine:lamp' }), made('w-3', { kind: 'mine:l.amp' }), made('w-4', { kind: 'eden:bench' }), made('w-5', { kind: 'mine:lamp', again: 1 })));
  assert.deepEqual([got.entries.map((e) => e.kind), got.left.kinds], [['mine:lamp', 'mine:l.amp'], ['eden:bench']], 'none is lost without a word');
  assert.equal(got.entries[0].again, 1, 'the newest record of one');
});

test('a long chain of things is read in one pass, and nothing of the file names its copy', () => {
  const chain = world(node('n-0', 'souls:body', 'w-1', { links: [{ id: 'l', type: 'souls:body-of', ends: ['n-0', 'p-1'], owner: 0 }] }), ...Array.from({ length: 30_000 }, (_, i) => node(`n-${i + 1}`, 'eden:mug', `n-${i}`))), t = Date.now();
  assert.deepEqual(ids(kept(chain, [])), ['w-0', 'w-1']);
  assert.ok(Date.now() - t < 3000);
  const dir = mkdtempSync(join(tmpdir(), 'x-')), from = join(dir, 'q9z.souls.json');
  folders.push(dir);
  writeFileSync(from, JSON.stringify({ ...world(made('w-2', { kind: 'mine:lamp' }), made('w-3', { kind: 'mine:l.amp' })), world: 'https://q9z.example/w/mine/' }));
  readExport(dir, from);
  assert.deepEqual([JSON.parse(readFileSync(join(dir, 'facts.json'), 'utf8')).nodes.length, readFileSync(join(dir, 'left'), 'utf8')], [2, '2 things\n']);
  assert.deepEqual(['facts.json', 'kinds/made-0.json', 'kinds/made-1.json'].map((f) => /q9z|undefined/.test(readFileSync(join(dir, f), 'utf8'))), [false, false, false]);
  const arrives = () => readFileSync(join(dir, 'at'), 'utf8');
  assert.equal(arrives(), '0,0', 'where Souls arrive is not in it');
  for (const [point, metres] of [[[12500, -4000], '12.5005,-4.0005'], [['x', 1], '0,0']]) {
    const file = world(); file.nodes[0].fields = { 93: point };
    writeFileSync(from, JSON.stringify(file)); rmSync(join(dir, 'kinds'), { recursive: true }); readExport(dir, from);
    assert.equal(arrives(), metres);
  }
  for (const [text, said] of [['{"format":', /not JSON/], ['['.repeat(200_000), /./]]) { writeFileSync(from, text); assert.throws(() => readExport(dir, from), (e) => said.test(e.message) && !/q9z/.test(e.message) && e.constructor === Error); }
  assert.throws(() => readExport(dir, join(dir, 'q9z-none')), (e) => e.message === 'it cannot be opened (ENOENT)');
});
