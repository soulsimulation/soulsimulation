import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { addedLines, addonOf, checkAddon, checkLedger, checkPaths, checkScrub, groupKills, ledgerEntries, rawChanges, readAllowlist, scrubLine, sniffModule } from './guards.mjs';

test('path guard flags databases, state files, env files and unlisted media', () => {
  const allow = readAllowlist('# comment\napps/web/pwa/icon-192.png\n');
  const files = ['a/world.sqlite', 'b/x.db-wal', 'c/.eden-agent.json', '.eden-god.json', '.env', 'apps/x/.env.local',
    '.env.example', 'apps/web/pwa/icon-192.png', 'worlds/mars/hall.glb', 'docs/a.md', 'tools/blob'];
  const problems = checkPaths(files, allow, f => f === 'tools/blob');
  const flagged = problems.map(p => p.split(':')[0]);
  assert.deepEqual(flagged, ['a/world.sqlite', 'b/x.db-wal', 'c/.eden-agent.json', '.eden-god.json', '.env', 'apps/x/.env.local',
    'worlds/mars/hall.glb', 'tools/blob']);
});

test("path guard passes an add-on's own module, and no other module (#10896)", () => {
  const good = 'v2/addons/late-fog/late_fog.wasm';
  const elsewhere = ['v2/addons/late-fog/other.wasm', 'v2/addons/late-fog/deep/late_fog.wasm', 'v2/addons/late_fog.wasm',
    'v2/addons/Late/Late.wasm', 'v2/crates/worldd/late_fog.wasm', 'v2/tools/addons/late-fog/late_fog.wasm', 'content/kinds/games/late_fog.wasm'];
  assert.equal(addonOf(good), 'late-fog');
  const check = (files, module = () => true, by = () => []) => checkPaths(files, new Set(), () => true, module, by).map(p => p.split(':')[0]);
  assert.deepEqual(check([good, ...elsewhere]), elsewhere);
  // Not a module, whatever it is called; and one the engine's own code names.
  assert.deepEqual(check([good], () => false), [good]);
  assert.match(checkPaths([good], new Set(), () => true, () => true, name => [`${name}.rs`])[0], /^v2\/addons\/late-fog\/late_fog\.wasm: an add-on's module that late-fog\.rs names/);
});

test('a module is one by its first bytes and has at most 1 MiB (#10896)', () => {
  const dir = mkdtempSync(join(tmpdir(), 'guards-module-')), file = join(dir, 'late_fog.wasm');
  const is = (head, length) => { writeFileSync(file, Buffer.concat([Buffer.from(head, 'latin1'), Buffer.alloc(length - head.length)])); return sniffModule(file); };
  const head = '\0asm\x01\0\0\0';
  try {
    assert.deepEqual([is(head, 1 << 20), is(head, (1 << 20) + 1), is('\x7fELF\x01\0\0\0', 100)], [true, false, false]);
  } finally { rmSync(dir, { recursive: true }); }
});

test('an add-on handed in changes its own folder and nothing else (#10896)', () => {
  const plain = (...files) => files.map(file => ({ file, was: '000000', mode: '100644' }));
  const own = plain('v2/addons/late-fog/rule.rs', 'v2/addons/late-fog/days.json', 'v2/addons/late-fog/late_fog.wasm');
  assert.deepEqual(checkAddon(own), { name: 'late-fog', isNew: true, problems: [] });
  // One that is there already is told from a new one, also when only its page is added.
  for (const changes of [own.map(c => ({ ...c, was: '100644' })), [own[0], { ...own[1], was: '100644' }, own[2]], plain('v2/addons/late-fog/README.md')]) {
    assert.deepEqual(checkAddon(changes), { name: 'late-fog', isNew: false, problems: [] });
  }
  assert.deepEqual(checkAddon(own.map(c => ({ ...c, mode: '100755' }))).problems, [], 'as a compiler writes a module');
  assert.deepEqual(checkAddon([...own, ...plain('v2/addons/late-fog/README.md')]).problems, []);
  for (const [changes, why] of [
    [[...own, ...plain('v2/crates/sim/src/daylight/mod.rs')], /^v2\/crates\/sim\/src\/daylight\/mod\.rs: outside the add-on's own folder v2\/addons\/late-fog\/, so this is an engine change/],
    [[...own, ...plain('.github/workflows/addon.yml', 'v2/addons/build.sh')], /addon\.yml and 1 more: outside/],
    [[...own, ...plain('v2/addons/early-fog/rule.rs')], /late-fog, early-fog: one add-on at a time/],
    [[...own, ...plain('v2/addons/late-fog/build.rs')], /build\.rs: an add-on is rule\.rs, days\.json or paces\.json or acts\.json, late_fog\.wasm/],
    [[...own, ...plain('v2/addons/late-fog/.cargo/config.toml')], /config\.toml: an add-on is/],
    [[...own.slice(1), { file: own[0].file, mode: '120000' }], /rule\.rs: a link/],
    [[...own.slice(1), { file: own[0].file, mode: '000000' }], /rule\.rs: taken away/],
    [plain('v2/addons/build.sh'), /^no add-on/],
  ]) {
    const { problems } = checkAddon(changes);
    assert.equal(problems.length, 1, problems.join('\n'));
    assert.match(problems[0], why);
  }
  // One for paces has `paces.json` in its place, and never both; a change may not turn the one into the other.
  const paced = plain('v2/addons/late-fog/rule.rs', 'v2/addons/late-fog/paces.json', 'v2/addons/late-fog/late_fog.wasm');
  assert.deepEqual(checkAddon(paced), { name: 'late-fog', isNew: true, problems: [] });
  for (const [changes, why] of [
    [[...own, paced[1]], /late-fog\/paces\.json: an add-on is/],
    [[{ ...own[1], mode: '000000' }, paced[1]], /late-fog\/days\.json: an add-on is/],
    [[{ ...paced[1], mode: '000000' }, own[1]], /late-fog\/paces\.json: an add-on is/],
    [[{ ...paced[1], mode: '000000' }], /late-fog\/paces\.json: an add-on is/],
    [[...paced, ...plain('v2/addons/late-fog/build.rs')], /build\.rs: an add-on is/],
    [[...paced, ...plain('v2/addons/late-fog/other.wasm')], /other\.wasm: an add-on is/],
    [[...paced, ...plain('v2/addons/late-fog/pace.json')], /pace\.json: an add-on is/],
    [[...paced, ...plain('v2/addons/late-fog/deep/paces.json')], /deep\/paces\.json: an add-on is/],
    [[paced[0], { ...paced[1], mode: '120000' }, paced[2]], /paces\.json: a link \(mode 120000\)/],
    [[...paced, ...plain('v2/crates/sim/src/gaits/mod.rs')], /gaits\/mod\.rs: outside the add-on's own folder/],
    [[...paced, ...plain('v2/addons/early-fog/paces.json')], /one add-on at a time/],
    [[...paced, ...plain('v2/addons/late-fog/acts.json')], /late-fog\/acts\.json: an add-on is/],
    [[...own, ...plain('v2/addons/late-fog/acts.json')], /late-fog\/acts\.json: an add-on is/],
  ]) {
    const { problems } = checkAddon(changes);
    assert.equal(problems.length, 1, problems.join('\n'));
    assert.match(problems[0], why);
  }
  // And one for acts `acts.json` (#11558).
  const acts = paced.map(c => ({ ...c, file: c.file.replace('paces', 'acts') }));
  assert.deepEqual(checkAddon(acts), { name: 'late-fog', isNew: true, problems: [] });
  const [rule, test, module] = acts, there = c => ({ ...c, was: '100644' });
  for (const [changes, why] of [
    [[...acts, own[1]], /late-fog\/acts\.json: an add-on is/],
    [[...acts, paced[1]], /late-fog\/acts\.json: an add-on is/],
    [[...acts, own[1], paced[1]], /late-fog\/acts\.json: an add-on is/],
    [[...acts, ...plain('v2/addons/late-fog/tides.json')], /tides\.json: an add-on is/],
    [[rule, ...plain('v2/addons/late-fog/tides.json'), module], /tides\.json: an add-on is/],
    [[...acts, ...plain('v2/addons/late-fog/ACTS.json')], /ACTS\.json: an add-on is/],
    [[rule, ...plain('v2/addons/late-fog/ACTS.json'), module], /ACTS\.json: an add-on is/],
    [[...acts, ...plain('v2/addons/late-fog/acts.json5')], /acts\.json5: an add-on is/],
    [[...acts, ...plain('v2/addons/late-fog/my-acts.json')], /my-acts\.json: an add-on is/],
    [[...acts, ...plain('v2/addons/late-fog/deep/acts.json')], /deep\/acts\.json: an add-on is/],
    [[...acts, ...plain('v2/addons/acts.json')], /^v2\/addons\/acts\.json: outside/],
    [[...acts, ...plain('v2/crates/worldd/acts.json')], /worldd\/acts\.json: outside/],
    [[...acts, ...plain('v2/addons/early-fog/acts.json')], /one add-on at a time/],
    [[rule, { ...test, mode: '120000' }, module], /acts\.json: a link \(mode 120000\)/],
    [[{ ...there(test), mode: '000000' }], /late-fog\/acts\.json: an add-on is/],
    [[there(rule), { ...there(own[1]), mode: '000000' }, test], /days\.json: an add-on is/],
  ]) {
    assert.match(checkAddon(changes).problems.join('\n'), new RegExp(why.source, 'm'));
  }
  const raw = [':000000 100644 0000000 1111111 A', own[0].file, ':100644 000000 1111111 0000000 D', 'v2/addons/late-fog/a b', ''].join('\0');
  assert.deepEqual(rawChanges(raw), [{ was: '000000', mode: '100644', file: own[0].file }, { was: '100644', mode: '000000', file: 'v2/addons/late-fog/a b' }]);
});

test('scrub guard flags private values', () => {
  const home = ['', 'Users', 'alice', 'x'].join('/');
  assert.deepEqual(scrubLine(`open ${home}`), ['home path']);
  assert.deepEqual(scrubLine('see ~/Eden/' + 'team/notes.md'), ['private workspace path']);
  assert.deepEqual(scrubLine('see ~/' + 'workspace/project'), ['private workspace path']);
  assert.deepEqual(scrubLine('host 93.184.215.14 here'), ['public IP address']);
  assert.deepEqual(scrubLine('box.tail1234.ts' + '.net'), ['private host name']);
  assert.deepEqual(scrubLine('ssh root' + '@prodbox'), ['ssh target']);
  assert.deepEqual(scrubLine('mail alice' + '@mail.com'), ['email address']);
});

test('scrub guard passes neutral and documentation values', () => {
  for (const line of [
    'listen on 127.0.0.1:4000 or 0.0.0.0', 'docs use 192.0.2.10 and 10.0.0.2', 'version 1.2.3', 'node@22.20.0',
    'import x from "@souls/web"', 'Co-Authored-By: Claude <noreply' + '@anthropic.com>', 'by someone' + '@users.noreply.github.com',
    'path /Users/you/project', 'git' + '@github.com:owner/repo.git', 'v1.2.3.4', 'resolver 8.8.8.8', 'key 7.2.3.0', 'fixture 93.184.215.14 # scrub-guard: allow',
    'unit sim-worlds' + '@production.service', 'https://user:pw' + '@host.example', '/home/sim/sim.env', 'rot=R' + '@np.array(row)', 'c=world' + '@f.center;', 'root' + '@unreachable.invalid',
  ]) assert.deepEqual(scrubLine(line), [], line);
});

test('scrub guard allows the product folder ~/souls and nothing near it', () => {
  for (const line of [
    'node ~/.souls/soul.mjs pair <world> --name X',
    'curl -fsS --create-dirs -o ~/.souls/soul.mjs <world>/soul.mjs',
    'the one home, ~/.souls/',
    'cd $HOME/souls && ls ${HOME}/souls/ %USERPROFILE%\\souls\\soul.mjs',
  ]) assert.deepEqual(scrubLine(line), [], line);
  for (const line of ['~/souls-work/x', '~/soulsX/y', '$HOME/work/souls/z', '~/Souls/x', '~/souls.bak/x'])
    assert.deepEqual(scrubLine(line), ['private workspace path'], line);
});

test('added lines carry file and line numbers; guard files are skipped', () => {
  const diff = [
    'diff --git a/x.md b/x.md', '--- a/x.md', '+++ b/x.md', '@@ -1,0 +5,2 @@', '+ok line', '+ip 93.184.215.14',
    'diff --git a/.gitleaks.toml b/.gitleaks.toml', '--- a/.gitleaks.toml', '+++ b/.gitleaks.toml', '@@ -0,0 +1 @@', '+93.184.215.14',
  ].join('\n');
  const lines = addedLines(diff);
  assert.deepEqual(lines.map(l => `${l.file}:${l.line}`), ['x.md:5', 'x.md:6', '.gitleaks.toml:1']);
  assert.deepEqual(checkScrub(lines), ['x.md:6: public IP address']);
});

test('scrub guard: workspace paths and SSH targets beyond the service users, with placeholders allowed', () => {
  for (const line of ['cd ~/' + 'Projects/app', 'see $HOME/' + 'code/app', 'ssh -p 2222 someuser' + '@some-host', 'x someuser' + '@192.168.' + '7.8'])
    assert.ok(scrubLine(line).length, line);
  for (const line of ['cache ~/.cache/sim-assets', 'set $HOME/.config/tool', 'clone into ~/<project>', 'a bare ~/ prefix',
    'ssh user' + '@host', 'ssh -T git' + '@github.com', 'pnpm add foo' + '@latest', 'ssh deploy' + '@<host>'])
    assert.deepEqual(scrubLine(line), [], line);
});

const entry = (family, n, hex, id = n === 1 ? family : `${family}-${n}`) => ` {id:'${id}',family:'${family}',n:${n},asset:'body_${hex.repeat(64)}'},`;
const ledger = (...lines) => `export type CoreRevision={readonly id:string};\nexport const CORE_REVISIONS:readonly CoreRevision[]=Object.freeze([\n${lines.join('\n')}\n].map(r=>Object.freeze(r)));\n`;
const pip = entry('pip', 1, 'a'), ghost = entry('ghost', 1, 'b'), base = ledger(pip, ghost);

test('ledger guard reads the real ledger', () => {
  const entries = ledgerEntries(readFileSync(new URL('../../tools/make/body-authoring/admit/core-revisions.ts', import.meta.url), 'utf8'));
  assert.ok(entries.length >= 4);
  assert.deepEqual(Object.keys(entries[0]), ['id', 'family', 'n', 'asset']);
  assert.equal(entries[0].id, 'pip');
});

// Text only: nothing here is run (#8748).
const GROUP_KILLS = [
  'let _ = Command::new("kill")\n    .args(["-9", &format!("-{}", self.child.id())])\n    .status();',
  'let _ = Command::new("/bin/kill")\n    .args(["-KILL", &format!("-{}", self.child.id())])',
  'Command::new("kill")\n    .args([\n        "-9",\n        &format!("-{pid}"),\n    ])',
  'Command::new("kill").arg("-9").arg(format!("-{pid}"))',
  'Command::new("kill").args(["-s", "KILL", &format!("-{pid}")])',
  "execFileSync('kill', ['-9', `-${pid}`])", "spawnSync('/bin/kill', ['-TERM', '-' + pid])", "execFileSync('kill', ['-9', String(-pid)])",
  'subprocess.run(["kill", "-9", f"-{pid}"])',
  'kill -9 -$pid', 'kill -TERM "-$pgid" 2>/dev/null', 'kill -s KILL -"$pid"', '/bin/kill -KILL -${pid}', 'kill -0 -199991', 'kill -$SIG -$(cat pid)',
];
test('scrub guard: a group is never ended through `kill` without `--` (#8748)', () => {
  for (const text of GROUP_KILLS) {
    const lines = text.split('\n').map((t, i) => ({ file: 'v2/crates/x/tests/a.rs', line: 40 + i, text: t }));
    const got = checkScrub(lines);
    assert.equal(got.length, 1, text);
    assert.match(got[0], /^v2\/crates\/x\/tests\/a\.rs:40: group kill without `--`/, text);
  }
  for (const text of [
    'kill -9 -- -$pid', 'kill -TERM -- "-$pgid" 2>/dev/null', 'kill -- -$pid', 'kill -9 "$pid"', 'kill -0 "$pid" 2>/dev/null || die', 'kill -$SIG $pid',
    'systemctl kill -s KILL souls.service', 'systemctl kill --kill-whom=main -s KILL a.service', 'pkill -KILL -f -- "--home /dev/shm/x-$pgid-"',
    'Command::new("kill").args(["-STOP", &pid]).status();', 'Command::new("/bin/kill")\n    .args(["-TERM", &self.child.id().to_string()])',
    'Command::new("kill").args(["-9", "--", &format!("-{pid}")])', "process.kill(-child.pid, 'SIGKILL')", "execFileSync('kill', ['-9', '--', `-${pid}`])",
  ]) assert.deepEqual(groupKills(text), [], text);
});

test('no tracked source ends a group through `kill` without `--` (#8748)', () => {
  const root = fileURLToPath(new URL('../../', import.meta.url));
  const files = execFileSync('git', ['ls-files', '-z', '--', 'v2', 'tools', '.github', '.claude'], { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 })
    .split('\0').filter(f => /\.(rs|[cm]?[jt]s|tsx|sh|py|ya?ml|service|md)$/.test(f) && !f.startsWith('.github/scripts/guards.'));
  assert.ok(files.includes('v2/crates/worldd/tests/host_faults.rs') && files.length > 1000, `${files.length} files read`);
  assert.deepEqual(files.flatMap(f => groupKills(readFileSync(root + f, 'utf8')).map(n => `${f}:${n}`)), []);
});

test('ledger guard passes an unchanged ledger, an append, and a file the base does not have', () => {
  assert.deepEqual(checkLedger(base, base), []);
  assert.deepEqual(checkLedger(base, ledger(pip, ghost, entry('pip', 2, 'c'))), []);
  assert.deepEqual(checkLedger(null, base), []);
});

test('ledger guard fails a changed, removed or reordered released entry (#845)', () => {
  const cases = {
    asset: ledger(entry('pip', 1, 'c'), ghost),
    id: ledger(entry('pip', 1, 'a', 'pip-x'), ghost),
    family: ledger(entry('pop', 1, 'a', 'pip'), ghost),
    number: ledger(entry('pip', 2, 'a', 'pip'), ghost),
    removed: ledger(pip),
    'removed first': ledger(ghost),
    reordered: ledger(ghost, pip),
    'inserted before': ledger(entry('new', 1, 'c'), pip, ghost),
  };
  for (const [what, head] of Object.entries(cases)) assert.ok(checkLedger(base, head).length, what);
});

test('ledger guard fails closed: comments, deletion and an unreadable shape never pass', () => {
  assert.ok(checkLedger(base, ledger(pip, `//${ghost}`)).length, 'commented out');
  assert.ok(checkLedger(base, ledger(pip, `/*${ghost}*/`)).length, 'block comment');
  assert.ok(checkLedger(base, null).length, 'file deleted');
  assert.ok(checkLedger(base, ledger(pip, ghost.replace("n:1", "n:1,note:'x'"))).length, 'an entry it cannot read');
  assert.ok(checkLedger('export const CORE_REVISIONS=load();', base).length, 'nothing readable at the base');
});
