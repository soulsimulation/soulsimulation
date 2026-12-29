// The world kit's pack script (K44, #6107), with stand-in programs and library so it needs no Rust build. The real
// build is kit.yml's; the same `check` runs there on the real kit.
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { after, before, test } from 'node:test';
import { PROGRAMS, check, hostPlatform, nextVersion, pack, packPrograms, readProtocol, shareFiles, verifyFiles } from './pack.mjs';

const dir = mkdtempSync(join(tmpdir(), 'kit-test-'));
const bin = join(dir, 'bin');
const pkg = join(dir, 'pkg');
const commit = 'c0ffee'.padEnd(40, '0');
let version;
let packed;

before(async () => {
  mkdirSync(bin);
  mkdirSync(pkg);
  // worldd stands in as a node script that answers on the socket it is given, as `worldd gateway-link` does.
  const world = `#!/usr/bin/env node
const net = require('node:net');
const at = process.argv.indexOf('--socket');
net.createServer(c => c.end()).listen(process.argv[at + 1]);
process.on('SIGTERM', () => process.exit(0));
`;
  for (const p of PROGRAMS) {
    writeFileSync(join(bin, p), p === 'worldd' ? world : '#!/bin/sh\nexit 0\n');
    chmodSync(join(bin, p), 0o755);
  }
  writeFileSync(join(pkg, 'replica.js'),
    'export function initSync({ module }) { new WebAssembly.Module(module); }\nexport class WasmReplica {}\nexport function wire_hello() {}\n');
  writeFileSync(join(pkg, 'replica_bg.wasm'), Buffer.from([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0]));
  version = `${readProtocol()}.1`;
  packed = await pack({ version, commit, bin, pkg, out: join(dir, 'out') });
});
after(() => rmSync(dir, { recursive: true, force: true }));

test('the version is <protocol>.<n>: the protocol from the replica crate, n one more than its highest kit', () => {
  assert.equal(readProtocol('// x\npub const PROTOCOL: u64 = 7;\n'), 7);
  assert.throws(() => readProtocol('const PROTOCOL = 7;'), /PROTOCOL/);
  assert.equal(nextVersion(2, []), '2.1');
  assert.equal(nextVersion(2, ['refs/tags/kit-2.1', 'kit-2.10', 'kit-2.3', 'kit-3.40', 'v0.155.0', 'kit-2.x', '']), '2.11');
  assert.equal(nextVersion(3, ['kit-2.10']), '3.1');
});

test('the pack names the library, the programs and the shared files in kit.json, and publishes its hash', () => {
  const { kit, tarball, sha256 } = packed;
  assert.equal(kit.version, version);
  assert.equal(kit.commit, commit);
  assert.deepEqual(kit.platforms, [hostPlatform()]);
  const key = execFileSync(process.execPath, [new URL('../../v2/tools/dev/engine-build.mjs', import.meta.url).pathname, '--key'], { encoding: 'utf8' }).trim();
  assert.equal(`${kit.sources.v2}-${kit.sources.content.slice(0, 12)}`, key, 'the engine version it was built from (#8641)');
  assert.match(kit.sources.content, /^[0-9a-f]{40}$/);
  assert.deepEqual(kit.library.exports, ['WasmReplica', 'initSync', 'wire_hello']);
  const names = kit.files.map(f => f.name);
  for (const p of PROGRAMS) assert.ok(names.includes(`bin/${hostPlatform()}/${p}`), p);
  for (const f of ['lib/replica.js', 'lib/replica_bg.wasm', 'share/packages/ground/src/index.ts', 'share/v2/tools/origin/origin.mjs',
    'share/v2/tools/teardown/stop.mjs', 'share/v2/client/served/serve.mjs', 'share/tools/god-skill/recipes/furnish/house.json',
    'share/tools/entry/format.mjs', 'share/tools/entry/activity.mjs', 'share/v2/tools/ops/host-agent/host.mjs']) {
    assert.ok(names.includes(f), f);
  }
  assert.ok(!names.some(n => /\.test\./.test(n)), 'no test files');
  const ground = readdirSync(new URL('../../packages/ground/src/', import.meta.url)).filter(f => !/\.test\./.test(f)).map(f => `share/packages/ground/src/${f}`);
  assert.deepEqual(names.filter(n => n.startsWith('share/packages/ground/src/')).sort(), ground.sort(), 'every file of the ground package that is no test');
  assert.ok(names.includes('share/content/ground/palettes.json'), 'the one list of ground palettes palettes.ts reads (#8148)');
  assert.equal(readFileSync(join(dir, 'out', `souls-kit-${version}.sha256`), 'utf8'), `${sha256}  souls-kit-${version}.tar.gz\n`);
  assert.deepEqual(JSON.parse(readFileSync(join(dir, 'out', 'kit.json'), 'utf8')), kit);
  assert.ok(tarball.endsWith(`souls-kit-${version}.tar.gz`));
});

const workflow = name => readFileSync(new URL(`../../.github/workflows/${name}`, import.meta.url), 'utf8');
test('kit.yml and kit-mac.yml build every program the kit carries, register-world among them (#6612)', () => {
  assert.ok(PROGRAMS.includes('register-world'));
  for (const name of ['kit.yml', 'kit-mac.yml']) {
    const built = new Set([...workflow(name).matchAll(/^\s*cargo build --release [^\n]*$/gm)]
      .flatMap(([line]) => [...line.matchAll(/(?:-p|--bin) ([\w-]+)/g)].map(m => m[1])));
    for (const p of PROGRAMS) assert.ok(built.has(p), `${name} builds no ${p}`);
  }
});

test('the Mac programs follow the runs that publish a kit, and none of those has a job on a Mac to wait for (#8641)', () => {
  const after = /^    workflows: \[(.*)\]$/m.exec(workflow('kit-mac.yml'))[1].split(', ');
  assert.deepEqual(after, ['kit', 'release', 'release-v2']);
  for (const name of after) {   // GitHub follows a run by the workflow's `name:`, and says nothing about one there is not
    const text = workflow(`${name}.yml`);
    assert.match(text, new RegExp(`^name: ${name}$`, 'm'));
    assert.doesNotMatch(text, /runs-on:.*macos|uses:.*kit-mac/);
  }
  assert.doesNotMatch(workflow('kit-mac.yml'), /runs-on: .*(large|xlarge)/, 'a larger runner is billed');
});

test('the programs for one more machine are a file of their own, for the kit of these same sources alone (#8641)', async () => {
  const out = join(dir, 'more'), other = { ...packed.kit, platforms: ['plan9-mips'] }, name = `souls-kit-${version}-${hostPlatform()}`;
  const { tarball, sha256 } = await packPrograms({ kit: other, bin, out });
  assert.equal(tarball, join(out, `${name}.tar.gz`));   // the name ready.mjs asks for
  assert.equal(readFileSync(join(out, `${name}.sha256`), 'utf8'), `${sha256}  ${name}.tar.gz\n`);
  const r = await check(tarball);
  assert.equal(r.programs, PROGRAMS.length);
  assert.ok(Number.isFinite(r.startedInMs));
  await assert.rejects(packPrograms({ kit: { ...other, sources: { ...other.sources, content: 'c0ffee'.padEnd(40, '0') } }, bin, out }), /built from another content\/ than this checkout's \(c0ffee000000, here /);
  await assert.rejects(packPrograms({ kit: { ...other, sources: undefined }, bin, out }), /it does not say which/);
  await assert.rejects(packPrograms({ kit: packed.kit, bin, out }), /has programs for .* itself/);
  await assert.rejects(packPrograms({ bin, out }), /<protocol>\.<n>/);
  await assert.rejects(packPrograms({ kit: other, bin: pkg, out }), /worldd is missing/);
});

test('a file of programs with one missing, or with anything beside them, is refused (#8641)', async () => {
  const at = join(dir, 'bad'), here = join(at, 'bin', hostPlatform()), file = join(dir, 'bad.tar.gz');
  mkdirSync(here, { recursive: true });
  for (const p of PROGRAMS.slice(0, -1)) copyFileSync(join(bin, p), join(here, p));
  writeFileSync(join(at, 'read-me'), '');
  assert.equal(spawnSync('tar', ['-czf', file, '-C', at, 'bin', 'read-me']).status, 0);
  await assert.rejects(check(file), new RegExp(`${PROGRAMS.at(-1)}: missing; read-me: not one of the programs`));
});

test('the check unpacks the kit, loads the library and starts worldd from it', async () => {
  const r = await check(packed.tarball);
  assert.equal(r.version, version);
  assert.equal(r.files, packed.kit.files.length);
  assert.equal(r.exports, 3);
  assert.ok(Number.isFinite(r.startedInMs));
});

test('the check refuses changed bytes and a kit for another platform', async () => {
  const open = join(dir, 'open');
  mkdirSync(open);
  assert.equal(spawnSync('tar', ['-xzf', packed.tarball, '-C', open]).status, 0);
  assert.deepEqual(verifyFiles(open, packed.kit), []);
  writeFileSync(join(open, 'share/v2/tools/teardown/stop.mjs'), '// changed\n');
  assert.deepEqual(verifyFiles(open, packed.kit), ['share/v2/tools/teardown/stop.mjs: not the bytes kit.json names']);
  await assert.rejects(check(packed.tarball, { platform: 'plan9-mips' }), /this machine is plan9-mips/);
});

test('the pack refuses a version for another protocol and a short commit', async () => {
  await assert.rejects(pack({ version: `${readProtocol() + 1}.1`, commit, bin, pkg, out: join(dir, 'x') }), /this commit speaks/);
  await assert.rejects(pack({ version, commit: 'c0ffee', bin, pkg, out: join(dir, 'x') }), /40-hex/);
});

test('every module a shared file names by a relative path is in the kit too (kit 2.3 lacked world-machines.mjs)', () => {
  const root = join(import.meta.dirname, '..', '..'), shared = new Set(shareFiles());
  const missing = [];
  for (const file of shared) {
    if (!file.endsWith('.mjs')) continue;
    const named = [...readFileSync(join(root, file), 'utf8').matchAll(/['"`](\.{1,2}\/[^'"`\s]+\.m?js)['"`]/g)].map((m) => join(dirname(file), m[1]));
    // a module named two ways (beside it, else at its path here: world-routes.mjs) is there when either is
    const byName = new Map();
    for (const path of named) byName.set(path.split('/').at(-1), [...(byName.get(path.split('/').at(-1)) ?? []), path]);
    for (const [name, paths] of byName) if (!paths.some((p) => shared.has(p))) missing.push(`${file} → ${name}`);
  }
  assert.deepEqual(missing, []);
});
