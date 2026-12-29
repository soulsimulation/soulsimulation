// #11376: a page that builds near things first builds the ground and the things round the picture the world opens on (WorldEntityLayer.start).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { WorldModel, applyBatch, coreLibrary } from '@souls/world-compiler';
import { entityArrivalPose } from './entity-arrival.ts';

type Pose = { eye: readonly number[]; target: readonly number[] };
// (what is fetched later has its own long timers: they don't hold this file up)
const timer = globalThis.setTimeout; globalThis.setTimeout = ((f: () => void, ms?: number, ...a: unknown[]) => { const t = timer(f, ms, ...a as []); if (ms! >= 5000) t.unref(); return t; }) as typeof setTimeout;
const HOUSE = 'core/cottage@1';
/** Where a page at this address builds round first, with these houses in the world; and what the framing of all of it is. */
async function begins(address: string, houses: readonly (readonly [number, number])[], souls?: number, awake: readonly (readonly [number, number])[] | null = houses.slice(1)) {
  const g = globalThis as unknown as Record<string, unknown>; g.location = new URL(address, 'http://offline.invalid'); g.innerWidth = 390; g.innerHeight = 844;
  const { WorldEntityLayer } = await import('./WorldEntityLayer.ts'); g.window ??= {}; // (only now: what listens on a page keeps out)
  (g.window as Record<string, unknown>).__simWorldSouls = souls;
  const world = new WorldModel({ constants: { ground: 'land', extent: 600 }, seed: 'opens' }); world.library = coreLibrary();
  if (houses.length) { const r = applyBatch(world, { ops: houses.map(([x, z], i) => ({ op: 'place', def: HOUSE, name: `house${i}`, p: [x, z] })) } as never, 'god', 0) as { result: { accepted: boolean } }; assert.equal(r.result.accepted, true, JSON.stringify(r.result).slice(0, 300)); }
  const layer = new WorldEntityLayer((p) => p), stop = new AbortController(); let near: number[][] | null = null, asked = 0, travelling = 0; const { travels, worldArrivalPose } = await import('./arrival-shot.ts'); await (await import('./camera/heart-load.ts')).loadHeart();
  layer.opensOn = (...a) => { asked++; return worldArrivalPose(...a); }; layer.awake = () => awake; layer.travels = () => { travelling++; return travels(layer); }; // (as LiveWorld does)
  // the first thing built is the ground: where, says what it is built round
  (layer as unknown as { terrainSteps: unknown }).terrainSteps = (_o: unknown, _a: unknown, first?: { at: number[][] }) => { near = first?.at ?? null; stop.abort(); return [][Symbol.iterator](); };
  const snap = { contract: 'world/1', seq: 1, constants: world.constants, state: world.state, seed: world.seed, defs: [...world.defs.values()], entities: [...world.entities.values()], ground: world.ground() };
  await layer.start(stop.signal, undefined, snap as never).catch((e) => { if (!stop.signal.aborted) throw e; });
  const all = entityArrivalPose(layer.arrivalBox(), layer.entityCount, layer.groundAt, 45, 390 / 844, 1, layer.arrivalAt());
  return { asked, travelling, near: near as number[][] | null, all: [[all.target[0], all.target[2]], [all.eye[0], all.eye[2]]], layer };
}
const two: [number, number][] = [[-120, 0], [120, 0], [120, 22], [142, 0], [142, 22]];

test('the near ground is that of the heart, which the page then shows', async () => {
  const { near, all, layer } = await begins('/w/fixture?nearM=35', two), { worldArrivalPose } = await import('./arrival-shot.ts'), p: Pose = worldArrivalPose(layer as never, 390 / 844);
  assert.deepEqual(near, [[p.target[0], p.target[2]], [p.eye[0], p.eye[2]]]); assert.notDeepEqual(near, all);
  assert.ok(Math.hypot(near![0][0] - 131, near![0][1] - 11) < 30, `${near![0]}: at the four houses, not in the middle of all five`);
});
test('a phone\'s is round the framing of all that is built, with Souls and without, whatever view it opens on', async () => {
  for (const souls of [undefined, 3]) { const { near, all } = await begins('/w/fixture?quality=phone', two, souls); assert.ok(near); assert.deepEqual(near, all, `${souls}`); }
});
test('with nothing built it is round the framing of the ground, as before', async () => { const { near, all } = await begins('/w/fixture?nearM=35', []); assert.ok(near); assert.deepEqual(near, all); });
test('on a link to one Soul, to a moment or to a place it is round the framing of all of it, as before', async () => {
  for (const link of ['/w/fixture?nearM=35#soul/s_ash', '/w/fixture?nearM=35&follow=1#soul/s_ash', '/w/fixture?nearM=35#t=1200000', '/w/fixture?nearM=35&at=10,20']) { const { near, all } = await begins(link, two); assert.ok(near); assert.deepEqual(near, all, link); }
});
test('where it is not known who is where, it is round the framing of all that is built, as before, and nothing is worked out for a view there', async () => {
  for (const awake of [null] as unknown as [number, number][][]) for (const souls of [undefined, 3]) { const { near, all, asked } = await begins('/w/fixture?nearM=35', two, souls, awake); assert.ok(near); assert.deepEqual(near, all, `${awake}`); assert.equal(asked, 0); }
});
test('whoever is awake far off, or nobody: the near ground is the heart\'s too', async () => {
  const { near: heart } = await begins('/w/fixture?nearM=35', two); for (const awake of [[[-120, 0], [131, 11]], [[2000, 0]], []] as [number, number][][]) assert.deepEqual((await begins('/w/fixture?nearM=35', two, 3, awake)).near, heart, `${awake}`);
});
test('an address with a camera of its own is built round that camera, and the page does not ask who is where', async () => {
  const { near, asked, travelling } = await begins('/w/fixture?nearM=35&at=10,1,20&eye=30,9,40', two); assert.deepEqual(near, [[10, 20], [30, 40]]); assert.deepEqual([asked, travelling], [0, 0]);
});
