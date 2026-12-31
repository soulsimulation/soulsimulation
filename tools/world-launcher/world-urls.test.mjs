import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync, existsSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { Registry, worldIdOf } from './registry.mjs';
import { migrateRegistry, reslugRegistry } from './reslug.mjs';
import { canonicalRequest } from './world-urls.mjs';
import { asker, movedTo } from './ask-launcher.mjs';
import { openLauncher } from './launcher.mjs';
import { archiveWorld, opSetTest, restoreWorld } from './worldops.mjs';

/** A world's snapshot key file (worldops.mjs): a restore removes it, so the world boots with a new key. */
const SNAPSHOT_EPOCH_FILE = 'snapshot-epoch';

const mappings = [['eden-2026', 'eden'], ['my-mars-college-2026-3', 'mars-college-2026'], ['mars-2027', 'mars-college-2027']];
const fixture = () => ({ schema: 'world-launcher-registry/1', other: 'preserved', worlds: mappings.map(([slug]) => ({ slug, name: slug, template: 'empty', createdAt: 1, owner: 'synthetic-owner', limits: { look: 7 }, worldHeapMb: 2048 })) });
const dir = () => { mkdirSync('.local', { recursive: true }); return mkdtempSync(resolve('.local/root-urls-')); };

test('offline migration changes only registry URLs; stable identity, opaque files and settings survive reload', () => {
  const data = dir(), original = JSON.stringify(fixture()); writeFileSync(join(data, 'worlds.json'), original);
  writeFileSync(join(data, 'accounts.sqlite'), 'synthetic opaque account registry');
  for (const [from] of mappings) { mkdirSync(join(data, 'worlds', from, 'god'), { recursive: true }); writeFileSync(join(data, 'worlds', from, 'sim.db'), 'synthetic opaque souls and ownership'); writeFileSync(join(data, 'worlds', from, 'god', 'token'), 'synthetic opaque token'); }
  assert.deepEqual(migrateRegistry(data, mappings), { applied: false, worlds: 3, renamed: 3 });
  assert.equal(readFileSync(join(data, 'worlds.json'), 'utf8'), original);
  assert.throws(() => migrateRegistry(data, mappings, { apply: true }), /offline/);
  migrateRegistry(data, mappings, { apply: true, offline: true });
  const registry = new Registry(data); registry.save(); const loaded = new Registry(data);
  for (const [from, to] of mappings) {
    const w = loaded.get(to);
    assert.equal(w.worldId, from + '-1'); assert.equal(w.worldKey, from); assert.equal(w.owner, 'synthetic-owner'); assert.equal(w.worldHeapMb, 2048); assert.deepEqual(w.limits, { look: 7 });
    assert.equal(loaded.worldDir(to), join(data, 'worlds', from)); assert.equal(loaded.resolveSlug(from), to);
    assert.equal(readFileSync(join(loaded.worldDir(to), 'sim.db'), 'utf8'), 'synthetic opaque souls and ownership');
    assert.equal(readFileSync(join(loaded.worldDir(to), 'god', 'token'), 'utf8'), 'synthetic opaque token');
    assert.equal(existsSync(join(data, 'worlds', to)), false);
    assert.equal(worldIdOf(w), from + '-1');
    assert.equal(opSetTest({ body: { slug: to, test: true }, registry: loaded, dataDir: data })[1].code, 'op.not-test-world');
  }
  assert.equal(readFileSync(join(data, 'accounts.sqlite'), 'utf8'), 'synthetic opaque account registry');
  assert.equal(readFileSync(join(data, 'worlds.before-reslug.json'), 'utf8'), original);
  assert.equal(JSON.parse(readFileSync(loaded.file)).other, 'preserved');
});

test('collisions, malformed mappings and forks refuse the whole batch without writing', () => {
  for (const map of [[['eden-2026', 'mars-2027']], [['eden-2026', 'eden'], ['missing', 'new-name']], [['eden-2026', '../eden']], [['eden-2026', 'eden'], ['mars-2027', 'eden']], [['eden-2026', 'eden'], ['eden-2026', 'other']]]) {
    const data = dir(), bytes = JSON.stringify(fixture()); writeFileSync(join(data, 'worlds.json'), bytes);
    assert.throws(() => migrateRegistry(data, map, { apply: true, offline: true }));
    assert.equal(readFileSync(join(data, 'worlds.json'), 'utf8'), bytes); assert.equal(existsSync(join(data, 'worlds.before-reslug.json')), false);
  }
  const many = fixture(); many.legacyBases = Array.from({ length: 8 }, (_, i) => `/old-${i}`); assert.throws(() => reslugRegistry(many, mappings), /limit/);
  const f = fixture(); f.worlds[0].fork = {}; assert.throws(() => reslugRegistry(f, mappings), /fork/);
  const data = dir(); writeFileSync(join(data, 'worlds.json'), JSON.stringify(fixture())); mkdirSync(join(data, 'worlds', 'eden'), { recursive: true });
  assert.throws(() => migrateRegistry(data, mappings, { apply: true, offline: true }), /directory/);
});

test('canonical routes: old prefix, old slugs, canonical prefix and distinct second world; no substring aliases', () => {
  const data = dir(); writeFileSync(join(data, 'worlds.json'), JSON.stringify(reslugRegistry(fixture(), mappings))); const r = new Registry(data);
  for (const base of ['', '/next']) {
    for (const [old, slug] of mappings) for (const prefix of ['/worlds', base]) for (const name of [old, slug]) {
      assert.equal(canonicalRequest(`${prefix}/w/${name}/v1/edge/act`, base, r), `${base}/w/${slug}/v1/edge/act`);
      assert.equal(canonicalRequest(`${prefix}/__sim/worlds/${name}/claim`, base, r), `${base}/__sim/worlds/${slug}/claim`);
    }
    assert.equal(canonicalRequest('/worlds', base, r), base + '/');
  }
  assert.equal(canonicalRequest('/worldsx/w/eden-2026/', '', r), '/worldsx/w/eden-2026/');
  assert.equal(canonicalRequest('/w/eden-2026-other/', '', r), '/w/eden-2026-other/');
});

test('archive and restore a migrated world keep its original directory and aliases', async () => {
  const data = dir(); writeFileSync(join(data, 'worlds.json'), JSON.stringify(reslugRegistry(fixture(), mappings))); const registry = new Registry(data);
  mkdirSync(registry.worldDir('eden'), { recursive: true }); writeFileSync(join(registry.worldDir('eden'), 'sim.db'), 'opaque');
  const out = await archiveWorld({ registry, dataDir: data }, 'eden', 'synthetic-operator');
  assert.equal(existsSync(join(data, 'worlds', 'eden-2026')), false);
  assert.equal(restoreWorld({ registry, dataDir: data }, out.id, 'synthetic-operator')[0], 200);
  assert.equal(readFileSync(join(registry.worldDir('eden'), 'sim.db'), 'utf8'), 'opaque'); assert.equal(registry.resolveSlug('eden-2026'), 'eden');
});

test('E6: restore-world drops the snapshot epoch, so the restored world boots with a new snapshot key', async () => {
  const data = dir(); writeFileSync(join(data, 'worlds.json'), JSON.stringify(fixture())); const registry = new Registry(data);
  const world = registry.worldDir('eden-2026'); mkdirSync(world, { recursive: true });
  writeFileSync(join(world, 'sim.db'), 'opaque'); writeFileSync(join(world, SNAPSHOT_EPOCH_FILE), '1234567890\n');
  const out = await archiveWorld({ registry, dataDir: data }, 'eden-2026', 'synthetic-operator');
  assert.equal(restoreWorld({ registry, dataDir: data }, out.id, 'synthetic-operator')[0], 200);
  assert.equal(readFileSync(join(world, 'sim.db'), 'utf8'), 'opaque', 'the data comes back as it was');
  assert.equal(existsSync(join(world, SNAPSHOT_EPOCH_FILE)), false, 'the epoch does not');
});

test('root launcher redirects old page addresses, and every old name of a world the new engine runs is that world', async t => {
  const data = dir(); writeFileSync(join(data, 'worlds.json'), JSON.stringify(reslugRegistry(fixture(), mappings)));
  const web = join(data, 'web'); mkdirSync(web); writeFileSync(join(web, 'index.html'), '<head><title>Worlds</title></head>');
  const slugs = mappings.map(([, slug]) => slug), moved = movedTo(data, slugs, Object.fromEntries(mappings.map(([old, slug]) => [slug, `${old}-1`])));
  const launcher = await openLauncher({ listen: false, base: '/', dataDir: data, webDir: web, eager: 0, log: () => {}, ...moved }), ask = asker(launcher);
  t.after(() => launcher.close());
  assert.equal((await ask('/')).status, 200);
  for (const [old, slug] of mappings) {
    const response = await ask(`/worlds/w/${old}?proof=1`);
    assert.equal(response.status, 308); assert.equal(response.headers.get('location'), `/w/${slug}/?proof=1`);
    for (const path of [`/worlds/w/${old}`, `/worlds/w/${slug}`, `/w/${old}`, `/w/${slug}`]) {
      const config = await (await ask(path + '/v1/config')).json(); assert.equal(config.worldId, old + '-1', path);
    }
  }
  const list = await (await ask('/worlds/__sim/worlds.json')).json(); assert.deepEqual(list.worlds.map(w => w.basePath), slugs.map((s) => '/w/' + s));
});

