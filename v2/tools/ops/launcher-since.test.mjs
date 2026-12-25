// How old a machine's launcher is (#9982): from a hash a release names, from the install run under way when it was
// laid, and from the date alone. A stand-in history and stand-in runs.
import { strict as assert } from 'node:assert';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { after, test } from 'node:test';
import { since } from './launcher-since.mjs';

const repo = mkdtempSync(join(tmpdir(), 'launcher-since-'));
after(() => rmSync(repo, { recursive: true, force: true }));
const git = (env, ...a) => execFileSync('git', ['-C', repo, '-c', 'user.name=t', '-c', 'user.email=t@example.com', '-c', 'commit.gpgsign=false', '-c', 'core.hooksPath=/dev/null', ...a], { encoding: 'utf8', env: { ...process.env, ...env } }).trim();
const T = 1_790_000_000; // seconds; one commit an hour from here
let n = 0;
const commit = (subject, files) => {
  for (const [f, text] of Object.entries(files)) { mkdirSync(dirname(join(repo, f)), { recursive: true }); writeFileSync(join(repo, f), text); }
  const at = `${T + 3600 * n++} +0000`;
  git({}, 'add', '-A');
  git({ GIT_AUTHOR_DATE: at, GIT_COMMITTER_DATE: at }, 'commit', '-q', '-m', subject);
  return git({}, 'rev-parse', 'HEAD');
};
git({}, 'init', '-q');
const first = commit('the first', {
  'v2/crates/supervisor/Cargo.toml': '[dependencies]\nsim = { path = "../sim" }\n[dev-dependencies]\nworldd = { path = "../worldd" }\n',
  'v2/crates/sim/Cargo.toml': '[dependencies]\nground = { path = "../ground" }\n', 'v2/crates/ground/Cargo.toml': '',
  'v2/crates/supervisor/src/main.rs': '1', 'v2/crates/worldd/src/a.rs': '1',
});
const second = commit('A launcher change (#11)', { 'v2/crates/supervisor/src/main.rs': '2' });
commit('A unit change (#12)', { 'v2/tools/ops/units/worldd@.service': '1' });
commit('A crate below it (#13)', { 'v2/crates/ground/src/a.rs': '1' });
const last = commit('Neither (#14)', { 'v2/crates/worldd/src/a.rs': '2', 'v2/tools/ops/units/souls-cost.service': '1' });
const iso = (s) => new Date(s * 1000).toISOString();
const none = () => { throw Error('no gh'); };

test('a release on the machine names the hash: that commit, and what touched the launcher since', () => {
  const said = since('commit', first, { repo, runs: none });
  assert.match(said[0], new RegExp(`^This machine's launcher is the one of ${first.slice(0, 12)} \\(.*\\), by its hash`));
  assert.match(said[1], new RegExp(`up to ${last.slice(0, 12)}, 2 changes touched it or its unit files, and none is in force there:$`));
  assert.deepEqual(said.slice(2, 4).map((l) => l.replace(/^ {2}\S+ /, '')), ['A launcher change (#11)', 'A unit change (#12)']);
  assert.match(said[4], /^1 more touched the crates it is built with \(ground, sim\)/);
  assert.equal(said.length, 5);
  assert.deepEqual(since('commit', last, { repo, runs: none }).slice(1), [`Since then, up to ${last.slice(0, 12)}, no change touched it or its unit files.`]);
});

test('no release names it: the install run under way when it was laid, else the last commit before', () => {
  const at = T + 3600 * 2.5; // after the third commit; the run had taken the second
  const runs = () => [{ headSha: last, createdAt: iso(T + 90_000), updatedAt: iso(T + 90_400) }, { headSha: second, createdAt: iso(at - 300), updatedAt: iso(at + 60) }];
  const said = since('laid', String(at), { repo, runs });
  assert.match(said[0], new RegExp(`the one of ${second.slice(0, 12)} .*by the install run that was under way`));
  assert.match(said[1], /1 change touched it/);
  for (const r of [none, () => []]) assert.match(since('laid', String(at), { repo, runs: r })[0], /or an earlier one: it was laid .* no install run is known/);
});

test('words it does not know and a commit that is not here are refused', () => {
  for (const [k, v] of [['commit', 'abc'], ['laid', 'x'], ['other', '1']]) assert.throws(() => since(k, v, { repo, runs: none }), /commit <40 hex digits>/);
  assert.throws(() => since('commit', 'f'.repeat(40), { repo, runs: none }), /git fetch first/);
});
