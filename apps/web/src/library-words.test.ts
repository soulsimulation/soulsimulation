import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { coreLibrary } from '../../../packages/world-compiler/src/library.ts';
import { libraryWords } from './library-words.ts';

type Def = { ref: string; hash: string; description?: string; params?: Record<string, { doc?: string }> };
const here = fileURLToPath(new URL('.', import.meta.url));
const words = (all: readonly Def[]) => all.reduce((n, d) => n + (d.description ?? '').length + Object.values(d.params ?? {}).reduce((m, p) => m + (p.doc ?? '').length, 0), 0);
const rest = (d: Def) => ({ ...d, description: '', params: Object.fromEntries(Object.entries(d.params ?? {}).map(([k, { doc: _doc, ...p }]) => [k, p])) });

// #11140: built by itself, in a process without the tests' loader, as the page's build does it (vite.config.ts names both plugins).
test('the page\'s library is the whole one, thing by thing and hash by hash, without the words', () => {
  const out = mkdtempSync(join(tmpdir(), 'words-'));
  try {
    writeFileSync(join(out, 'entry.ts'), `export { coreLibrary } from ${JSON.stringify(join(here, '../../../packages/world-compiler/src/library.ts'))};`);
    const run = `import { build } from 'vite'; import { writeFileSync } from 'node:fs'; import { finishedCoreLibrary } from './finished-library.ts'; import { libraryWords } from './library-words.ts';
      await build({ configFile: false, logLevel: 'error', plugins: [finishedCoreLibrary(), libraryWords()], build: { outDir: ${JSON.stringify(out)}, emptyOutDir: false, minify: false, lib: { entry: ${JSON.stringify(join(out, 'entry.ts'))}, formats: ['es'], fileName: () => 'built.mjs' } } });
      const lib = (await import(${JSON.stringify(pathToFileURL(join(out, 'built.mjs')).href)})).coreLibrary(); writeFileSync(${JSON.stringify(join(out, 'said.json'))}, JSON.stringify([lib.version, lib.all()]));`;
    execFileSync(process.execPath, ['--input-type=module', '-e', run], { cwd: here, encoding: 'utf8', env: { ...process.env, NODE_OPTIONS: '' } });
    const [version, got] = JSON.parse(readFileSync(join(out, 'said.json'), 'utf8')) as [string, Def[]], whole = JSON.parse(JSON.stringify(coreLibrary().all())) as Def[];
    assert.equal(version, coreLibrary().version); assert.deepEqual(got.map((d) => [d.ref, d.hash]), whole.map((d) => [d.ref, d.hash]));
    assert.deepEqual(got.map(rest), whole.map(rest), 'nothing but the words is gone');
    assert.ok(words(got) < words(whole) / 5, `the words are out of the page (${words(got)} of ${words(whole)} characters left)`);
  } finally { rmSync(out, { recursive: true, force: true }); }
});

test('the page\'s build uses it, and where a hash is made on the page the words stay', () => {
  assert.equal(readFileSync(join(here, '../vite.config.ts'), 'utf8').match(/finishedCoreLibrary\(\), libraryWords\(\)/g)?.length, 2, 'for the page and for its workers');
  const plugin = libraryWords(), out = (file: string, watchMode = false) => (plugin.transform as unknown as (this: unknown, code: string, id: string) => { code: string } | null).call({ meta: { watchMode } }, '[{"name":"core-x","description":"An x.","params":{"w":{"type":"number","doc":"width"}}}]', `/x/packages/world-compiler/src/core-kit/${file}`)?.code ?? null;
  assert.equal(plugin.apply, 'build'); assert.equal(out('mars.json'), '[{"name":"core-x","description":"","params":{"w":{"type":"number"}}}]');
  assert.equal(out('mars.json', true), null, 'without the finished library a thing is hashed as it stands');
  for (const file of ['desert.json', 'scenery.json', 'index.ts', 'authoring/mars.json']) assert.equal(out(file), null, file);
});
