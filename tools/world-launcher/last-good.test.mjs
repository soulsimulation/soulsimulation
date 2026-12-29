// #9991: the launcher starts from its last good list of worlds and its last good binding file, and says so. The real
// launcher is started on a list or a binding that is cut short, empty, zeroed or gone.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { openLauncher } from './launcher.mjs';
import { Registry } from './registry.mjs';
import { pageFields } from './v2-switch.mjs';
import { testPort } from '../lib/test-port.ts';

const scratch = new URL('../../.local/', import.meta.url);
mkdirSync(scratch, { recursive: true });
const fake = new URL('./fake-world.mjs', import.meta.url).pathname;
const DAMAGED = { 'cut short': (s) => s.slice(0, s.length >> 1), empty: () => '', zeroed: (s) => '\0'.repeat(s.length) };

function setup(t) {
  const dir = mkdtempSync(new URL('last-good-', scratch)), data = join(dir, 'data'), webDir = join(dir, 'web'), open = new Set();
  mkdirSync(data); mkdirSync(webDir);
  writeFileSync(join(webDir, 'index.html'), '<!doctype html><html><head><title>Souls</title></head><body></body></html>');
  t.after(async () => { for (const l of open) await l.close(); rmSync(dir, { recursive: true, force: true }); });
  /** A launcher on this data: its port, what it said of the two files, and the old worlds it started. */
  const start = async () => {
    const P = await testPort(3), said = [], started = [];
    const launcher = await openLauncher({ port: P, range: [P + 1, P + 2], dataDir: data, webDir, eager: 0, base: '/', cutoverBindingFile: join(dir, 'binding.json'),
      log: (s) => { if (/^(?:registry|cutover):/.test(s)) said.push(s); },
      command: (w, port) => { started.push(w.slug); return { cmd: process.execPath, args: [fake], env: { ...process.env, WORLD_KEY: w.slug, PORT: String(port) } }; } });
    open.add(launcher);
    const get = async (path) => (await fetch(`http://127.0.0.1:${P}${path}`)).json();
    return { P, said, started, slugs: async () => (await get('/__sim/worlds.json')).worlds.map((w) => w.slug).sort(),
      codes: async () => (await get('/__sim/healthz')).hostCodes ?? [], close: async () => { open.delete(launcher); await launcher.close(); } };
  };
  return { dir, data, start, list: join(data, 'worlds.json'), copy: join(data, 'worlds.json.kept'), binding: join(dir, 'binding.json') };
}
const world = (slug) => ({ slug, name: slug, template: 'empty', createdAt: 1, owner: 'synthetic-owner' });
const listOf = (...slugs) => JSON.stringify({ schema: 'world-launcher-registry/1', legacyBases: [], worlds: slugs.map(world) }, null, 2) + '\n';

test('a damaged or lost list of worlds is mended from the copy beside it, and the launcher says so', async (t) => {
  const s = setup(t);
  writeFileSync(s.list, listOf('garden', 'meadow'));
  let l = await s.start();
  assert.deepEqual([await l.slugs(), l.said], [['garden', 'meadow'], []]);
  await l.close();
  for (const [how, damage] of [...Object.entries(DAMAGED), ['gone', null]]) {
    const good = readFileSync(s.list, 'utf8'), bad = damage?.(good);
    if (damage) writeFileSync(s.list, bad); else rmSync(s.list);
    l = await s.start();
    assert.deepEqual(await l.slugs(), ['garden', 'meadow'], how);
    assert.equal(l.said.length, 1, how);
    assert.match(l.said[0], damage ? /was damaged .*: mended from its copy .*, 2 world\(s\); the damaged one is / : /was missing: mended from its copy .*, 2 world\(s\)$/);
    await l.close();
    assert.equal(readFileSync(s.list, 'utf8'), good, `${how}: the list is whole again`);
    if (damage) { const aside = l.said[0].split('the damaged one is ')[1]; assert.equal(readFileSync(aside, 'utf8'), bad, `${how}: set aside as it was`); rmSync(aside); }
  }
});

test('a machine that never had a list starts clean; with a damaged copy nothing is begun', async (t) => {
  const s = setup(t);
  let l = await s.start();
  assert.deepEqual([await l.slugs(), l.said], [[], []]);
  await l.close();
  // the list and its copy both damaged, or the list gone and its copy damaged: refused, and both files are left as they are
  for (const list of ['{"worl', null]) {
    if (list === null) rmSync(s.list); else writeFileSync(s.list, list);
    writeFileSync(s.copy, '{"cut');
    await assert.rejects(s.start(), /worlds\.json.*its copy: .*worlds\.json\.kept: damaged/);
    assert.deepEqual([existsSync(s.list) ? readFileSync(s.list, 'utf8') : null, readFileSync(s.copy, 'utf8')], [list, '{"cut']);
  }
  // damaged with no copy (the first start of this build): refused as before
  rmSync(s.copy); writeFileSync(s.list, '');
  await assert.rejects(s.start(), /worlds\.json: damaged/);
  // gone with no copy, though there are worlds on the disk: it starts, and says what that means
  rmSync(s.list); mkdirSync(join(s.data, 'worlds', 'garden'), { recursive: true });
  l = await s.start();
  assert.match(l.said.join('\n'), /missing, with no copy beside it, and there are 1 world folder/);
});

test('the copy is the list as it is now; a tool that only reads writes nothing', (t) => {
  const s = setup(t), said = [], r = new Registry(s.data, { keep: true, log: (x) => said.push(x) });
  const same = () => assert.equal(readFileSync(s.copy, 'utf8'), readFileSync(s.list, 'utf8'));
  r.add(world('garden')); r.add(world('meadow')); same();
  r.remove('garden'); same();
  r.update('meadow', { entities: 4 }); same();
  writeFileSync(s.list, '{"cut');
  const before = readdirSync(s.data);
  assert.deepEqual(new Registry(s.data).worlds.map((w) => w.slug), ['meadow'], 'a world that was removed does not come back');
  assert.deepEqual([readdirSync(s.data), readFileSync(s.list, 'utf8')], [before, '{"cut']);
  // no room for the copy: the list itself is written all the same
  rmSync(s.copy); mkdirSync(s.copy);
  r.add(world('orchard'));
  assert.deepEqual(JSON.parse(readFileSync(s.list, 'utf8')).worlds.map((w) => w.slug), ['meadow', 'orchard']);
  assert.match(said.join('\n'), /no copy of the list was kept/);
});

test('a damaged or lost binding file is answered from the last good one, at the start too, until it is good again', async (t) => {
  const s = setup(t), routes = join(s.dir, 'routes.json'), client = join(s.dir, 'client');
  mkdirSync(client);
  writeFileSync(s.list, listOf('eden'));
  writeFileSync(routes, JSON.stringify({ schema: 'souls/world-routes/1', worlds: { eden: { stream: '/s/eden/', canonical: true } } }));
  const good = JSON.stringify({ oldWorldId: 'eden-1', canonicalSlug: 'eden', routesFile: routes, clientDir: client }) + '\n';
  const looked = () => new Promise((r) => setTimeout(r, 1100));   // the file is looked at once a second
  const moved = async (l, how) => {
    assert.equal((await pageFields(l.P, 'eden')).v2Stream, '/s/eden/', `${how}: the page names the new engine's stream`);
    assert.deepEqual(l.started, [], `${how}: the old world is not started`);
  };
  // none was ever there: an ordinary launcher
  let l = await s.start();
  assert.equal((await pageFields(l.P, 'eden')).v2Stream, null);
  await l.close();
  writeFileSync(s.binding, good);
  l = await s.start(); await moved(l, 'good');
  assert.deepEqual([await l.codes(), l.said], [[], []]);
  for (const [how, damage] of [...Object.entries(DAMAGED), ['gone', null]]) {
    const spoil = () => (damage ? writeFileSync(s.binding, damage(good)) : rmSync(s.binding));
    // while it runs
    spoil(); await looked(); await moved(l, `${how}, running`);
    assert.deepEqual(await l.codes(), ['binding-kept'], how);
    assert.match(l.said.at(-1), damage ? /is not a valid binding; the last valid one stays/ : /is missing; the last valid one stays/);
    await l.close();
    // and at the next start
    l = await s.start(); await moved(l, `${how}, at the start`);
    assert.deepEqual(await l.codes(), ['binding-kept'], how);
    assert.equal(l.said.length, 1, how);
    // good again: said once, and no longer a problem
    writeFileSync(s.binding, good); await looked(); await moved(l, `${how}, mended`);
    assert.deepEqual(await l.codes(), [], how);
    assert.match(l.said.at(-1), /is a valid binding again/);
  }
  await l.close();
  // both damaged: refused as before, never an ordinary launcher; both gone, the operator's way back: an ordinary one
  const kept = join(s.data, 'cutover-binding.json.kept');
  writeFileSync(kept, '{"cut');
  for (const spoil of [() => writeFileSync(s.binding, '{"cut'), () => rmSync(s.binding)]) { spoil(); await assert.rejects(s.start(), /cutover\.binding-invalid/); }
  rmSync(kept);
  l = await s.start();
  assert.equal((await pageFields(l.P, 'eden')).v2Stream, null);
});
