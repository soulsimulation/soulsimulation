import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { LookSwitch } from './first-load.ts';
import { LOOK_WORLDS } from './first-names.ts';
import { saidOfLook } from '../../start/inline-config.ts';

/** A view's switch, and how often it asked for the look's code. */
function view(search: string, load: () => Promise<typeof import('./runtime.ts')> = () => import('./runtime.ts'), available = true) {
  const asked = { times: 0 }, scene = new THREE.Scene(), drawn = { opaque: [], transmissive: [], transparent: [] };
  const renderer = { renderLists: { get: () => drawn }, extensions: { has: () => false } } as unknown as THREE.WebGLRenderer;
  const look = new LookSwitch({ worldId: 'w', tier: 'full', search, renderer, scene, available }, () => { asked.times++; return load(); });
  return { look, scene, asked };
}

void test('with the look off its code is never asked for; a page that wants it asks at once, and the first link waits for it', async () => {
  const off = view(''), flat = view('?look=next', undefined, false);
  await off.look.scan(off.scene); off.look.dispose(); await flat.look.scan(flat.scene);
  assert.deepEqual([off.asked.times, off.look.look, flat.asked.times], [0, null, 0]);
  const on = view('?look=next');
  assert.deepEqual([on.asked.times, on.look.look], [1, null]); assert.deepEqual([off.look.coming, flat.look.coming, on.look.coming], [false, false, true], 'known before the code is there');
  await on.look.scan(on.scene);
  assert.equal(on.look.probe().on, true); assert.equal(on.look.coming, true); await on.look.probe().set(false); assert.equal(on.look.coming, false); on.look.dispose();
});

void test('code that fails or hangs never holds the page: it is said once, and what comes late still starts', async (t) => {
  const warn = t.mock.method(console, 'warn', () => {});
  const failed = view('?look=next', () => Promise.reject(Error('gone')));
  await failed.look.scan(failed.scene); await failed.look.probe().set(true); await failed.look.scan(failed.scene);
  assert.deepEqual([failed.look.look, failed.asked.times, warn.mock.callCount()], [null, 1, 1]); assert.equal(failed.look.coming, false, 'the page draws without it');
  let arrive = (_: typeof import('./runtime.ts')) => {};
  const slow = view('?look=next', () => new Promise((r) => { arrive = r; })), closed = view('?look=next', async () => import('./runtime.ts'));
  await slow.look.scan(slow.scene, 1); assert.equal(slow.look.look, null);
  arrive(await import('./runtime.ts')); await slow.look.scan(slow.scene); assert.equal(slow.look.probe().on, true); slow.look.dispose();
  closed.look.dispose(); await closed.look.scan(closed.scene); assert.equal(closed.look.look, null, 'a view closed meanwhile starts nothing');
});

void test('a ?shot page that started with the look off can switch it on, change values and switch it off', async () => {
  const { look, asked } = view(''), probe = look.probe();
  await probe.set(false); assert.deepEqual([asked.times, probe.on, probe.record], [0, false, null]);
  const on = probe.set(true), off = probe.set(false); await Promise.all([on, off]); assert.equal(probe.on, false, 'in the order asked');
  await probe.set(true); assert.deepEqual([asked.times, probe.on], [1, true]);
  assert.equal((await probe.values({ light: { sun: 2 } }))?.light.sun, 2); assert.equal(probe.record?.light.sun, 2);
  await assert.rejects(probe.values({ light: { sum: 1 } } as never), /light\.sum/);
  look.dispose(); assert.equal(probe.on, false);
});

void test('a world the site has switched off on a computer runs as on a phone, and one whose phones have nothing never asks for the code', (t) => {
  const worlds = LOOK_WORLDS as Map<string, { on: boolean; phone: boolean }>, options = (worldId: string) => ({ worldId, tier: 'full' as const, search: '', renderer: {} as THREE.WebGLRenderer, scene: new THREE.Scene(), available: true });
  worlds.set('part', { on: true, phone: true }); worlds.set('none', { on: true, phone: false }); t.after(() => { worlds.delete('part'); worlds.delete('none'); });
  const run = async (worldId: string, site: 'on' | 'off' | null) => { const got: unknown[] = [], s = new LookSwitch(options(worldId), async () => ({ LookNext: class { constructor(o: { tier: string; on: boolean }) { got.push([o.tier, o.on]); } scan() {} dispose() {} } }) as never, site); await s.scan(new THREE.Scene()); s.dispose(); return got; };
  return Promise.all([run('part', null), run('part', 'off'), run('none', null), run('none', 'off')]).then((got) => assert.deepEqual(got, [[['full', true]], [['phone', true]], [['full', true]], []]));
});

void test('without a graphics card the look\'s code is never asked for, the address still brings it, and with a card all is as it was', async (t) => {
  const worlds = LOOK_WORLDS as Map<string, { on: boolean; phone: boolean }>; worlds.set('none', { on: true, phone: false }); t.after(() => { worlds.delete('none'); });
  const run = async (noCard: boolean | undefined, search = '', site: 'on' | 'off' | null = null) => { const got: unknown[] = [], s = new LookSwitch({ worldId: 'none', tier: 'full', search, renderer: {} as THREE.WebGLRenderer, scene: new THREE.Scene(), available: true, noCard }, async () => ({ LookNext: class { constructor(o: { tier: string; on: boolean }) { got.push([o.tier, o.on]); } scan() {} dispose() {} } }) as never, site), coming = s.coming; await s.scan(new THREE.Scene()); s.dispose(); return [coming, ...got]; };
  assert.deepEqual([await run(true), await run(true, '', 'on')], [[false], [false]]); assert.deepEqual(await run(true, '?look=next'), [true, ['full', true]]);
  assert.deepEqual([await run(false), await run(undefined)], [[true, ['full', true]], [true, ['full', true]]]);
  assert.match(readFileSync(new URL('../../world/LiveWorld.tsx', import.meta.url), 'utf8'), /new LookSwitch\(\{[^}]*noCard:shotMode\|\|softwareRenderer\(rendererName\(renderer\)\)\}/, 'the page says so, and a picture page keeps the simpler light unless its address asks: the client waits 20 s at most');
});

void test('page code takes values from first-load.ts only, so the rest of the look stays out of the first load', () => {
  const src = fileURLToPath(new URL('../../', import.meta.url)), here = join(src, 'rendering/look/'), wrong: string[] = [];
  for (const file of readdirSync(src, { recursive: true, encoding: 'utf8' })) {
    const path = join(src, file); if (!/(?<!\.test)\.tsx?$/.test(file) || (path.startsWith(here) && !/first-(load|names)\.ts$/.test(path))) continue;
    for (const [line, from] of readFileSync(path, 'utf8').matchAll(/^\s*(?:import|export)\s+(?!type\b)(?:[^'"\n]*?\bfrom\s*)?['"]([^'"]+)['"]/gm)) if (path.startsWith(here) ? !(path.endsWith('first-load.ts') && from === './first-names.ts' || /^\.\.\/\.\.\/(drawing\/quality-tier|start\/(?:inline-config|drawn-part))\.ts$/.test(from) /* the page's own, there from the start */) : /(^|\/)(look\/(?!first-(?:load|names)\.ts)|InstanceOrder\.ts)/.test(from)) wrong.push(`${file}: ${line.trim()}`);
  }
  assert.deepEqual(wrong, []);
});

void test('of the page\'s config only the words on and off count', () => {
  assert.deepEqual([{ look: 'on' }, { look: 'off' }, { look: 'OFF' }, { look: true }, { look: ['off'] }, {}, null, undefined].map(saidOfLook), ['on', 'off', null, null, null, null, null, null]);
});
