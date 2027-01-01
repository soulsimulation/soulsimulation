// #12113: a world opens on the same place whether what creators placed reached the page's model before its first build
// began or not. The page's own pieces: one message of the stream goes to the creators' kinds and to the first scene.
// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/world/WorldEntityLayer.placed.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';

const g = globalThis as unknown as Record<string, unknown>;
g.location = new URL('http://offline.invalid/w/fixture'); g.innerWidth = 1280; g.innerHeight = 720;
const page = Object.assign(new EventTarget(), { __simConfig: { v2Stream: 'fixture', v2Views: false }, __simWorldSouls: 2 });
// (what is fetched later has its own long timers: they don't hold this file up)
const timer = globalThis.setTimeout; globalThis.setTimeout = ((f: () => void, ms?: number, ...a: unknown[]) => { const t = timer(f, ms, ...a as []); if (ms! >= 5000) t.unref(); return t; }) as typeof setTimeout;
// (a page is offered one first scene; here each page gets its own)
const offers = new URL('../v2-engine/source/scene-offer.ts', import.meta.url).href, ONCE = 'theOffer().resolve(make);';
registerHooks({ load(url, ctx, next) { const m = next(url, ctx); if (url !== offers) return m; const text = String(m.source); assert.ok(text.includes(ONCE)); return { ...m, source: text.replace(ONCE, '{ offer = null; theOffer().resolve(make); }') }; } });
g.window = page; await import(offers); delete g.window; // (it reads there whether the page has a stream; what listens on a page keeps out)
const { WorldEntityLayer } = await import('./WorldEntityLayer.ts'), { travels, worldArrivalPose } = await import('../camera/arrival-shot.ts');
const { CreatorKinds, entityId } = await import('../v2-engine/creator-kinds.ts'), { CarriedParts } = await import('../v2-engine/take-parts.ts'), { EdgeLog, WorldState } = await import('../v2-engine/world-state.ts');
const { wireHands } = await import('../v2-engine/picture-hands.ts'), { setFirstStep, setHandStep } = await import('../v2-engine/hand-step.ts');
const { SceneFromStream } = await import('../v2-engine/source/stream-scene.ts');
await (await import('../camera/heart-load.ts')).loadHeart(); g.window = page;

const Q = 2 ** 30, rot = [Q, 0, 0, 0] as [number, number, number, number], um = (x: number, z: number): [number, number, number] => [x * 1e6, 0, z * 1e6];
const node = (id: string, kind: string, at: [number, number, number], extra = {}) => ({ id, kind, parent: 'root' as string | null, slot: null, pos: at, rot, at: null, ...extra });
const rows = (n: number, x: number, make: (k: number, at: [number, number, number]) => object) => Array.from({ length: n }, (_, k) => make(k, um(x + (k % 4) * 16, Math.floor(k / 4) * 16)));
const HOUSE = 'souls:cottage';
/** A town the world was made with, where nobody lives, and a larger camp that creators placed since. */
const TOWN = rows(8, -400, (k, at) => node(`t.${k}`, HOUSE, at, { origin: `e_town${k}` })), CAMP = rows(12, 0, (k, at) => node(`c.${k}`, HOUSE, at));
/** Of the saved scene alone: the world has not had it for long. */
const OLD = 'e_longgone';
const GROUND = [node('root', 'souls:world', [0, 0, 0], { parent: null }), node('g', 'souls:ground', [0, 0, 0], { tiles: new Map(), farBox: undefined })];

type Order = 'the diff first' | 'the build first';
/** What the stream says besides: a part, or the whole copy again. */
type Said = { whole?: true; nodes: object[]; removed?: string[] };
/** Opens a page on that world: `order` says which came first. `messages`: what the stream says, one after another. */
async function opens(order: Order, messages: object[][], souls: [number, number][] = [], before = () => {}, saved: { during?: readonly Said[]; after?: readonly Said[] } | null = null) {
  const world = new WorldState(), kinds = new CreatorKinds(), edges = new EdgeLog(), step = wireHands(new CarriedParts(kinds), world, kinds, edges, () => []);
  const reader = new EventTarget(), from = SceneFromStream.of('fixture', world);
  from.watch(kinds.watch(world.watch(reader as never)));
  const says = ({ whole, nodes, removed = [] }: Said) => { reader.dispatchEvent(new MessageEvent('message', { data: whole ? { t: 'snapshot', s: { nodes, removed } } : { t: 'part', p: { nodes, removed } } })); };
  messages.forEach((nodes, k) => says({ whole: k ? undefined : true, nodes }));
  const layer = new WorldEntityLayer((p) => p), stop = new AbortController(), drawn: string[] = [];
  const own = layer as unknown as Record<string, unknown>, look = () => step(layer as never, 0, 0, [], false);
  Object.assign(own, { draw: (e: { id: string }) => drawn.push(e.id), terrainSteps: () => [], rebuildWater() {}, buildHorizon() {}, prefetchBuildings() {} });
  // (between the model and the build a page may wait for a file: a look at the stream and a frame fall in there, or not)
  own.farGroundOn = () => {
    if (saved) {   // a scene saved long ago, not the stream's: the layer goes on alone, and it still has a thing that has left the world since
      own.fromStream = false; const m = own.model as { entities: Map<string, Record<string, unknown>>; insert(e: unknown): void }, e = m.entities.get('e_town0')!; m.insert({ ...e, id: OLD, by: 'someone', p: [-400, 0, 90] });
      saved.during?.forEach(says);
    }
    if (order === 'the diff first') layer.applyEdge(look() as never);
    return false;
  };
  before(); let view: readonly number[] | null = null;
  layer.souls = () => souls; layer.travels = () => travels(layer); layer.opensOn = (...a) => { const v = worldArrivalPose(...a); view ??= v.target; return v; };
  try {
    await layer.start(stop.signal);
    const later = look() as { diff: { upserts: unknown[]; removes: unknown[] } }[], at = (own.model as { entities: Map<string, unknown> }).entities.size;
    layer.applyEdge(later as never); let sent: readonly unknown[] = look(); layer.applyEdge(sent as never);
    // and a minute of looks, five a second as the page asks: each thing taken away or put (again) in it, by its id
    const model = own.model as { entities: Map<string, unknown> }, had = new Set(model.entities.keys()), flips: string[] = [];
    saved?.after?.forEach(says);
    for (let k = 0; k < 300; k++) {
      const log = look(); for (const d of log.filter((x) => !sent.includes(x)) as typeof later) flips.push(...d.diff.removes as string[], ...(d.diff.upserts as { id: string }[]).map((e) => e.id));
      sent = log; layer.applyEdge(log as never);
    }
    return { view: view as readonly number[] | null, after: worldArrivalPose(layer, 1280 / 720).target, drawn, at, later, flips, had, has: new Set(model.entities.keys()), place: (id: string) => { const m = own.model as { entities: Map<string, unknown>; worldPose(e: unknown): { x: number; z: number } }, e = m.entities.get(id); return e ? m.worldPose(e) : null; } };
  } finally { stop.abort(); setHandStep(null); setFirstStep(null); }
}

const near = (v: readonly number[] | null, x: number) => !!v && Math.abs(v[0] - x) < 120;
const ORDERS: Order[] = ['the diff first', 'the build first'], world = [...GROUND, ...TOWN, ...CAMP];

test('the same facts in either order open on the same place: the camp creators built, larger than the town the world was made with', async () => {
  const [a, b] = [await opens(ORDERS[0], [world]), await opens(ORDERS[1], [world])];
  assert.ok(near(a.view, 24), `${a.view}`); assert.deepEqual(b.view, a.view); assert.deepEqual(b.after, a.after, 'and stay there'); assert.deepEqual(a.after, a.view);
});
test('nobody\'s town against a small camp somebody lives in: in either order the camp', async () => {
  const small = [...GROUND, ...TOWN, ...CAMP.slice(0, 5)], souls: [number, number][] = [[20, 10]];
  for (const order of ORDERS) { assert.ok(near((await opens(order, [small], souls)).view, 24), order); assert.ok(near((await opens(order, [small])).view, -376), `${order}, with nobody there`); }
});
test('on a slow line, where the camp comes in a message after the one with the ground, or the ground comes last', async () => {
  for (const order of ORDERS) for (const [name, said] of [['the camp later', [[...GROUND, ...TOWN], CAMP]], ['the ground last', [[GROUND[0], ...TOWN], CAMP, [GROUND[1]]]]] as const) {
    const page = await opens(order, said as unknown as object[][]); assert.ok(near(page.view, 24), `${order}, ${name}: ${page.view}`);
  }
});
test('the first build draws each of them once, after what was there, and the next look at the stream has nothing more to give', async () => {
  const page = await opens('the build first', [world]), ids = [...TOWN.map((n) => (n as { origin: string }).origin), ...CAMP.map((n) => entityId((n as { id: string }).id))];
  assert.deepEqual(page.drawn, ids); assert.deepEqual(page.later.flatMap((d) => [...d.diff.upserts, ...d.diff.removes]), []); assert.equal(page.at, ids.length);
});
test('a creator\'s kind that cannot be read ends no page: it opens on what it has', async () => {
  const page = await opens('the build first', [world], [], () => setFirstStep(() => { throw new Error('unread'); })); assert.ok(near(page.view, -376)); assert.equal(page.at, TOWN.length, 'and what creators placed comes as a diff');
});
test('#12105: a phone in a very large world has what it draws by before anybody can see the world, and wants what is near; a smaller world asks for none of it', async () => {
  const seen: unknown[] = [], was = g.location, start = WorldEntityLayer.prototype.start, town = [...GROUND, ...TOWN, ...CAMP];
  WorldEntityLayer.prototype.start = function (this: InstanceType<typeof WorldEntityLayer>, ...a) { const own = this as unknown as { model: unknown; ring: unknown }; let m = own.model; Object.defineProperty(own, 'model', { get: () => m, set: (v) => { m = v; queueMicrotask(() => seen.push(own.ring)); } }); return start.apply(this, a); };
  try {
    g.location = new URL('http://offline.invalid/w/fixture?quality=phone&phoneNear=200'); await opens('the build first', [town]); const ring = seen[0] as { size: number; isWanted(id: string): boolean }; assert.ok(ring, 'the ring is there with the model');
    assert.ok(ring.size >= 20); assert.ok(ring.isWanted('e_town0'), 'near where a phone opens, over the middle of it all'); assert.ok(!ring.isWanted(entityId('c.0')), 'not the camp beyond');
    g.location = new URL('http://offline.invalid/w/fixture?quality=phone'); await opens('the build first', [town]); assert.equal(seen[1], null, 'twenty things: none');
  } finally { WorldEntityLayer.prototype.start = start; g.location = was; }
});

// A world with a saved scene of its own (Eden): what creators placed is not in that scene, and nobody took it away.
const camp = CAMP.map((n) => entityId((n as { id: string }).id)), town = TOWN.map((n) => (n as { origin: string }).origin), placedIn = (has: Set<string>) => camp.filter((id) => has.has(id)).length;
const twice = (ids: readonly string[]) => [...new Set(ids.filter((id, k) => ids.indexOf(id) !== k))];
test('over a saved scene, what creators placed stays, whichever came first; what left the world long ago goes, once', async () => {
  for (const order of ORDERS) {
    const page = await opens(order, [world], [], undefined, {});
    assert.ok(near(page.view, 24), `${order}: it opens on the camp too, ${page.view}`);
    assert.equal(placedIn(page.has), 12, order); assert.deepEqual(town.filter((id) => !page.has.has(id)), [], order); assert.ok(!page.has.has(OLD), order); assert.deepEqual(page.flips, [], `${order}: nothing comes or goes in a minute after`);
  }
});
test('a slow line over a saved scene: the camp in a later message, before or after the scene is up', async () => {
  for (const order of ORDERS) for (const [name, messages, saved] of [['before', [[...GROUND, ...TOWN], CAMP], {}], ['while it comes', [[...GROUND, ...TOWN]], { during: [{ nodes: CAMP }] }], ['after', [[...GROUND, ...TOWN]], { after: [{ nodes: CAMP }] }]] as const) {
    const page = await opens(order, messages as unknown as object[][], [], undefined, saved as never);
    assert.equal(placedIn(page.has), 12, `${order}, ${name}`); assert.deepEqual(twice(page.flips), [], `${order}, ${name}: each comes once`); assert.ok(!page.flips.some((id) => camp.includes(id) && page.had.has(id)), `${order}, ${name}: none that stood there goes`);
  }
});
test('the stream breaks off and comes back with the whole copy: nothing comes or goes', async () => {
  for (const order of ORDERS) { const page = await opens(order, [world], [], undefined, { after: [{ whole: true, nodes: world }] }); assert.equal(placedIn(page.has), 12, order); assert.deepEqual(page.flips, [], order); }
});
test('a creator places one, takes one away, and takes one away and puts it back, while the scene is still coming', async () => {
  const more = node('c.99', HOUSE, um(8, 60)), [first, second] = CAMP as { id: string }[];
  for (const order of ORDERS) for (const when of ['during', 'after'] as const) {
    const page = await opens(order, [world], [], undefined, { [when]: [{ nodes: [more], removed: [first.id, second.id] }, { nodes: [second] }] });
    assert.ok(page.has.has(entityId('c.99')), `${order}, ${when}: the new one`); assert.ok(!page.has.has(entityId(first.id)), `${order}, ${when}: the one taken away`); assert.ok(page.has.has(entityId(second.id)), `${order}, ${when}: the one put back`);
    assert.equal(placedIn(page.has), 11, `${order}, ${when}`); assert.deepEqual(twice(page.flips), [], `${order}, ${when}: no more than once`);
  }
});
test('#12270: a house of the world\'s own, taken away while the page loads and put back, there or elsewhere, is drawn again; one taken away for good is not in the first picture', async () => {
  const [house] = TOWN as { id: string; origin: string }[], away: Said = { nodes: [], removed: [house.id] };
  for (const order of ORDERS) for (const [where, x] of [['where it was', -400], ['elsewhere', -380]] as const) {
    const back: Said = { nodes: [{ ...house, pos: um(x, 0) }] };
    for (const [name, saved] of [['both while it loads', { during: [away, back] }], ['back once it is up', { during: [away], after: [back] }], ['both once it is up', { after: [away, back] }]] as const) {
      const page = await opens(order, [world], [], undefined, saved), at = page.place(house.origin);
      assert.ok(at && Math.abs(at.x - x) < .01, `${order}, ${name}, ${where}: ${at?.x}`); assert.deepEqual(twice(page.flips), [], `${order}, ${name}, ${where}: no more than once`);
    }
  }
  for (const order of ORDERS) { const page = await opens(order, [world], [], undefined, { during: [away] }); assert.ok(!page.has.has(house.origin), order); assert.ok(!page.drawn.includes(house.origin), `${order}: nor drawn first`); }
});
