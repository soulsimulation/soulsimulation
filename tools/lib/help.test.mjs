// A hand tool asked for `--help` answers with the comment at the top of its file, ends with 0 and starts none of its work.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { headComment } from './help.mjs';

const ROOT = fileURLToPath(new URL('../../', import.meta.url));
// The tools AGENTS.md and the first pages of the documents tell one to start.
const TOOLS = ['tools/proof/publication.mjs', 'tools/proof/tier.mjs', 'tools/test-harness/bundle-budget/budget.mjs', 'tools/entry/check.mjs',
  'tools/entry/prove.mjs', 'tools/check/docs/lint.mjs', 'tools/playtest/arena/new-engine/old-page.mjs', 'v2/tools/dev/engine-build.mjs',
  'v2/tools/walk-gate/walk.mjs', 'v2/tools/check/no-dead-paths.mjs'];

test('every tool named here says its form when asked for help', () => {
  for (const tool of TOOLS) {
    const r = spawnSync(process.execPath, [tool, '--help'], { cwd: ROOT, encoding: 'utf8', timeout: 30_000 });
    assert.equal(r.status, 0, `${tool}: ${r.stderr}`);
    assert.ok(r.stdout.includes(`node ${tool}`), `${tool} says how it is started:\n${r.stdout}`);
  }
});

test("ci.sh --help names its legs and the check before a push", { skip: process.platform === 'win32' }, () => {
  const r = spawnSync('bash', ['v2/tools/ci.sh', '--help'], { cwd: ROOT, encoding: 'utf8' });
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /`ci\.sh quick`/);
});

test('the head comment ends at the first line that is none', () => {
  assert.equal(headComment('#!/usr/bin/env node\n// One.\n//   node x.mjs\nimport y;\n// Two.'), 'One.\n  node x.mjs');
});
