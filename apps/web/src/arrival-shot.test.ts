// P7f: one arrival camera for the poster, LiveWorld and the broadcast's first shot (arrival-shot.ts).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { ALONE } from './app-cdn.ts';
import { IN_REACH, travels, worldArrivalPose } from './arrival-shot.ts';
import { entityArrivalPose } from './entity-arrival.ts';
import { godTourViews } from './world-env.ts';
import { HEART, type HeartView } from './camera/heart.ts';
import { heartPiece, loadHeart } from './camera/heart-load.ts';
import { WorldBroadcast } from './WorldBroadcast.ts';
import { openingMove } from './WorldTour.ts';
import { liftHorizon } from './broadcast-horizon.ts';
import { arrivalMark } from './arrival-marks.ts';
import { FIRST_MOVE } from './camera/first-move.ts';
import type { Spot } from './camera/first-souls.ts';

// a god world with two named landmarks and flat ground
const thing = (id: string, name: string, x: number, z: number, half: number) => ({ id, name, def: 'house', in: { parent: 'world' }, x, z, half });
/** The heart's view an arrival opens on. */
const seen = (a: { opening: unknown }) => a.opening as HeartView;
/** On a page of this address and device: a phone (a touch screen, 390 px on its shorter side) or a computer; `souls` live in its world. */
function on<T>(device: 'phone' | 'computer', souls: number, search: string, run: () => T): T {
  const g = globalThis as unknown as Record<string, unknown>, was = Object.fromEntries(['window', 'location', 'matchMedia', 'screen'].map((k) => [k, Object.getOwnPropertyDescriptor(g, k)]));
  const set = (k: string, value: unknown) => Object.defineProperty(g, k, { value, configurable: true, writable: true });
  set('window', { __simWorldSouls: souls }); set('location', { search, hash: '', pathname: '/w/fixture' }); set('matchMedia', () => ({ matches: device === 'phone' })); set('screen', device === 'phone' ? { width: 390, height: 844 } : { width: 1440, height: 900 });
  try { return run(); } finally { for (const [k, d] of Object.entries(was)) if (d) Object.defineProperty(g, k, d); else delete g[k]; }
}
const things = [thing('e_small', 'kiosk', 40, 10, 2), thing('e_big', 'region-campus-library', -30, 20, 9)];
const layer = {
  model: {
    entities: new Map(things.map((t) => [t.id, t])),
    resolvedDef: () => ({ make: { kind: 'gen' }, tags: ['building'], components: {} }), worldPose: (e: unknown) => ({ ...e as { x: number; z: number }, y: 0, yaw: 0, s: 1 }),
    footprint: (e: unknown) => { const t = e as (typeof things)[number]; return [{ c: [t.x, t.z] as [number, number], half: [t.half, t.half] as [number, number], yaw: 0, y0: 0, y1: 6 }]; },
    editSeq: 7,
  },
  viewBounds: (): [number, number, number, number] => [-40, 0, 45, 30],
  entityCount: 2,
  groundAt: (x: number, z: number) => (Math.abs(x) < 500 && Math.abs(z) < 500 ? 1 : null),
  arrivalAt: () => null,
  awake: (): readonly Spot[] | null => [[-20, 10], [5, 0]],
};

test('#11376: where the overview\'s own part has not come when the world\'s records have, a computer opens exactly as before, and that stands', async () => {
  const page = { ...layer }, open = (l: typeof layer, device: 'phone' | 'computer' = 'computer') => on(device, 2, '', () => worldArrivalPose(l, 16 / 9));
  const before = open(layer, 'phone'); assert.deepEqual(before.opening, { id: 'god:e_big', tour: true });
  assert.deepEqual(open(page), before);
  // it fails twice: the page is not loaded anew for it, and who asks later gets it
  const errors: Error[] = [], hook = registerHooks({ resolve(at, ctx, next) { if (at === './heart.ts' && errors.length < 2) { errors.push(new Error('offline')); throw errors.at(-1); } return next(at, ctx); } }), alive = setInterval(() => {}, 100);
  try { await loadHeart(); assert.equal(errors.length, 2); assert.equal(heartPiece(), null); for (const e of errors) assert.ok((globalThis as unknown as Record<string, WeakSet<object>>)[ALONE].has(e)); await loadHeart(); } finally { hook.deregister(); clearInterval(alive); }
  assert.deepEqual(open(page), before, 'it does not change under a visitor'); assert.equal(open({ ...layer }).opening?.id, HEART, 'the next world has it');
});

test('P7f, #11376: the arrival is one view of the heart of what is built, whoever lives there and whether or not anything has a name', () => {
  const a = worldArrivalPose(layer, 390 / 844);
  assert.deepEqual([a.eye, a.target, a.fov, a.opening?.id], [seen(a).p, seen(a).target, 45, HEART]);
  // the large hall is the heart: it is in front of the camera, which looks down on it, the horizon in the upper part
  const to = [-30 - a.eye[0], 20 - a.eye[2]], look = [a.target[0] - a.eye[0], a.target[2] - a.eye[2]], d = Math.hypot(look[0], look[1]);
  assert.ok((to[0] * look[0] + to[1] * look[1]) / Math.hypot(to[0], to[1]) / d > .97); assert.ok(a.eye[1] > 8);
  const down = Math.atan2(a.eye[1] - a.target[1], d) * 180 / Math.PI; assert.ok(down > 5 && down < 18, `${down}`);
  const nameless = { ...layer, model: { ...layer.model, entities: new Map(things.map(({ name: _, ...t }) => [t.id, t])), editSeq: 8 } };
  assert.deepEqual(worldArrivalPose(nameless, 390 / 844).eye, a.eye);
});

test('#11376: a thing named `arrival` says which settlement a world opens on; without it, the one with the most built', () => {
  const row = (at: number, n: number) => Array.from({ length: n }, (_, k) => thing(`e_${at}_${k}`, 'house', at + (k % 4) * 15, Math.floor(k / 4) * 15, 4)), all = [...row(-300, 12), ...row(300, 4)];
  const opens = (seq: number, arrival: [number, number] | null) => { const w = { ...layer, model: { ...layer.model, entities: new Map(all.map((t) => [t.id, t])), editSeq: seq }, arrivalAt: () => arrival, awake: () => [arrival ?? [-300, 0]] as Spot[] }; return worldArrivalPose(w, 16 / 9).target[0]; };
  assert.ok(opens(20, null) < -200); assert.ok(opens(21, [290, -8]) > 200); assert.ok(opens(22, [-290, -8]) < -200);
});

test('#11376: a world where nothing stands keeps the framing of what there is, and opens on it', () => {
  const bare = { ...layer, model: { ...layer.model, entities: new Map(), editSeq: 9 } }, framed = entityArrivalPose(layer.viewBounds(), 2, layer.groundAt, 45, 390 / 844, 1, null), a = worldArrivalPose(bare, 390 / 844);
  assert.deepEqual([a.eye, a.target], [framed.eye, framed.target]); assert.deepEqual([seen(a)?.p, seen(a)?.target], [framed.eye, framed.target]);
});

test('#11376: a new world, where a lamp is all that is built and Souls stand about, opens on today\'s framing, not on a meadow round the lamp', () => {
  const lamp = { id: 'e_lamp', name: 'lamp', def: 'house', in: { parent: 'world' }, x: 90, z: -70, half: .1 }, young = { ...layer, model: { ...layer.model, entities: new Map([[lamp.id, lamp]]), editSeq: 12 }, viewBounds: (): [number, number, number, number] => [80, -80, 100, -60], entityCount: 1, arrivalAt: (): [number, number] => [4, 6] };
  for (const aspect of [390 / 844, 16 / 9]) { const a = worldArrivalPose({ ...young }, aspect), framed = entityArrivalPose(young.viewBounds(), 1, layer.groundAt, 45, aspect, 1, [4, 6]); assert.deepEqual([a.eye, a.target, seen(a)?.p], [framed.eye, framed.target, framed.eye]);
    assert.ok(Math.hypot(a.target[0] - 4, a.target[2] - 6) < 1, 'round the spot where the world has newcomers arrive'); }
});

test('#11376: a link to a Soul, a moment or a place opens as it did, and hands Broadcast no view', () => {
  const g = globalThis as { location?: unknown }, was = g.location, framed = entityArrivalPose(layer.viewBounds(), 2, layer.groundAt, 45, 390 / 844, 1, null);
  try { for (const link of ['#soul/s_ash', '?follow=1#soul/s_ash', '#t=1200000', '?at=3,4', '?place=square']) { g.location = new URL(link, 'http://offline.invalid/w/fixture'); const a = worldArrivalPose(layer, 390 / 844); assert.deepEqual([a.eye, a.target, a.opening], [framed.eye, framed.target, null], link); } } finally { g.location = was; }
});

test('P7f, #11376: a phone opens as before: with Souls on its tour\'s first view, at the push\'s start', () => {
  const views = godTourViews(layer, layer.groundAt), a = on('phone', 2, '', () => worldArrivalPose(layer, 390 / 844)), lifted = liftHorizon(views[0].p, views[0].target);
  assert.equal(views[0].id, 'god:e_big'); assert.notDeepEqual(lifted, [...views[0].target], 'the fixture looks down, so the lift shows');
  assert.deepEqual([a.eye, a.target, a.fov, a.opening], [[...views[0].p], lifted, 45, { id: 'god:e_big', tour: true }]);
  const k0 = openingMove(views[0]).at(0); assert.deepEqual([a.eye, a.target, a.fov], [k0.position, liftHorizon(k0.position, k0.target), k0.fov]);
  // (a link opens on it too, as before)
  assert.deepEqual(on('phone', 2, '?follow=1', () => worldArrivalPose(layer, 390 / 844)).eye, a.eye);
});

test('P7f, #11376: a phone frames what was built where no Souls live; asked for the full page it opens on the heart, and a computer in a narrow window does', () => {
  const framed = entityArrivalPose(layer.viewBounds(), 2, layer.groundAt, 45, 390 / 844, 1, null), a = on('phone', 0, '', () => worldArrivalPose(layer, 390 / 844));
  assert.deepEqual([a.eye, a.target, a.opening], [framed.eye, framed.target, null]);
  for (const souls of [0, 2]) for (const [device, search] of [['phone', '?quality=full'], ['computer', '']] as const) assert.equal(on(device, souls, search, () => worldArrivalPose(layer, 390 / 844)).opening?.id, HEART);
});

test('P7f: on a phone Broadcast\'s first view shot starts exactly where the poster stands, also once the arrival is over', () => {
  arrivalMark('first-live-frame'); const views = godTourViews(layer, layer.groundAt), a = on('phone', 2, '', () => worldArrivalPose(layer, 390 / 844)), b = new WorldBroadcast();
  b.hints = () => ({ soulEntity: () => null, eden: false, daylight: 1, views }); b.opening = a.opening;
  const shot = b.sample({}, {}, {} as never, 10, 0.1, 390 / 844, 50, 0.016);
  assert.deepEqual([shot?.pose?.position, shot?.pose?.target, shot?.shot], [a.eye, a.target, 'tour:push:god:e_big'], 'lifted once'); assert.equal(b.opening, null, 'used once');
});

test('P7f: Broadcast\'s first shot is exactly the arrival\'s view, lifted no second time', () => {
  const b = new WorldBroadcast(), a = worldArrivalPose(layer, 390 / 844); b.hints = () => ({ soulEntity: () => null, eden: false, daylight: 1 }); b.opening = a.opening;
  const shot = b.sample({}, {}, {} as never, 10, 0.1, 390 / 844, 50, 0.016);
  assert.deepEqual([shot?.pose?.position, shot?.pose?.target, shot?.shot], [a.eye, a.target, 'tour:push:world:first'], 'the poster = the broadcast\'s first frame');
  assert.equal(b.opening, null, 'used once');
});

test('PERF-ARRIVAL (#1481): the landmark scan reads the same views through groundPeek and bakes no terrain tile', async () => {
  const { Terrain, emptyGround, groundSchema } = await import('@souls/ground');
  const g = emptyGround(200, 0); g.landforms.push({ id: 'hill', kind: 'bump', c: [10, 12], r: 30, h: 6, peak: 1 } as never, { id: 'dip', kind: 'bump', c: [-35, 5], r: 14, h: -2, peak: 1 } as never);
  const ground = groundSchema.parse(g), baked = new Terrain(ground), peeked = new Terrain(ground);
  // two models (godTourViews caches per model) over the same things
  let seq = 100; const model = () => ({ ...layer.model, editSeq: ++seq, entities: new Map(layer.model.entities) });  // a fresh cache key each
  const a = godTourViews({ model: model() }, (x, z) => baked.sample(x, z)), b = godTourViews({ model: model() }, (x, z) => peeked.peek(x, z));
  assert.deepEqual(b, a);
  assert.ok(baked.cachedTiles > 0, 'the scan touches terrain'); assert.equal(peeked.cachedTiles, 0, 'peek baked nothing');
});

test('the page\'s first part does not carry the opening camera: LiveWorld hands it to the layer as soon as it has one (#10759)', () => {
  const seen = new Set<string>(), walk = (file: URL) => {
    if (seen.has(file.pathname) || !existsSync(file)) return; seen.add(file.pathname);
    for (const m of readFileSync(file, 'utf8').matchAll(/^(?:import|export)\s+(?!type\b)(?:[^'"\n]*?\sfrom\s*)?['"](\.[^'"]+\.ts)['"]/gm)) walk(new URL(m[1], file));
  };
  walk(new URL('./early-entry.ts', import.meta.url)); const names = [...seen].map((f) => f.slice(f.lastIndexOf('/') + 1));
  assert.ok(names.includes('WorldEntityLayer.ts') && names.includes('entity-arrival.ts') && names.length > 60, `${names.length} files`); assert.ok(!names.includes('arrival-shot.ts'));
  // (nor a phone's early picture or the page's own script the choice of the overview: a part of its own, asked for at the very start)
  assert.ok(names.includes('heart-load.ts')); walk(new URL('./early-render.ts', import.meta.url)); walk(new URL('./LiveWorld.tsx', import.meta.url)); assert.ok([...seen].some((f) => f.endsWith('/arrival-shot.ts')) && ![...seen].some((f) => f.endsWith('/heart.ts')));
  assert.match(readFileSync(new URL('./early-entry.ts', import.meta.url), 'utf8'), /^try \{ if \(newWorld && opensOnHeart\(\)\) void loadHeart\(\); \}/m);
  assert.match(readFileSync(new URL('./LiveWorld.tsx', import.meta.url), 'utf8'), /const entityLayer=early\?\.layer\?\?new WorldEntityLayer\(apiPath\);entityLayer\.opensOn=worldArrivalPose;/);
});

// #11377: whether a page opens on the overview is settled once, as the world's records come (arrival-shot.ts `travels`)
const opening = (awake: readonly Spot[] | null, more: object = {}) => { const w = { ...layer, awake: () => awake, ...more }; return { w, a: on('computer', 2, '', () => worldArrivalPose(w, 16 / 9)) }; };

test('#11377: where somebody who could be the first scene is too far off, or it is not known who is where, a computer opens exactly as before', () => {
  const before = on('phone', 2, '', () => worldArrivalPose(layer, 16 / 9)); assert.deepEqual(before.opening, { id: 'god:e_big', tour: true });
  for (const [why, awake] of [['all far', [[900, 0], [905, 3]]], ['one of three far', [[-20, 10], [0, 0], [-30, 20 + IN_REACH + 1]]], ['far from each other', [[-400, 0], [400, 0]]], ['not known', null]] as [string, Spot[] | null][]) {
    const { w, a } = opening(awake); assert.deepEqual(a, before, why); assert.equal(on('computer', 2, '', () => travels(w, 16 / 9)), false, why);
    // (a link opens as before there too)
    assert.deepEqual(on('computer', 2, '?follow=1', () => worldArrivalPose({ ...w }, 16 / 9)), before, why);
  }
  // records that can't be read are not known either: the page still opens
  assert.deepEqual(opening(null, { awake: () => { throw new Error('a record nobody can read'); } }).a, before);
  // no port, as on a page that never says who is where; and no Souls at all in a world that is not known: the framing of what was built
  assert.deepEqual(opening(null, { awake: undefined }).a, before); const framed = entityArrivalPose(layer.viewBounds(), 2, layer.groundAt, 45, 16 / 9, 1, null), none = on('computer', 0, '', () => worldArrivalPose({ ...layer, awake: () => null }, 16 / 9)); assert.deepEqual([none.eye, none.target, none.opening], [framed.eye, framed.target, null]);
});

test('#11377: with everybody near, it opens on the heart to travel from there; nobody awake: only where all that is built is near', () => {
  assert.equal(opening([[-20, 10], [0, 0], [-30, 20 + IN_REACH - 5]]).a.opening?.id, HEART); assert.ok(IN_REACH <= FIRST_MOVE.farthest - 25, 'they walk on until the camera sets off');
  assert.equal(opening([]).a.opening?.id, HEART); assert.deepEqual(opening([], { viewBounds: () => [-900, 0, 45, 30] }).a.opening, { id: 'god:e_big', tour: true });
});

test('#11377: that answer stands for the page, whoever walks where meanwhile, and nobody is asked twice', () => {
  let asked = 0, at: Spot[] | null = null; const w = { ...layer, awake: () => { asked++; return at; } }, id = () => on('computer', 2, '', () => worldArrivalPose(w, 16 / 9)).opening?.id;
  assert.equal(id(), 'god:e_big'); at = [[-20, 10]]; assert.equal(id(), 'god:e_big'); assert.equal(asked, 1);
  const near = { ...layer, awake: () => at }, of = () => on('computer', 2, '', () => worldArrivalPose(near, 16 / 9)).opening?.id; assert.equal(of(), HEART); at = [[5000, 0]]; assert.equal(of(), HEART);
});

test('#11377: as before means Broadcast too: the push of its first town view from where the camera is, no overview, and the part for the travelling is never fetched', async () => {
  let fetched = 0; const b = new WorldBroadcast({ first: () => { fetched++; return Promise.reject(new Error('not asked for')); } }), views = godTourViews(layer, layer.groundAt), { a } = opening([[900, 0]]);
  b.hints = () => ({ soulEntity: () => null, eden: false, daylight: 1, views }); b.opening = a.opening; assert.equal(b.opensOnOverview, false); const shot = b.sample({}, {}, {} as never, 10, 0.1, 16 / 9, 50, 0.016);
  assert.deepEqual([shot?.pose?.position, shot?.pose?.target, shot?.shot], [a.eye, a.target, 'tour:push:god:e_big']); for (let i = 1; i < 60; i++) b.sample({}, {}, {} as never, 10 + i, 0.1, 16 / 9, 50 + i / 4, 0.25);
  await Promise.resolve(); assert.equal(fetched, 0);
});
