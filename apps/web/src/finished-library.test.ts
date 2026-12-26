import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { CORE_KIT } from '../../../packages/world-compiler/src/core-kit.ts';
import { coreLibrary, finishedLibrary, type FinishedLibrary } from '../../../packages/world-compiler/src/library.ts';
import { finishedCoreLibrary, finishedLibraryCode } from './finished-library.ts';

// #11010: the page's build checks and hashes the core kit once. What it puts into the bundle belongs to the kit in that same bundle.
test('what the build puts in is the library of the kit beside it, and nothing else is touched', () => {
  const code = finishedLibraryCode(), at = 'finishedLibrary(', json = code.slice(code.indexOf(at, code.indexOf('makeCoreLibrary')) + at.length, code.lastIndexOf(', CORE_KIT)'));
  const got = finishedLibrary(JSON.parse(json) as FinishedLibrary, CORE_KIT); assert.equal(got.version, coreLibrary().version); assert.deepEqual(got.all().map((d) => d.hash), coreLibrary().all().map((d) => d.hash));
  assert.match(code, /import \{ CORE_KIT \} from '\.\/core-kit\.ts'/, 'the kit is taken from the same bundle');
  const plugin = finishedCoreLibrary(), transform = (id: string, watchMode = false) => (plugin.transform as unknown as (this: unknown, code: string, id: string) => { code: string } | null).call({ meta: { watchMode } }, '', id), file = '/x/packages/world-compiler/src/core-library.ts';
  assert.equal(plugin.apply, 'build'); assert.equal(transform(file)?.code, code); assert.equal(transform(file, true), null, 'the kit may change while it is watched');
  for (const other of ['library.ts', 'core-library.test.ts']) assert.equal(transform(`/x/packages/world-compiler/src/${other}`), null);
});

// Built by itself, in a process without the tests' loader: the bundle holds the finished form and gives the same library, without a check.
test('a built file has the finished library of the kit in it', () => {
  const here = fileURLToPath(new URL('.', import.meta.url)), out = mkdtempSync(join(tmpdir(), 'library-'));
  try {
    writeFileSync(join(out, 'entry.ts'), `export { coreLibrary } from ${JSON.stringify(join(here, '../../../packages/world-compiler/src/library.ts'))};`);
    const run = `import { build } from 'vite'; import { finishedCoreLibrary } from './finished-library.ts';
      await build({ configFile: false, logLevel: 'error', plugins: [finishedCoreLibrary()], build: { outDir: ${JSON.stringify(out)}, emptyOutDir: false, minify: false, lib: { entry: ${JSON.stringify(join(out, 'entry.ts'))}, formats: ['es'], fileName: () => 'built.mjs' } } });
      const { coreLibrary } = await import(${JSON.stringify(pathToFileURL(join(out, 'built.mjs')).href)}), lib = coreLibrary(); console.log(JSON.stringify([lib.version, lib.all().map((d) => d.hash)]));`;
    const said = execFileSync(process.execPath, ['--input-type=module', '-e', run], { cwd: here, encoding: 'utf8', env: { ...process.env, NODE_OPTIONS: '' } });
    assert.match(readFileSync(join(out, 'built.mjs'), 'utf8'), /finishedLibrary\(\{/); assert.deepEqual(JSON.parse(said.trim().split('\n').at(-1)!), [coreLibrary().version, coreLibrary().all().map((d) => d.hash)]);
  } finally { rmSync(out, { recursive: true, force: true }); }
});
