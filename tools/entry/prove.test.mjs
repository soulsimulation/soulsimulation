// On a fresh clone prove.mjs says that the packages are missing, and with which command they come (#10183).
import test from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {cpSync, existsSync, mkdtempSync, realpathSync, rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {fileURLToPath} from 'node:url';

const root = fileURLToPath(new URL('../../', import.meta.url));

test('without the packages, prove.mjs answers one line with the command that installs them', () => {
  // The files it reads, in a folder with no node_modules in it or above it.
  const dir = realpathSync(mkdtempSync(join(tmpdir(), 'prove-')));
  try {
    for (const part of ['tools', 'packages', 'content/kinds', 'package.json']) {
      cpSync(join(root, part), join(dir, part), {recursive: true, filter: from => !/[/\\](?:node_modules|target|dist)$/.test(from)});
    }
    const run = (...args) => spawnSync(process.execPath, args, {cwd: dir, encoding: 'utf8'});
    const said = run('tools/entry/prove.mjs', 'kitchen');
    assert.equal(said.status, 2, said.stderr);
    assert.equal(said.stderr.includes('ERR_MODULE_NOT_FOUND'), false, said.stderr);
    assert.equal(said.stdout.trim().split('\n').length, 1);
    assert.match(JSON.parse(said.stdout).error, /not installed: run `pnpm install --frozen-lockfile`/);
    // Imported by another tool, it throws the same words and ends no one's process.
    const used = run('--input-type=module', '-e', "await import('./tools/entry/prove.mjs').then(() => console.log('loaded'), e => console.log(e.message));");
    assert.equal(used.status, 0, used.stderr);
    assert.match(used.stdout, /pnpm install --frozen-lockfile/);
  } finally { rmSync(dir, {recursive: true, force: true}); }
});

test('with the packages, it loads and goes on to its target', {skip: !existsSync(join(root, 'node_modules')) && 'no packages here'}, () => {
  const said = spawnSync(process.execPath, ['tools/entry/prove.mjs', 'no-such-family'], {cwd: root, encoding: 'utf8'});
  assert.equal(said.status, 2, said.stderr);
  assert.match(JSON.parse(said.stdout).error, /no such family, folder or file: no-such-family/);
});
