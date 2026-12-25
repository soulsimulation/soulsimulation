import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { WebGLRenderLists } from 'three/src/renderers/webgl/WebGLRenderLists.js';
import { insertShaderText, LookNext, lookMatches, lookNextWanted, registerLookFrame, registerLookPatch, tiered, hourOfDay, type LookFrameContext } from './index.ts';
import { variantOf } from '../../gen-mesh/material-variants.ts';
import { compileUnderLook, dressing, keyValueUnderLook, versionUnderLook } from './first-load.ts';
import { LOOK_MANY, LOOK_WORLDS, lookHere } from './first-names.ts';
import { entryFor, LOOK_DEFAULTS, resolveLook } from './record.ts';
import { WORLD_LOOKS } from './worlds.ts';
import { findBodies } from './groups/halos.ts';
import { StaticBatchOwner } from '../StaticBatchOwner.ts';

/** A renderer as far as the look reads one: the list of what was drawn. */
function view(search: string, worlds = {}, tier: 'full' | 'phone' = 'full') {
  const scene = new THREE.Scene(), drawn = { opaque: [] as unknown[], transmissive: [], transparent: [] };
  const renderer = { renderLists: { get: () => drawn }, extensions: { has: () => false } } as unknown as THREE.WebGLRenderer;
  const look = new LookNext({ worldId: 'w', tier, search, renderer, scene, available: true, worlds });
  const draw = (...meshes: THREE.Mesh[]) => { drawn.opaque = meshes.map((object) => ({ object, material: object.material })); if (look.on) look.collect(); };
  return { look, scene, draw, renderer };
}
type Shader = Parameters<THREE.Material['onBeforeCompile']>[0];
/** What three does for a material without a program of its key: its hook over a fresh shader. */
const compile = (m: THREE.Material) => { const shader = { vertexShader: '', fragmentShader: '#include <common>', uniforms: {} } as unknown as Shader; m.onBeforeCompile(shader, null as unknown as THREE.WebGLRenderer); return shader; };
const mesh = (material: THREE.Material, name = '') => { const m = new THREE.Mesh(new THREE.BoxGeometry(), material); m.name = name; return m; };
const comment = (id: string, order: number) => registerLookPatch({ id, order, applies: () => true, uniforms: { [id]: { value: 0 } }, patch: (s) => { s.fragmentShader += `/${id}`; } });

void test('the switch: next is on, off and flat beat a world whose default is on, and no world turns it on', () => {
  assert.deepEqual([lookNextWanted('?look=next', false), lookNextWanted('', false), lookNextWanted('', true)], [true, false, true]);
  assert.deepEqual([lookNextWanted('?look=off', true), lookNextWanted('?look=flat', true)], [false, false]);
  for (const [id, world] of Object.entries(WORLD_LOOKS)) assert.deepEqual([...LOOK_MANY.get(id) ?? []].sort(), [...new Set((['full', 'phone'] as const).flatMap((tier) => resolveLook(tier, entryFor(tier, world)).detail.many.flatMap((m) => m.things)))].sort(), `${id}: \`detail.many\` in worlds.ts and LOOK_MANY in first-load.ts name the same things`);
  for (const [id, world] of Object.entries(WORLD_LOOKS)) { assert.notEqual(world.on, true, id); assert.deepEqual(LOOK_WORLDS.get(id), { on: world.on === true, phone: !!world.phone?.length }, `${id}: worlds.ts and LOOK_WORLDS in first-names.ts say the same`); assert.ok(!world.on || world.phone, `${id}: a world with its look on says what phones take`); resolveLook('phone', entryFor('phone', world)); }
});

void test('the site switches a world without a release: off gives a computer what its phones have, and nothing is fetched where they have nothing', () => {
  const worlds = new Map([['on', { on: true, phone: true }], ['bare', { on: true, phone: false }], ['held', { on: false, phone: true }]]);
  const here = (world: string, site: 'on' | 'off' | null, search = '') => (['full', 'phone'] as const).map((tier) => lookHere(world, tier, search, site, worlds));
  assert.deepEqual(here('on', null), ['full', 'phone']); assert.deepEqual(here('bare', null), ['full', null], 'computers only'); assert.deepEqual(here('held', null), [null, null]);
  assert.deepEqual(here('on', 'off'), ['phone', 'phone'], 'the phones\' part, by their path'); assert.deepEqual(here('bare', 'off'), [null, null]); assert.deepEqual(here('held', 'off'), [null, null]);
  assert.deepEqual(here('held', 'on'), ['full', 'phone']); assert.deepEqual(here('nobody', 'on'), [null, null], 'a world the page has no values for');
  for (const site of ['on', 'off', null] as const) { assert.deepEqual(here('bare', site, '?look=next'), ['full', 'phone'], 'the address comes first'); assert.deepEqual(here('on', site, '?look=off'), [null, null]); }
  assert.equal(LOOK_WORLDS.size, Object.keys(WORLD_LOOKS).length);
});

void test('a computer without a graphics card has what the phones have, unless its address asks for the look; with a card nothing changes', () => {
  const worlds = new Map([['on', { on: true, phone: true }], ['bare', { on: true, phone: false }], ['held', { on: false, phone: true }]]);
  for (const world of ['on', 'bare', 'held', 'nobody']) for (const site of ['on', 'off', null] as const) for (const tier of ['full', 'phone'] as const) {
    const here = (search: string, ...card: boolean[]) => lookHere(world, tier, search, site, worlds, ...card);
    for (const search of ['', '?look=next', '?look=off', '?look=flat']) assert.equal(here(search, true), here(search), 'with a card: as without the word');
    assert.equal(here('', false), lookHere(world, 'phone', '', site, worlds), `${world}, ${site}: a phone's`); assert.equal(here('?look=next', false), here('?look=next')); assert.equal(here('?look=off', false), null);
  }
  assert.deepEqual([lookHere('bare', 'full', '', null, worlds, false), lookHere('bare', 'full', '', 'on', worlds, false), lookHere('on', 'full', '', null, worlds, false), lookHere('on', 'full', '?look=next', null, worlds, false)], [null, null, 'phone', 'full']);
});

void test('a patch runs once per material, in order, over the material\'s own hook, and the key changes with the switch', () => {
  const offs = [comment('second', 2), comment('first', 1)];
  try {
    const { look, scene, draw } = view('');
    const plain = new THREE.MeshStandardMaterial(), own = new THREE.MeshStandardMaterial();
    own.onBeforeCompile = (s) => { s.fragmentShader += '/own'; }; // three's default key is this function's text
    const a = mesh(plain), b = mesh(own); scene.add(a, b);
    const hooks = [plain, own].map((m) => m.onBeforeCompile), keys = [plain, own].map((m) => m.customProgramCacheKey());
    draw(a, b);
    assert.deepEqual([plain, own].map((m) => m.onBeforeCompile), hooks, 'off touches nothing');
    look.set(true); draw(a, b); draw(a, b);
    assert.equal(compile(plain).fragmentShader, '#include <common>/first/second');
    assert.equal(compile(own).fragmentShader, '#include <common>/own/first/second');
    assert.deepEqual([plain, own].map((m) => m.customProgramCacheKey()), keys.map((k) => `${k}|look:first,second`));
    const version = plain.version; draw(a, b); assert.equal(plain.version, version, 'a settled material is left alone');
    look.set(false);
    assert.equal(plain.version, version + 1);
    assert.deepEqual([plain, own].map((m) => m.customProgramCacheKey()), keys);
    assert.equal(compile(own).fragmentShader, '#include <common>/own');
    assert.ok('first' in compile(plain).uniforms, 'three reuses the earlier program with the latest uniform map');
    look.dispose();
    assert.deepEqual([plain, own].map((m) => m.onBeforeCompile), hooks); assert.ok(!Object.hasOwn(plain, 'onBeforeCompile'));
  } finally { for (const off of offs) off(); }
});

void test('copies, later hooks and replaced hooks never run a patch twice', () => {
  const off = comment('p', 1);
  try {
    const { look, draw } = view('?look=next'), m = new THREE.MeshStandardMaterial(), a = mesh(m); draw(a);
    const copy = m.clone(); copy.onBeforeCompile = m.onBeforeCompile; copy.customProgramCacheKey = m.customProgramCacheKey; draw(a, mesh(copy));
    assert.equal(compile(copy).fragmentShader, '#include <common>/p');
    const inner = m.onBeforeCompile; m.onBeforeCompile = function (s, r) { inner.call(this, s, r); s.fragmentShader += '/later'; }; draw(a);
    assert.equal(compile(m).fragmentShader, '#include <common>/p/later');
    m.onBeforeCompile = (s) => { s.fragmentShader += '/new'; }; draw(a);
    assert.equal(compile(m).fragmentShader, '#include <common>/new/p');
    look.dispose();
  } finally { off(); }
});

void test('dressed again, a thing is asked about as the page has it, not as the look has set it: a bubble keeps its haze', () => {
  const offs = [
    registerLookPatch({ id: 'test-haze', order: 1, applies: (m) => m.name !== 'bubble' && m.blending === THREE.NormalBlending, patch: (s) => { s.fragmentShader += '/haze'; } }),
    registerLookPatch({ id: 'test-bloom', order: 2, applies: (m) => m.name !== 'bubble', patch: (s) => { s.fragmentShader += '/bloom'; }, enter: (m) => { const { blending } = m; m.blending = THREE.CustomBlending; return () => { m.blending = blending; }; } }),
  ];
  try {
    const { look, draw } = view('?look=next', { w: { subjects: { orbs: ['bubble'] }, bloom: { strength: 0.06 }, air: { haze: 5000 } } }), m = new THREE.MeshStandardMaterial(), bubble = new THREE.MeshStandardMaterial({ name: 'bubble', transparent: true }), all = [mesh(m), mesh(bubble)];
    const whole = (when: string) => { assert.match(compile(m).fragmentShader, /\/haze\/bloom/, when); assert.equal(m.blending, THREE.CustomBlending, when); assert.match(bubble.customProgramCacheKey(), /air-distance.*bloom-orbs/, when); assert.equal(bubble.blending, THREE.CustomBlending, when); };
    draw(...all); whole('once'); look.values({ light: { sun: 2 } }); whole('for another record');
    for (const one of [m, bubble]) { const inner = one.onBeforeCompile; one.onBeforeCompile = function (s, r) { inner.call(this, s, r); }; } draw(...all); whole('after the page has put a hook of its own on top');
    look.set(false); assert.deepEqual([m.blending, bubble.blending, bubble.premultipliedAlpha], [THREE.NormalBlending, THREE.NormalBlending, false]); look.dispose();
  } finally { for (const off of offs) off(); }
});

void test('a missing anchor or an error leaves the shader as it was; settings are undone', (t) => {
  const warn = t.mock.method(console, 'warn', () => {});
  const offs = [
    registerLookPatch({ id: 'gone', order: 1, applies: () => true, patch: (s) => insertShaderText(s, 'fragmentShader', '#include <common>', 'x') && insertShaderText(s, 'fragmentShader', '#include <nowhere>', 'y') }),
    registerLookPatch({ id: 'settings', order: 2, applies: (m) => m.name === 'pane', enter: (m) => { const was = m.side; m.side = THREE.BackSide; return () => { m.side = was; }; } }),
  ];
  try {
    const { look, draw } = view('?look=next'), m = new THREE.MeshStandardMaterial({ name: 'pane' }); draw(mesh(m));
    assert.equal(compile(m).fragmentShader, '#include <common>'); compile(m);
    assert.equal(warn.mock.callCount(), 1);
    assert.equal(m.side, THREE.BackSide); look.values({ light: { sun: 2 } }); look.set(false); assert.equal(m.side, THREE.FrontSide);
    look.dispose();
  } finally { for (const off of offs) off(); }
});

void test('the record: defaults, the world\'s values, the phone\'s, overrides in the page; a typo throws', () => {
  const world = { light: { sun: tiered(1.5, 1.2) } };
  assert.deepEqual([resolveLook('full', world).light.sun, resolveLook('phone', world).light.sun, resolveLook('full').light.sun], [1.5, 1.2, 1]);
  assert.throws(() => resolveLook('full', { light: { sum: 1 } } as never), /light\.sum/);
  const { look } = view('', { w: world });
  assert.equal(look.values({ light: { hemi: 0.5 } }).light.sun, 1.5); assert.equal(look.values({ light: { fill: 0 } }).light.hemi, 0.5);
  assert.deepEqual(look.values(null).light, { ...LOOK_DEFAULTS.light, sun: 1.5 });
});

void test('phones take the groups an entry names for them; the rest of it, and all of it elsewhere, is as before', () => {
  const world = { on: true, phone: ['tone', 'light'], tone: { exposure: 1.3 }, light: { sun: tiered(1.5, 1.2) }, glass: { rim: 0.123 } } as const, worlds = { w: world };
  const [full, phone] = (['full', 'phone'] as const).map((tier) => view('', worlds, tier).look);
  assert.deepEqual([full.on, phone.on], [true, true], 'on for both');
  assert.deepEqual([full.record.tone.exposure, full.record.light.sun, full.record.glass.rim], [1.3, 1.5, 0.123]);
  assert.deepEqual([phone.record.tone.exposure, phone.record.light.sun, phone.record.glass], [1.3, 1.2, resolveLook('phone').glass]);
  assert.equal(phone.values({ glass: { rim: 0.2 } }).glass.rim, 0.2, 'values laid over in the page reach every group'); assert.deepEqual(phone.values(null).glass, resolveLook('phone').glass);
  const { phone: _, ...all } = world; assert.equal(view('', { w: all }, 'phone').look.record.glass.rim, 0.123, 'without a list phones take everything');
  assert.deepEqual(resolveLook('full', world), full.record, 'an entry can be read as it stands');
  assert.throws(() => entryFor('full', { phone: ['glas'] } as never), /glas/);
});

void test('a lost graphics context has come back: the features let go of what they drew and begin again, once', () => {
  const log: string[] = [], off = registerLookFrame({ id: 'log', start: () => { log.push('start'); return () => log.push('undo'); }, frame: ({ changed }) => log.push(changed ? 'changed' : 'frame') });
  try {
    const { look, renderer } = view('?look=next'), pass = () => { (renderer as unknown as { shadowMap: object }).shadowMap = {}; }, now = { light: { setLookScale() {} } } as unknown as LookFrameContext, frame = () => look.frame(now);
    pass(); frame(); frame(); pass(); frame(); frame();
    assert.deepEqual(log, ['start', 'changed', 'frame', 'undo', 'start', 'changed', 'frame']);
    look.dispose();
  } finally { off(); }
});

void test('frame features start with the look, hear of a changed record and are undone with it', () => {
  const log: string[] = [], off = registerLookFrame({ id: 'log', start: () => { log.push('start'); return () => log.push('undo'); }, frame: ({ changed }) => log.push(changed ? 'changed' : 'frame') });
  try {
    const { look } = view('?look=next'), now = { light: { setLookScale() {} } } as unknown as LookFrameContext;
    look.frame(now); look.frame(now); look.values({}); look.frame(now); look.set(false);
    assert.deepEqual(log, ['start', 'changed', 'frame', 'changed', 'undo']);
  } finally { off(); }
});

void test('the sun and the fill take the record\'s numbers by day; the night\'s fill stays the page\'s own', () => {
  const { look } = view('?look=next', { w: { light: { sun: 1.5, hemi: 0.7 } } }), got: number[][] = [];
  const light = { setLookScale: (...k: number[]) => got.push(k.map((x) => Math.round(x * 100) / 100)) };
  for (const daylight of [1, 0.5, 0, null]) look.frame({ light, daylight } as unknown as LookFrameContext);
  look.set(false);
  assert.deepEqual(got, [[1.5, 0.7, 1], [1.5, 0.85, 1], [1.5, 1, 1], [1.5, 0.7, 1], [1, 1, 1]]);
});

type List = { init(): void; push(...item: unknown[]): void; finish(): void };
void test('a render that ended in an error, and a material that cannot be dressed, leave the others their look', () => {
  const off = comment('p', 1), lists = new (WebGLRenderLists as unknown as new () => { get(scene: THREE.Scene, depth: number): List })(), scene = new THREE.Scene(), own = lists.get;
  const look = new LookNext({ worldId: 'w', tier: 'full', search: '?look=next', renderer: { renderLists: lists } as unknown as THREE.WebGLRenderer, scene, available: true, worlds: {} }), warn = console.warn, said: string[] = [];
  let open = 0; // renders three has not closed: it takes the list with that number
  const frame = () => { look.frame({ shot: true } as Parameters<LookNext['frame']>[0]); const list = lists.get(scene, open); list.init(); scene.traverse((o) => { const m = o as THREE.Mesh; if (m.isMesh) list.push(m, m.geometry, m.material as THREE.Material, 0, 0, null, { reversedDepth: false }); }); list.finish(); look.collect(); };
  const has = (m: THREE.Mesh) => compile(m.material as THREE.Material).fragmentShader.includes('/p'), add = (name: string) => { const m = mesh(new THREE.MeshStandardMaterial({ name }), name); scene.add(m); return m; };
  console.warn = (...a) => { said.push(a.join(' ')); };
  try {
    add('first'); frame(); open = 1; const late = add('late'); frame(); assert.ok(has(late), 'drawn from the second list');
    const bad = add('bad'), next = add('next'); Object.defineProperty(bad.material, 'needsUpdate', { set() { throw Error('no'); } });
    frame(); frame(); assert.ok(has(next), 'after the bad one'); assert.equal(said.filter((x) => x.includes("material 'bad'")).length, 1, said.join());
    assert.equal(said.filter((x) => x.includes('never closed')).length, 1, 'and said once');
    look.set(false); assert.equal(lists.get, own, 'three has its own back'); look.dispose();
  } finally { console.warn = warn; off(); }
});

void test('a lamp that takes a new material for its next glow step is drawn dressed at once', () => {
  const off = comment('p', 1), lists = new (WebGLRenderLists as unknown as new () => { get(scene: THREE.Scene, depth: number): List })(), scene = new THREE.Scene(), base = new THREE.MeshStandardMaterial({ name: 'lamp' }), lamp = mesh(base, 'lamp'); scene.add(lamp);
  const look = new LookNext({ worldId: 'w', tier: 'full', search: '?look=next', renderer: { renderLists: lists } as unknown as THREE.WebGLRenderer, scene, available: true, worlds: {} });
  /** Whether the lamp wears the look when three draws it: after its list is closed, before the page collects. */
  const drawn = () => { if (look.on) look.frame({ shot: true } as Parameters<LookNext['frame']>[0]); const list = lists.get(scene, 0); list.init(); list.push(lamp, lamp.geometry, lamp.material, 0, 0, null, { reversedDepth: false }); list.finish(); const has = compile(lamp.material as THREE.Material).fragmentShader.includes('/p'); if (look.on) look.collect(); return has; };
  const step = (q: number) => { lamp.material = variantOf(base, `glow:${q}`, (m) => { m.emissiveIntensity = q; }); };
  try {
    look.scan(scene); assert.equal(drawn(), true); step(2); assert.equal(drawn(), true, 'the first draw of a step'); step(3); assert.equal(drawn(), true);
    look.set(false); step(4); assert.equal(drawn(), false, 'off: nothing is touched'); assert.ok(!Object.hasOwn(lamp.material, 'onBeforeCompile')); assert.ok(!Object.hasOwn(lists.get(scene, 0), 'finish') || lists.get(scene, 0).finish.name !== 'end', 'three has its own back'); look.dispose();
  } finally { off(); }
});

void test('a patched material stays in its merged batch through the switch', async () => {
  const off = comment('batch', 1);
  try {
    const { look, scene, draw } = view(''), root = new THREE.Group(), textured = new THREE.MeshStandardMaterial({ map: new THREE.Texture() }), plain = new THREE.MeshStandardMaterial();
    root.add(mesh(textured), mesh(textured), mesh(plain), mesh(plain)); scene.add(root); scene.updateMatrixWorld(true);
    const batches = new StaticBatchOwner(scene), render = () => { batches.withRender(() => draw(...scene.children.flatMap((o) => o.children).filter((o): o is THREE.Mesh => (o as THREE.Mesh).isMesh))); return batches.inspection(); };
    await batches.prepare([root], { generation: 1, sharePlainMaterials: true });
    assert.equal(render().batches, 2);
    const before = [compileUnderLook(textured), keyValueUnderLook(textured), versionUnderLook(textured)];
    look.set(true); assert.notEqual(textured.customProgramCacheKey(), before[1]);
    assert.deepEqual([compileUnderLook(textured), keyValueUnderLook(textured), versionUnderLook(textured)], before);
    render(); assert.equal(render().fallbackLastRender, 0);
    look.set(false); assert.equal(render().fallbackLastRender, 0);
    look.set(true); await batches.prepare([root], { generation: 2, sharePlainMaterials: true }); assert.equal(render().usedLastRender, 2, 'and is merged when patched already');
    batches.dispose(); look.dispose();
  } finally { off(); }
});

/** Two pieces of clay and two plain ones in one cell, and two lamps found by their mesh's name, each piece with a material of its own as its file brings it. */
function cell(tier: 'full' | 'phone' = 'full') {
  const world = { subjects: { lamps: ['level-* glow'] }, ceramic: { of: ['clay'] } }, scene = new THREE.Scene(), root = new THREE.Group(), drawn = { opaque: [], transmissive: [], transparent: [] };
  const look = new LookNext({ worldId: 'w', tier, search: '', renderer: { renderLists: { get: () => drawn } } as unknown as THREE.WebGLRenderer, scene, available: true, worlds: { w: world } });
  const piece = (material: string, name = '') => { const m = mesh(new THREE.MeshStandardMaterial({ name: material, color: 0x884422 }), name); m.geometry.setAttribute('bend', new THREE.BufferAttribute(new Float32Array(24 * 2).fill(0.5), 2)); root.add(m); return m; };
  const clay = [piece('clay'), piece('clay')], plain = [piece('wood'), piece('stone')], lamps = [piece('lit', 'level-0 glow'), piece('lit', 'level-1 glow')]; scene.add(root); scene.updateMatrixWorld(true);
  const batches = new StaticBatchOwner(scene); let generation = 0;
  return { look, scene, clay, plain, lamps, batches, prepare: () => batches.prepare([root], { generation: ++generation, sharePlainMaterials: true, incremental: true, hideWholeRoots: true }),
    /** What is drawn, by material name, with the attributes and corners of each: merged ones first. */
    seen: () => batches.withRender(() => { const out: string[] = []; for (const from of [batches.group, root]) from.traverseVisible((o) => { const { isMesh, material, geometry: g } = o as THREE.Mesh; if (isMesh) out.push(`${(material as THREE.Material).name}: ${Object.keys(g.attributes).sort()} ${g.attributes.position.count}`); }); return out; }, dressing.count) };
}
void test('clay keeps its name and all its attributes: what the look dresses by name is never merged as plain, and only while the look is on', async () => {
  const ALL = ['Derived static material: color,normal,position 144'], REST = ['Derived static material: color,normal,position 96'], CLAY = Array<string>(2).fill('clay: bend,normal,position,uv 24');
  const { look, scene, clay, lamps, batches, prepare, seen } = cell();
  await prepare(); assert.deepEqual(seen(), ALL, 'without the look all six are one'); const was = batches.group.children[0];
  look.set(true); assert.deepEqual(seen().slice(0, 2), CLAY, 'the old merge is dropped in the same frame'); await prepare(); assert.deepEqual(seen(), [...REST, ...CLAY]);
  for (const m of clay) assert.match(m.material.customProgramCacheKey(), /look:.*ceramic/);
  assert.equal(findBodies(scene, look.record).filter(({ object }) => lamps.some((l) => l === object)).length, 2, 'the lamps are merged, and still found by their names');
  look.values({ ceramic: { of: ['stone'] } }); await prepare(); assert.deepEqual(seen(), ['Derived static material: color,normal,position 120', 'stone: bend,normal,position,uv 24'], 'other names, another choice');
  look.values(null); look.set(false); await prepare(); assert.deepEqual(seen(), ALL); const now = batches.group.children[0] as THREE.Mesh;
  for (const k of ['position', 'normal', 'color'] as const) assert.deepEqual(now.geometry.attributes[k].array, (was as THREE.Mesh).geometry.attributes[k].array, `${k}: the same as before the look`);
  batches.dispose(); look.dispose();
  const phone = cell('phone'), before = dressing.count; phone.look.set(true); await phone.prepare(); assert.deepEqual(phone.seen(), ALL, 'phones merge as before'); assert.equal(dressing.count, before); phone.batches.dispose(); phone.look.dispose();
});

void test('what a feature does before the first link is linked with the scene, once dressed, and undone when the look goes off', () => {
  const made = new THREE.MeshStandardMaterial(), thing = mesh(made), told: string[] = [];
  const offs = [registerLookPatch({ id: 'test-early', order: 1, applies: (m) => m === made, patch: () => true }), registerLookFrame({ id: 'test-early', start() { told.push('start'); }, beforeLink({ scene }) { if (!thing.parent) scene.add(thing); told.push('before'); return () => { thing.removeFromParent(); told.push('undone'); }; } }),
    registerLookFrame({ id: 'test-broken', beforeLink() { throw Error('not the others\' trouble'); } })];
  try {
    const v = view('?look=next'), was = compileUnderLook(made); assert.notEqual(made.onBeforeCompile, was, 'the look is on it before any frame'); v.look.scan(v.scene); v.look.scan(thing); assert.deepEqual(told, ['before', 'before'], 'a part of the scene does not call it');
    v.look.set(false); assert.deepEqual([thing.parent, told.at(-1)], [null, 'undone']); v.look.dispose();
  } finally { for (const off of offs) off(); }
});

void test('subjects match a material, the object or what it is part of; hours read the drawn clock', () => {
  const m = mesh(new THREE.MeshStandardMaterial({ name: 'clear-pane' })), entity = new THREE.Group(); entity.userData.entity = 'hall_1'; entity.name = 'entity Hall'; entity.add(m);
  const is = (...p: string[]) => lookMatches(p, m.material as THREE.Material, m);
  assert.deepEqual([is(), is('CLEAR-*'), is('clear'), is('entity hall'), is('hall_*')], [false, true, false, true, true]);
  // the record changed and the thing is gone: the material is still what it was
  assert.equal(lookMatches(['hall_*'], m.material as THREE.Material, null), true);
  const pool = new THREE.Object3D(); pool.name = 'instances:4f9a:1'; pool.userData.part = 'instances:kit:glass:2';
  assert.deepEqual(['*kit:glass:2', 'instances:kit:glass:*', 'kit:glass:2'].map((p) => lookMatches([p], null, pool)), [true, true, false]);
  assert.equal(hourOfDay('2026-06-21T16:30:00'), 16.5); assert.equal(hourOfDay(null), null);
});

void test('a closed view keeps nothing: its scene can be freed, whatever has looked at it', async () => {
  const names = () => Object.keys(globalThis).filter((k) => k.startsWith('__')), before = names(); let scene: WeakRef<THREE.Scene> | null = null;
  (() => {
    const v = view('?look=next'); v.scene.add(mesh(new THREE.MeshStandardMaterial())); v.look.scan(v.scene);
    v.look.frame({ night: 0, light: { setLookScale() {} } } as unknown as LookFrameContext); assert.ok(names().length > before.length, 'its probes are there while it is on');
    v.look.set(false); v.look.dispose(); v.scene.clear(); scene = new WeakRef(v.scene);
  })();
  assert.deepEqual(names(), before);
  const { setFlagsFromString } = await import('node:v8'), { runInNewContext } = await import('node:vm'); setFlagsFromString('--expose-gc'); const collect = runInNewContext('gc') as () => void;
  for (let i = 0; i < 5; i++) { await new Promise((r) => setTimeout(r, 0)); collect(); }
  assert.equal((scene as unknown as WeakRef<THREE.Scene>).deref()?.type, undefined);
});
