// node --test v2/addons/check.test.mjs: an add-on is asked at home what GitHub's first step asks (#10896). Git, the guard and
// build.sh are the real ones; the compiler and worldd stand in, so that no Rust is needed here.
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { chmodSync, cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, dirname, join, resolve } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const WASM = '\0asm\x01\0\0\0';
/** The module is a module's first bytes and its source in capitals; a rule that asks for a file is one with the word `open`. */
const RUSTC = `#!/usr/bin/env node
if (process.argv[2] === '--version') { console.log('rustc ' + (process.env.RUSTUP_TOOLCHAIN || '1.2.3') + ' (abc 2026-01-01)'); process.exit(0); }
const { chmodSync, readFileSync, writeFileSync } = require('node:fs'), out = k => process.argv.find(a => a.startsWith('--emit=' + k + '=')).split('=')[2];
const rule = readFileSync('rule.rs', 'utf8'); if (rule.includes('no rust')) { console.error('error: expected item'); process.exit(1); }
writeFileSync(out('link'), '\\0asm\\x01\\0\\0\\0' + rule.toUpperCase()); chmodSync(out('link'), 0o755); writeFileSync(out('dep-info'), 'rule.rs:\\n' + (rule.includes('include') ? '../other.rs:\\n' : ''));
`;
const WORLDD = `#!/usr/bin/env node
const { readFileSync } = require('node:fs'), { basename, join } = require('node:path'), dir = process.argv[4];
const made = readFileSync(join(dir, basename(dir).replaceAll('-', '_') + '.wasm'), 'utf8');
if (process.argv[3] !== '--check' || made.includes('OPEN')) { console.error('worldd addon: addon-imports: it asks for env.open'); process.exit(1); }
console.log('a world takes it');
`;

function checkout(t) {
  const root = mkdtempSync(join(tmpdir(), 'addon-check-')); t.after(() => rmSync(root, { recursive: true, force: true }));
  const put = (file, text, mode) => { mkdirSync(dirname(join(root, file)), { recursive: true }); writeFileSync(join(root, file), text); if (mode) chmodSync(join(root, file), mode); };
  const git = (...args) => execFileSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.com', '-c', 'commit.gpgsign=false', ...args], { cwd: root, encoding: 'utf8', stdio: 'pipe' });
  for (const file of ['v2/addons/check.mjs', 'v2/addons/build.sh', 'tools/lib/addons.mjs', '.github/scripts/guards.mjs', '.github/guards/media-allowlist.txt']) { mkdirSync(dirname(join(root, file)), { recursive: true }); cpSync(join(REPO, file), join(root, file)); }
  put('bin/package.json', '{"type":"commonjs"}'); put('bin/rustc', RUSTC, 0o755); put('bin/worldd', WORLDD, 0o755); put('.gitignore', 'bin/\n'); put('v2/engine.rs', 'the engine'); put('v2/rust-toolchain.toml', '[toolchain]\nchannel = "1.2.3"\n');
  git('init', '-q', '-b', 'main'); git('remote', 'add', 'origin', 'https://github.com/soulsimulation/soulsimulation.git'); git('add', '-A'); git('commit', '-qm', 'main'); git('update-ref', 'refs/remotes/origin/main', 'HEAD'); git('switch', '-qc', 'mine');
  const env = { ...process.env, RUSTUP_TOOLCHAIN: '', PATH: join(root, 'bin') + delimiter + process.env.PATH };
  return {
    root, put, git, env,
    addon(rule, made = rule.toUpperCase()) { const module = WASM + made; put('v2/addons/late-fog/rule.rs', rule); put('v2/addons/late-fog/days.json', '{}'); put('v2/addons/late-fog/late_fog.wasm', module); },
    commit() { git('add', '-Af'); git('reset', '-q', '--', 'bin'); git('commit', '-qm', 'mine'); },
    ask(name = 'late-fog', ...more) { const r = spawnSync(process.execPath, ['v2/addons/check.mjs', name, '--worldd', join(root, 'bin/worldd'), ...more], { cwd: root, env, encoding: 'utf8' }); return { code: r.status, said: r.stdout + r.stderr, no: r.stdout.split('\n').filter(l => l.startsWith('NO ')).length }; },
  };
}

test('one that is right: three times ok, and what follows on GitHub is said', (t) => {
  const c = checkout(t); c.addon('fog'); c.commit();
  const { code, said, no } = c.ask();
  assert.equal(code, 0, said); assert.equal(no, 0); assert.equal(said.match(/^ok /gm).length, 3);
  assert.match(said, /nothing else since origin\/main: a new one/); assert.match(said, /a maintainer decides/);
  assert.equal(c.git('status', '--porcelain'), '', 'it leaves nothing behind');
});

test('build.sh makes a file, not a program, though the compiler marks it as one', (t) => {
  const c = checkout(t); c.addon('fog'); const module = join(c.root, 'v2/addons/late-fog/late_fog.wasm'); rmSync(module);
  execFileSync(join(c.root, 'v2/addons/build.sh'), ['late-fog'], { env: c.env, stdio: 'pipe' });
  assert.equal(statSync(module).mode & 0o777, 0o644);
});

test('one that is right gets the text of its pull request: its name, its own first lines, and the folder others find it by', (t) => {
  const c = checkout(t); c.addon('//! Late fog: fog from ten\n//! in the evening.\n//!\n//! How it is asked.\nfog'); c.commit();
  const text = c.ask().said.split('while it waits.\n\n')[1];
  assert.match(text, /^title: Add-on: late-fog\n\nLate fog: fog from ten in the evening\.\n\nIt changes only `v2\/addons\/late-fog`\. a world takes it\n/);
  assert.match(c.ask().said, /Nothing is sent by this\. .*sent on their yes/);
  assert.match(text, /#<the issue it was claimed on>/); assert.doesNotMatch(text, /How it is asked/);
  c.put('v2/engine.rs', 'the engine, always foggy'); c.commit();
  assert.doesNotMatch(c.ask().said, /Add-on: late-fog/, 'one that is not right gets none');
});

test('a rule changed after its module was made: worldd alone takes it, this says how to mend it', (t) => {
  const c = checkout(t); c.addon('fog, later', 'FOG'); c.commit();
  assert.equal(spawnSync(join(c.root, 'bin/worldd'), ['addon', '--check', join(c.root, 'v2/addons/late-fog')]).status, 0);
  const { code, said, no } = c.ask();
  assert.equal(code, 1); assert.equal(no, 1, said); assert.match(said, /late_fog\.wasm is not what rule\.rs builds.*v2\/addons\/build\.sh late-fog/);
  assert.equal(readFileSync(join(c.root, 'v2/addons/late-fog/late_fog.wasm'), 'utf8'), WASM + 'FOG', 'the module is left as it is');
});

test('one that reaches outside its folder is stopped by the guard; one that asks for a file by the world', (t) => {
  const c = checkout(t); c.addon('fog'); c.put('v2/engine.rs', 'the engine, always foggy'); c.commit();
  let r = c.ask(); assert.equal(r.code, 1); assert.equal(r.no, 1, r.said); assert.match(r.said, /NO {2}v2\/engine\.rs: outside the add-on's own folder/);
  const d = checkout(t); d.addon('open a file'); d.commit();
  r = d.ask(); assert.equal(r.code, 1); assert.equal(r.no, 1, r.said); assert.match(r.said, /NO {2}worldd addon: addon-imports/);
});

test('all that is wrong is said at once', (t) => {
  const c = checkout(t); c.addon('include fog and open', 'OPEN'); c.put('v2/addons/late-fog/notes.txt', 'mine'); c.commit();
  const { said, no } = c.ask();
  assert.equal(no, 3, said); assert.match(said, /notes\.txt: an add-on is/); assert.match(said, /takes in more than itself/); assert.match(said, /addon-imports/);
});

test('what is not committed is not sent: a folder kept out of sight, and a change since the commit', (t) => {
  const c = checkout(t); c.addon('fog'); c.put('.git/info/exclude', 'v2/addons/late-fog/\n');
  assert.match(c.ask().said, /nothing of v2\/addons\/late-fog is committed since origin\/main\. Commit it: git add -f/);
  c.commit(); assert.equal(c.ask().code, 0);
  c.addon('fog, later'); let r = c.ask(); assert.equal(r.no, 1, r.said); assert.match(r.said, /isn't as it is committed/);
  c.commit(); c.put('v2/addons/late-fog/notes.txt', 'mine'); r = c.ask(); assert.equal(r.no, 1, r.said); assert.match(r.said, /notes\.txt/);
});

test('the official main is upstream/main where a fork is origin; without either it says so; no compiler, no worldd, a wrong name', (t) => {
  const c = checkout(t); c.addon('fog'); c.commit(); c.git('update-ref', 'refs/remotes/upstream/main', 'refs/remotes/origin/main'); c.git('update-ref', 'refs/remotes/origin/main', 'HEAD');
  assert.match(c.ask().said, /since upstream\/main: a new one/);
  assert.match(c.ask('late-fog', '--base', 'nowhere').said, /nowhere: not in this checkout/);
  c.git('update-ref', 'refs/remotes/elsewhere/main', c.git('commit-tree', '-m', 'cut short', 'HEAD^{tree}').trim());
  let r = c.ask('late-fog', '--base', 'elsewhere/main'); assert.equal(r.no, 1, r.said); assert.match(r.said, /cut short.*git fetch --unshallow/);
  c.git('update-ref', '-d', 'refs/remotes/upstream/main'); c.git('update-ref', '-d', 'refs/remotes/origin/main');
  assert.match(c.ask().said, /the official main is not known here/);
  c.addon('no rust'); assert.match(c.ask().said, /rule\.rs does not build:\n {4}error: expected item/);
  assert.match(c.ask('late-fog', '--worldd', '/nowhere/worldd').said, /usage/);
  for (const name of ['Late', '../x', 'none-such']) assert.equal(c.ask(name).code, 2, name);
  r = spawnSync(process.execPath, ['v2/addons/check.mjs', 'late-fog', '--worldd', '/nowhere/worldd'], { cwd: c.root, env: c.env, encoding: 'utf8' });
  assert.match(r.stdout, /\/nowhere\/worldd: not found/);
});

test('a fork as origin does not stand for the official main: what lies on its main already is counted', (t) => {
  const c = checkout(t); c.put('v2/engine.rs', 'the engine, always foggy'); c.commit();
  c.git('update-ref', 'refs/official', 'refs/remotes/origin/main'); c.git('update-ref', 'refs/remotes/origin/main', 'HEAD'); c.addon('fog'); c.commit();
  for (const url of ['https://github.com/someone/soulsimulation.git', 'git@github.com:not-soulsimulation/soulsimulation.git', '../soulsimulation']) {
    c.git('remote', 'set-url', 'origin', url); const { code, said, no } = c.ask();
    assert.equal(code, 1, url); assert.equal(no, 1, said); assert.match(said, /the official main is not known here.*--base/);
  }
  assert.match(c.ask('late-fog', '--base', 'refs/official').said, /NO {2}v2\/engine\.rs: outside/);
  c.git('update-ref', 'refs/remotes/origin/main', 'refs/official');
  for (const url of ['git@github.com:soulsimulation/soulsimulation.git', 'https://github.com/SoulSimulation/soulsimulation']) {
    c.git('remote', 'set-url', 'origin', url); assert.match(c.ask().said, /NO {2}v2\/engine\.rs: outside/, url);
  }
});

test("another compiler than GitHub's is told, though its module is the same", (t) => {
  const c = checkout(t); c.addon('fog'); c.commit(); c.env.RUSTUP_TOOLCHAIN = '1.2.4';
  const { code, said, no } = c.ask();
  assert.equal(code, 1); assert.equal(no, 1, said); assert.match(said, /rustc here is 1\.2\.4, and GitHub builds with 1\.2\.3/);
});

test('the two guards of every pull request are asked too: a name the engine uses, a home folder in a text', (t) => {
  const c = checkout(t); c.put('v2/a.test.mjs', "'v2/addons/late-fog/rule.rs'"); c.commit(); c.git('update-ref', 'refs/remotes/origin/main', 'HEAD'); c.addon('fog'); c.commit();
  let r = c.ask(); assert.equal(r.code, 1); assert.equal(r.no, 1, r.said); assert.match(r.said, /v2\/a\.test\.mjs names[^]*give the add-on another one/);
  const d = checkout(t); d.addon('fog'); d.put('v2/addons/late-fog/README.md', ['made in', '', 'Users', 'somebody', 'fog'].join('/')); d.commit();
  r = d.ask(); assert.equal(r.code, 1); assert.equal(r.no, 1, r.said); assert.match(r.said, /README\.md/);
});
