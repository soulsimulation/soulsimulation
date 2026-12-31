// node --test tools/assets/mars-web.test.mjs — the character-set check, the copy and its stamp (issue #395). No media needed.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { cpSync, existsSync, readFileSync, mkdirSync, mkdtempSync, rmSync, unlinkSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { addDraco, characterSet, inputStamp, main, missingCharacters, STAMP } from './mars-web.mjs';

test('the character set covers the kit, its rigs and parts, and the animated bodies', () => {
  const paths = characterSet().map(f => f.path);
  for (const p of ['modular/humanoid/kit.json', 'modular/humanoid/rig-masc.glb', 'modular/humanoid/rig-fem.glb',
    'modular/environment/animated-casual.mesh.glb', 'modular/environment/animated-punk.mesh.glb',
    'modular/environment/animated-woman.mesh.glb', 'modular/environment/clips-ual.glb']) assert.ok(paths.includes(p), p);
  assert.ok(paths.filter(p => p.startsWith('modular/humanoid/parts/')).length > 50, 'humanoid parts');
});

test('missingCharacters names absent and wrong-sized files, and nothing when all are in place', () => {
  const dir = mkdtempSync(join(tmpdir(), 'mars-web-'));
  try {
    const set = [{ path: 'modular/humanoid/kit.json', bytes: 3 }, { path: 'modular/environment/a.glb', bytes: 4 }];
    assert.deepEqual(missingCharacters(dir, set), set.map(f => f.path), 'empty site: everything is missing');
    mkdirSync(join(dir, 'modular/humanoid'), { recursive: true }); mkdirSync(join(dir, 'modular/environment'));
    writeFileSync(join(dir, 'modular/humanoid/kit.json'), '{}\n'); writeFileSync(join(dir, 'modular/environment/a.glb'), 'ab');
    assert.deepEqual(missingCharacters(dir, set), ['modular/environment/a.glb'], 'a truncated file counts as missing');
    writeFileSync(join(dir, 'modular/environment/a.glb'), 'abcd');
    assert.deepEqual(missingCharacters(dir, set), []);
  } finally { rmSync(dir, { recursive: true, force: true }); }
});

test('the stamp changes with a public file and with nothing else', () => {
  const dir = mkdtempSync(join(tmpdir(), 'mars-web-'));
  try {
    mkdirSync(join(dir, 'public-assets/modular'), { recursive: true }); mkdirSync(join(dir, 'dist-assets'), { recursive: true });
    writeFileSync(join(dir, 'public-assets/modular/kit.json'), '{}');
    const a = inputStamp(dir);
    assert.equal(inputStamp(dir), a, 'stable');
    writeFileSync(join(dir, 'dist-assets/out.js'), 'x'); writeFileSync(join(dir, 'package.json'), '{}');
    assert.equal(inputStamp(dir), a, 'the copy and the files beside public-assets/ are not inputs');
    writeFileSync(join(dir, 'public-assets/modular/kit.json'), '{"a":1}');
    const b = inputStamp(dir);
    assert.notEqual(b, a, 'a changed public file');
    utimesSync(join(dir, 'public-assets/modular/kit.json'), new Date(2001, 0, 1), new Date(2001, 0, 1));
    assert.notEqual(inputStamp(dir), b, 'a touched one');
  } finally { rmSync(dir, { recursive: true, force: true }); }
});

test('main copies when stale, skips when current, and fails or warns when the character set cannot be there', () => {
  const viewer = mkdtempSync(join(tmpdir(), 'mars-web-'));
  try {
    const set = [{ path: 'modular/humanoid/kit.json', bytes: 2 }, { path: 'modular/environment/a.glb', bytes: 4 }];
    const logs = [], log = (l) => logs.push(l), out = join(viewer, 'dist-assets');
    const run = (argv = [], copy) => { logs.length = 0; const code = main(argv, log, { viewer, set, copy }); return { code, copied: logs.some(l => l.startsWith('mars-web: copied')) }; };
    assert.equal(run(['--check']).code, 1, '--check on a missing site fails');
    assert.deepEqual(run(), { code: 0, copied: false }, 'media not pulled: warn, copy nothing');
    assert.match(logs.at(-1), /^warning: 2 character files missing .*pnpm assets:pull/);
    mkdirSync(join(viewer, 'public-assets/modular/humanoid'), { recursive: true }); mkdirSync(join(viewer, 'public-assets/modular/environment'));
    writeFileSync(join(viewer, 'public-assets/modular/humanoid/kit.json'), '{}'); writeFileSync(join(viewer, 'public-assets/modular/environment/a.glb'), 'abcd');
    mkdirSync(join(out, 'assets'), { recursive: true }); writeFileSync(join(out, 'assets/old.js'), 'x');
    assert.deepEqual(run(), { code: 0, copied: true }, 'the first run copies');
    assert.equal(readFileSync(join(out, 'modular/environment/a.glb'), 'utf8'), 'abcd');
    assert.ok(!existsSync(join(out, 'assets')), 'and leaves nothing of an earlier build');
    assert.ok(existsSync(join(out, STAMP)), 'and stamps');
    assert.equal(run(['--check']).code, 0);
    assert.deepEqual(run(), { code: 0, copied: false }, 'current: no copy');
    writeFileSync(join(viewer, 'public-assets/favicon.svg'), '<svg/>');
    assert.deepEqual(run(), { code: 0, copied: true }, 'a changed input copies again');
    unlinkSync(join(out, 'modular/environment/a.glb'));
    assert.deepEqual(run(), { code: 0, copied: true }, 'a character file gone from the site copies again, stamp or not');
    assert.deepEqual(run(['--force']), { code: 0, copied: true }, '--force copies');
    const lossy = (v) => { cpSync(join(v, 'public-assets'), out, { recursive: true }); unlinkSync(join(out, 'modular/humanoid/kit.json')); };
    assert.equal(run(['--force'], lossy).code, 1, 'a copy that leaves the set out fails');
    assert.match(logs.at(-1), /left 1 character files out/);
  } finally { rmSync(viewer, { recursive: true, force: true }); }
});

test('the site carries the page\'s Draco decoder (/mars-assets/draco/), so a moved world\'s Draco models decode', () => {
  const out = mkdtempSync(join(tmpdir(), 'mars-web-')), from = mkdtempSync(join(tmpdir(), 'mars-web-draco-'));
  try {
    for (const name of ['draco_decoder.js', 'draco_decoder.wasm', 'draco_wasm_wrapper.js']) writeFileSync(join(from, name), name);
    addDraco(out, from);
    for (const name of ['draco_decoder.js', 'draco_decoder.wasm', 'draco_wasm_wrapper.js']) assert.equal(readFileSync(join(out, 'draco', name), 'utf8'), name);
    writeFileSync(join(out, 'draco/draco_decoder.wasm'), 'x');
    addDraco(out, from);
    assert.equal(readFileSync(join(out, 'draco/draco_decoder.wasm'), 'utf8'), 'draco_decoder.wasm', 'a damaged copy is replaced');
  } finally { rmSync(out, { recursive: true, force: true }); rmSync(from, { recursive: true, force: true }); }
});
