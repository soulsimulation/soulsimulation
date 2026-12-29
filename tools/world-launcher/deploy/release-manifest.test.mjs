// One commit built twice is one release: release.sh's own lines, from the finished folder to its RELEASE-MANIFEST.json, on
// two folders whose lists of built files hold the workers in another order, as vite writes them from one build to the next.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = fileURLToPath(new URL('../../../', import.meta.url));
const source = readFileSync(new URL('./release.sh', import.meta.url), 'utf8');
const from = source.indexOf('# Retention is a separate'), to = source.indexOf('if [ -n "$LOCAL" ]; then\n  echo "assembled');
const LIST = {
  'index.html': { file: 'assets/main-1.js', isEntry: true, css: ['assets/b.css', 'assets/a.css'] },
  '_worker_assets/one.worker-2.js': { file: 'assets/one.worker-2.js', isWorker: true },
  '_worker_assets/two.worker-3.js': { file: 'assets/two.worker-3.js', isWorker: true },
};

/** release.sh's lines on a folder with this list (none: a build without one); what its RELEASE-MANIFEST.json says. */
function sealed(t, list) {
  const out = mkdtempSync(join(tmpdir(), 'release-bytes-'));
  t.after(() => rmSync(out, { recursive: true, force: true }));
  mkdirSync(join(out, 'apps/web/dist/.vite'), { recursive: true });
  writeFileSync(join(out, 'apps/web/dist/index.html'), '<!doctype html>');
  const path = join(out, 'apps/web/dist/.vite/manifest.json');
  if (list) writeFileSync(path, JSON.stringify(list, null, 2));
  const r = spawnSync('bash', ['-euo', 'pipefail', '-c', source.slice(from, to)], { encoding: 'utf8', env: { ...process.env, ROOT, OUT: out } });
  assert.equal(r.status, 0, r.stderr);
  return { manifest: readFileSync(join(out, 'RELEASE-MANIFEST.json'), 'utf8'), list: list && JSON.parse(readFileSync(path, 'utf8')) };
}

test('two builds of one commit, their workers listed in another order, are the same release', t => {
  assert.ok(from > 0 && to > from, 'release.sh still has these lines');
  const one = sealed(t, LIST), two = sealed(t, Object.fromEntries(Object.entries(LIST).reverse()));
  assert.equal(two.manifest, one.manifest);
  assert.deepEqual(one.list, LIST, 'every entry is kept as vite wrote it');
});

test('another file in the list is still another build, and a build without a list is sealed as it is', t => {
  const changed = { ...LIST, '_worker_assets/two.worker-3.js': { file: 'assets/two.worker-4.js', isWorker: true } };
  assert.notEqual(sealed(t, changed).manifest, sealed(t, LIST).manifest);
  assert.match(sealed(t).manifest, /index\.html/);
});
