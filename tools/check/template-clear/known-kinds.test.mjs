// The list of kinds a release knows and no library offers (content/known-kinds.json, #11113) against every template: one
// that brings a kind the list lacks is named. Beside the templates' other check, whose job runs on a change to them.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { factsOf, templates } from './clear.mjs';

const root = fileURLToPath(new URL('../../../', import.meta.url)), dir = 'worlds/templates';

test('every kind of a template is in the library or on the list, and the list is in order', () => {
  const tmp = mkdtempSync(join(tmpdir(), 'known-kinds-'));
  const check = (...files) => { const r = spawnSync(process.execPath, ['v2/tools/import-eden/export/known-kinds.ts', '--check', ...files], { cwd: root, encoding: 'utf8' }); return [r.status, r.stdout + r.stderr]; };
  try {
    const kept = readdirSync(join(root, dir)).map((d) => `${dir}/${d}/facts.json`).filter((f) => existsSync(join(root, f)));
    assert.ok(kept.length >= 2);
    const made = templates().map((t) => { const f = join(tmp, `${t}.json`); writeFileSync(f, JSON.stringify(factsOf(t))); return f; });
    assert.deepEqual(check(...kept, ...made), [0, ''], 'run known-kinds.ts on the facts of the templates named');
    const other = join(tmp, 'other.json');
    writeFileSync(other, JSON.stringify({ kinds: [{ ref: 'eden-not-listed@1', hash: '1', name: 'eden:not_listed', slots: 0 }], things: [], ground: { defs: [{ ref: 'eden-not-listed@1', body: '{"hash":"2"}' }] } }));
    assert.deepEqual(check(other), [1, 'other.json: eden:not_listed is neither in the library nor on the list\n']);
  } finally { rmSync(tmp, { recursive: true, force: true }); }
});
