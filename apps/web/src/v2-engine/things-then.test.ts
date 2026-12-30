// Looking back, the world's things as they were (things-then.ts): what differs, its pictures, and when they show.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { WorldModel } from '@souls/world-compiler';
import { CreatorKinds, entityId } from './creator-kinds.ts';
import { groundTime } from './ground-time.ts';
import { nodeRec } from './history-nodes.ts';
import { setKindEntries } from './kind-entries.ts';
import type { NodeRec } from './source/source.ts';
import { CarriedParts } from './take-parts.ts';
import { setKindFields } from './world-state.ts';
import { changesIn, fieldsSet, picturesOf, slowestKind, ThingsPast, thingsThen, type PastWindow, type Picture, type ThenHost } from './things-then.ts';

const Q = 2 ** 30, bytes = (v: unknown) => new TextEncoder().encode(JSON.stringify(v));
const node = (id: string, kind: string, pos: number[] = [0, 0, 0], extra = {}) => ({ id, kind, parent: 'root', pos: pos.map((v) => v * 1e6), rot: [Q, 0, 0, 0], slot: null, ...extra }) as unknown as NodeRec;
const root = node('root', 'souls:world', [0, 0, 0], { parent: null });
const world = (...nodes: NodeRec[]) => new Map([root, ...nodes].map((n) => [n.id, n]));
const all = <T>(g: Generator<void, T>): T => { for (;;) { const r = g.next(); if (r.done) return r.value; } };
const said = (then: Map<string, NodeRec>, now: Map<string, NodeRec>) => Object.fromEntries([...all(thingsThen(then, now))].map(([id, t]) => [id, [t.pose?.p.map((v) => +v.toFixed(3)) ?? null, t.same]]));

test('what was placed, taken away or moved since differs; what stands where it stood does not', () => {
  const then = world(node('a.1', 'x:bench', [1, 0, 1]), node('a.2', 'x:tree', [2, 0, 2]), node('a.3', 'x:bench', [3, 0, 3]), node('a.4', 'x:bench', [4, 0, 4], { origin: 'e_abcd1234' }));
  const now = world(node('a.1', 'x:bench', [9, 0, 1]), node('a.3', 'x:bench', [3, 0, 3]), node('a.4', 'x:bench', [4, 0, 9], { origin: 'e_abcd1234' }), node('a.5', 'x:house', [5, 0, 5]));
  assert.deepEqual(said(then, now), { [entityId('a.1')]: [[1, 0, 1], true], [entityId('a.2')]: [[2, 0, 2], false], e_abcd1234: [[4, 0, 4], true], [entityId('a.5')]: [null, false] });
});

test('what stands on a moved thing moved with it; frames, bodies, things on a course and what is in a hand both times are not told', () => {
  const on = (z: number) => [node('t', 'x:table', [0, 0, z]), node('cup', 'x:cup', [0, 1, 0], { parent: 't' }), node('room', 'x:room', [0, 0, z]), node('b', 'x:body', [0, 0, z], { soul: 's' }), node('held', 'x:cup', [0, 0, z], { parent: 'b' }), node('boat', 'x:boat', [0, 0, z], { course: new Uint8Array(1) })];
  assert.deepEqual(said(world(...on(1)), world(...on(2))), { [entityId('t')]: [[0, 0, 1], true], [entityId('cup')]: [[0, 1, 1], true] });
  // set down since: it was in a hand then, so today's is hidden
  assert.deepEqual(said(world(node('b', 'x:body', [0, 0, 0], { soul: 's' }), node('c', 'x:cup', [0, 0, 0], { parent: 'b' })), world(node('b', 'x:body', [0, 0, 0], { soul: 's' }), node('c', 'x:cup', [4, 0, 0])))[entityId('c')], [null, true]);
});

test('a thing the world itself moves is drawn where it goes, not here; one that stood then or stands today is told', () => {
  const at = (x: number, roam = {}) => world(node('c', 'x:cart', [x, 0, 0], roam)), goes = { roam: { walk: new Uint8Array(1) } };
  assert.deepEqual(said(at(1, goes), at(2, goes)), {});
  // it stands today, and went about then: today's picture is hidden; the other way about it shows where it stood
  assert.deepEqual(said(at(1, goes), at(2))[entityId('c')], [null, false]);
  assert.deepEqual(said(at(1), at(2, goes))[entityId('c')], [[1, 0, 0], false], 'with a picture of then: today it has none here');
  // its home is where it was: it differs all the same
  assert.deepEqual(said(at(1, goes), at(1))[entityId('c')], [null, false]);
  assert.deepEqual(said(at(1), at(1, goes))[entityId('c')], [[1, 0, 0], false]);
});

test('a thing on its way then is the takes\' where today has its picture; gone or made another since it is told, and so is one that is on its way today only', () => {
  const car = (x: number, more = {}) => world(node('c', 'x:car', [x, 0, 0], more)), goes = { course: new Uint8Array(1), turns: true }, id = entityId('c');
  assert.deepEqual([said(car(1, goes), car(2)), said(car(1, goes), car(2, goes)), said(car(1, goes), car(1))], [{}, {}, {}], 'the takes move today\'s');
  assert.deepEqual(said(car(1, goes), world()), { [id]: [[1, 0, 0], false] }, 'gone since');
  assert.deepEqual(said(car(1, goes), world(node('c', 'x:cart', [2, 0, 0])))[id], [[1, 0, 0], false], 'another thing since');
  assert.deepEqual(said(car(1), car(2, goes)), { [id]: [[1, 0, 0], true] }, 'it stood then, and is on its way today');
  assert.deepEqual([said(world(), car(2)), said(world(), car(2, goes))], [{ [id]: [null, false] }, { [id]: [null, false] }], 'it was not there yet');
});

test('#11015: what stood in a thing on its way then goes with it: the takes\' where today has its picture, told where it has none', () => {
  const goes = { course: new Uint8Array(1), turns: true }, id = entityId('loaf'), bike = (x: number, more = {}) => node('c', 'x:bicycle', [x, 0, 0], more), loaf = (parent: string, x = 0) => node('loaf', 'x:loaf', [x, 0, 0], { parent });
  assert.deepEqual(said(world(bike(1, goes), loaf('c')), world(bike(2), loaf('c'))), {}, 'still in it');
  assert.deepEqual(said(world(bike(1, goes), loaf('c')), world(bike(2), loaf('root', 9))), {}, 'taken out since');
  assert.deepEqual(said(world(bike(1, goes), loaf('c')), world(bike(2))), { [id]: [[1, 0, 0], false] }, 'eaten since');
  assert.deepEqual(said(world(bike(1), loaf('c')), world(bike(2), loaf('c')))[id], [[1, 0, 0], true], 'in one that stood still then');
});

test('#11015: a lamp in a boat, lit then and out today, is told lit, on the boat\'s way; one that was as it is stays the takes\'', () => {
  const boat = node('c', 'x:boat', [1, 0, 0], { course: new Uint8Array(1) }), lamp = (on: number, parent = 'c') => node('l', 'x:lamp', [0, 1, 0], { parent, fields: { 40: on } });
  const told = (then: number, now: number, parent = 'c') => [...all(thingsThen(world(boat, lamp(then)), world(boat, lamp(now, parent)), () => ({ id: 'l' }) as never, (n) => ({ on: !!n.fields?.[40] }) as never))].map(([id, t]) => [id, t.state, t.way, t.same]);
  assert.deepEqual(told(1, 0), [[entityId('l'), { on: true }, true, false]]);
  assert.deepEqual(told(1, 0, 'root'), [[entityId('l'), { on: true }, true, false]], 'taken out since, too');
  assert.deepEqual([told(1, 1), told(1, 1, 'root')], [[], []]);
});

const KIT = { format: 'souls-entry/1', kind: 'x:bath', owner: 'thing', geometry: { bounds_mm: [600, 900, 600], parts: [{ kind: 'cyl', at: [0, 400, 0], r: 80, h: 800, tint: 'stone' }], palette: { stone: '#9a9488' } } };
test('a thing that is gone today is drawn by its kind, a thing of the world\'s own as its first scene has it', () => {
  const kind = node('k', 'souls:kind', [0, 0, 0], { defines: 'x:bath@aa', entry: bytes(KIT) }), then = world(node('a.1', 'x:bath@aa', [2, 0, -1]), node('a.2', 'eden:bench', [3, 0, 0], { origin: 'e_abcd1234' })), now = world(kind);
  const model = new WorldModel({ constants: { ground: 'land' }, seed: 'then' }), p = picturesOf(new Set(['a.1', 'a.2']), then, now, model as never);
  const made = p.get(entityId('a.1'))!, own = p.get('e_abcd1234')!;
  assert.deepEqual([made.e.p, made.defs.length, made.defs[0].ref === made.e.def], [[2, 0, -1], 1, true]);
  assert.deepEqual([own.e.p, own.defs[0].ref === own.e.def], [[3, 0, 0], true]);
});

test('#11865: a thing that is gone is drawn also when no thing of its kind is left today: a part by its own entry, another by the build\'s look of it', () => {
  const entry = (kind: string, part: boolean) => bytes({ format: 'souls-entry/1', kind, owner: 'thing', geometry: { bounds_mm: [100, 2000, 100] }, ...(part ? { points: { grip: { role: 'grip', at_mm: [0, 300, 0] } }, loose: { mass_g: 9000 } } : {}), looks: { shape: { shapes: [{ kind: 'box', at: [0, 1000, 0], size: [100, 2000, 100], tint: 'wood' }], palette: { wood: '#9a6044' } } } });
  const then = world(node('p.1', 'x:upstand@aa', [2, 0, -1]), node('p.2', 'x:wigwag@bb', [3, 0, 0])), now = world(node('a.9', 'x:house', [5, 0, 5]));
  const parts = new CarriedParts({ apply: () => assert.fail('today\'s page is told nothing') }, new Map([['x:upstand', entry('x:upstand', true)], ['x:wigwag', entry('x:wigwag', false)]])).fork();
  const model = new WorldModel({ constants: { ground: 'land' }, seed: 'then' }), of = (shape?: (kind: string) => unknown) => picturesOf(new Set(['p.1', 'p.2']), then, now, model as never, undefined, shape);
  assert.deepEqual([...of().values()].filter((p) => p.defs.length).length, 0, 'nobody says what they looked like');
  const drawn = of((kind) => parts.shapeOf(kind)), post = drawn.get(entityId('p.1'))!, stool = drawn.get(entityId('p.2'))!;
  assert.deepEqual([post.e.p, post.defs[0]?.ref === post.e.def, stool.e.p, stool.defs[0]?.ref === stool.e.def], [[2, 0, -1], true, [3, 0, 0], true]);
  // the world's own record of a kind of the build is its name alone, with nothing in it
  const named = [then, now].map((w) => new Map([...w, ...['x:upstand@aa', 'x:wigwag@bb'].map((k, i) => [`k.${i}`, { ...node(`k.${i}`, 'souls:kind', [0, 0, 0]), parent: null, defines: k, entry: new Uint8Array(0) }] as const)])), again = picturesOf(new Set(['p.1', 'p.2']), named[0] as never, named[1] as never, model as never, undefined, (kind) => parts.shapeOf(kind));
  assert.deepEqual([again.get(entityId('p.1'))?.defs.length, again.get(entityId('p.2'))?.defs.length], [1, 1], 'a name alone says nothing of its looks');
  // and so on the page: both stand where they stood
  const from = { changes: [], parts: { recorded: { *nodesAt() { yield* then.values(); }, hasSamples: () => false }, shapeOf: (kind: string) => parts.shapeOf(kind) } } as unknown as PastWindow, asked: Picture[] = [];
  const host: ThenHost = { worldNow: () => model as never, draws: () => false, near: () => true, pictureThen: (p) => { asked.push(p); return { object: { userData: {} } as never, dispose: () => {} }; } };
  const out = new ThingsPast(() => now).at(1e6, host, from, {}, {}, () => 0);
  assert.deepEqual([out[`${entityId('p.1')}@then`]?.pose!.p, out[`${entityId('p.2')}@then`]?.pose!.p, asked.length], [[2, 0, -1], [3, 0, 0], 2]);
});

/** A window with the bath there until 5 s, when it was moved; today it is gone and a house stands. */
function page() {
  const bath = node('a.1', 'x:bath@aa', [1, 0, 0]), after = node('a.1', 'x:bath@aa', [7, 0, 0]);
  const now = world(node('k', 'souls:kind', [0, 0, 0], { defines: 'x:bath@aa', entry: bytes(KIT) }), node('a.9', 'x:house', [5, 0, 5]));
  const from = { changes: [5e6], parts: { recorded: { *nodesAt(us: number) { yield root; yield us < 5e6 ? bath : after; }, hasSamples: () => false } } } as unknown as PastWindow;
  const made: { gone: number }[] = [], today = new Set([entityId('a.9')]);
  const model = new WorldModel({ constants: { ground: 'land' }, seed: 'then' }), host: ThenHost = { worldNow: () => model as never, draws: (id) => today.has(id), near: () => true,
    pictureThen: (_: Picture) => { const m = { gone: 0 }; made.push(m); return { object: { userData: {} } as never, dispose: () => { m.gone++; } }; } };
  return { past: new ThingsPast(() => now), from, host, made, now, today };
}
const BATH = `${entityId('a.1')}@then`, HOUSE = entityId('a.9');

test('today\'s house goes in the frame the old bath comes, not before its picture is made; the pictures go with the past', () => {
  const { past, from, host, made } = page(); let ms = 0;
  const slow = () => (ms += 10); // each look at the clock is past the frame's share
  assert.deepEqual(past.at(1e6, host, from, {}, {}, slow), {}, 'nothing changes while a picture is missing');
  ms = 0; const out = past.at(1e6, host, from, {}, {}, () => 0);
  assert.deepEqual([out[HOUSE].pose, out[BATH].pose!.p, made.length], [null, [1, 0, 0], 1]);
  // to and fro over its move: the one picture, stood elsewhere
  assert.deepEqual([past.at(6e6, host, from, {}, {}, () => 0)[BATH].pose!.p, past.at(2e6, host, from, {}, {}, () => 0)[BATH].pose!.p, made.length], [[7, 0, 0], [1, 0, 0], 1]);
  assert.equal(past.at(3e6, host, null)[BATH].made !== undefined, true, 'while the next window is read, what is drawn stays');
  assert.deepEqual([past.at(null, host, null), made[0].gone], [{}, 1]);
});

test('a thing that was driven and is gone today is made once and goes its way, turned as it goes; back in the present it is gone', () => {
  const { from, host, made } = page(), yard = node('yard', 'souls:place', [100, 0, 0]), car = node('v.1', 'x:bath@aa', [1, 0, 0], { parent: 'yard', course: new Uint8Array(1), turns: true });
  const now = world(node('k', 'souls:kind', [0, 0, 0], { defines: 'x:bath@aa', entry: bytes(KIT) })), past = new ThingsPast(() => now), id = `${entityId('v.1')}@then`;
  const drive = { ...from, changes: [], parts: { recorded: { *nodesAt() { yield root; yield yard; yield car; }, hasSamples: () => false } }, way: (n: string, us: number) => (n === 'v.1' ? { p: [1e6, 0, us], yaw: us > 2e6 ? Math.PI / 2 : 0 } : null) } as unknown as PastWindow;
  const at = (us: number) => { const { p, q } = past.at(us, host, drive, {}, {}, () => 0)[id].pose!; return [...p, ...q].map((v) => +v.toFixed(3)); };
  assert.deepEqual([at(1e6), at(3e6), made.length], [[101, 0, 1, 1, 0, 0, 0], [101, 0, 3, .707, 0, .707, 0], 1]);
  assert.deepEqual([past.at(null, host, null), made[0].gone], [{}, 1]);
});

test('#11015: what stood in a driven thing and is gone today goes its way with it', () => {
  const { from, host } = page(), bike = node('v.1', 'x:bicycle', [1, 0, 0], { course: new Uint8Array(1), turns: true }), loaf = node('v.2', 'x:bath@aa', [0, 1, 0.5], { parent: 'v.1' });
  const now = world(node('k', 'souls:kind', [0, 0, 0], { defines: 'x:bath@aa', entry: bytes(KIT) }), bike), past = new ThingsPast(() => now), id = `${entityId('v.2')}@then`;
  const drive = { ...from, changes: [], parts: { recorded: { *nodesAt() { yield root; yield bike; yield loaf; }, hasSamples: () => false } }, way: (n: string, us: number) => (n === 'v.1' ? { p: [1e6, 0, us], yaw: us > 2e6 ? Math.PI / 2 : 0 } : null) } as unknown as PastWindow;
  const at = (us: number) => past.at(us, host, drive, {}, {}, () => 0)[id].pose!.p.map((v) => +v.toFixed(3));
  assert.deepEqual([at(1e6), at(3e6)], [[1, 1, 1.5], [1.5, 1, 3]], 'half a metre before the middle, also once it has turned');
});

test('a large world is worked out over frames, once; a jump to another window begins again', () => {
  const { host } = page(), many = world(...Array.from({ length: 9000 }, (_, i) => node(`m.${i}`, 'x:bench', [i, 0, 0]))), now = new Map([...many, ['m.x', node('m.x', 'x:house', [1, 0, 1])]]);
  let ms = 0, frames = 0, read = 0;
  const from = { changes: [], parts: { recorded: { *nodesAt() { for (const n of many.values()) { read++; yield n; } }, hasSamples: () => false } } } as unknown as PastWindow, past = new ThingsPast(() => now), clock = () => (ms += 1);
  while (!past.at(1, host, from, {}, {}, clock)[entityId('m.x')] && frames < 200) frames++;
  assert.ok(frames > 5 && frames < 60, `${frames} frames`);
  assert.equal(read, 9001, 'read once');
  // half way through one, the slider goes to another window: that one is shown, of the first no more is read
  const again = new ThingsPast(() => now), other = page().from; read = 0;
  again.at(1, host, from, {}, {}, clock); const had = read; for (let i = 0; i < 200; i++) again.at(1e6, host, other, {}, {}, clock);
  assert.deepEqual([read, had < 9001, again.at(1e6, host, other, {}, {}, clock)[entityId('m.5')]?.pose], [had, true, null], 'none of the benches stood at the moment asked for last');
});

test('what a hand\'s record says of a thing stands over this; a load is where its hands have it; far things are not made', () => {
  const { past, from, host, made } = page(), id = entityId('a.1');
  const held = { [id]: { pose: null } };
  assert.deepEqual(Object.keys(past.at(1e6, host, from, held, {}, () => 0)).sort(), [HOUSE, id].sort());
  assert.deepEqual(past.at(1e6, host, from, {}, { [id]: { p: [3, 1, 3], q: [1, 0, 0, 0] } }, () => 0)[BATH].pose!.p, [3, 1, 3]);
  const far = page(); (far.host as { near: unknown }).near = () => false;
  assert.deepEqual([far.past.at(1e6, far.host, far.from, {}, {}, () => 0)[BATH], far.made.length, made.length], [undefined, 0, 1]);
});

test('a bundle\'s changes are those of things, not of bodies', () => {
  const t = (at: number, nodes: NodeRec[], removed: string[] = []) => ({ at, nodes, removed, samples: [] });
  assert.deepEqual(changesIn({ timeline: { from: 0, transitions: [t(1, [node('b', 'x:body', [0, 0, 0], { soul: 's' })]), t(2, [node('c', 'x:cup')]), t(3, [], ['c'])] } } as never), [2, 3]);
});

/** A record as either reader has it from the wire: a road of the world's own, laid along a line, 3 m wide, and at a scale. */
const raw = (fields: [number, unknown][]) => new Map<number, unknown>([[1, [new Uint8Array(16), 9]], [2, 'eden:road@1'], [3, [new Uint8Array(16), 1]], [6, new Map<number, unknown>([[1, new TextEncoder().encode('e_road0001')], ...fields])]]);
test('a road that was not touched is the same thing then: the history reads a record\'s shape as the stream does', () => {
  const line: [number, unknown][] = [[16, [[0, 0], [9_000, 0]]], [17, 3_000], [23, 1_500_000]], a = nodeRec(raw(line)), wider = nodeRec(raw([line[0], [17, 5_000], line[2]]));
  assert.deepEqual([a.line, a.lineWidth, a.scale], [[[0, 0], [9_000, 0]], 3_000, 1_500_000]);
  const up = node(a.parent!, 'eden:ground', [0, 0, 0], { parent: 'root' });
  assert.deepEqual(said(world(up, a), world(up, { ...a })), {}); assert.deepEqual(said(world(up, a), world(up, wider)).e_road0001?.[1], false);
});

test('the waters are those of then: a pond dug since is not there, one raised since stands at its old level, and in the present they are today\'s', () => {
  const ring = [[0, 0], [8_000, 0], [8_000, 8_000]], ground = node('g', 'eden:ground'), pond = (id: string, waterLevel: number) => node(id, 'eden:place', [0, 0, 0], { parent: 'g', outline: ring, waterLevel }), line = { parent: 'g', line: [[0, 0], [9_000, 0]], lineWidth: 3_000, waterLevel: 0 };
  const river = [node('r', 'eden:river', [0, 0, 0], { origin: 'e_river1', ...line }), node('rw', 'eden:place', [0, 0, 0], { origin: 'e_river1.water', ...line })];
  const { host } = page(), then = [root, ground, pond('p1', -300), ...river], now = world(ground, pond('p1', 200), pond('p2', 0));
  const from = { changes: [], parts: { recorded: { *nodesAt() { yield* then; }, hasSamples: () => false } } } as unknown as PastWindow, past = new ThingsPast(() => now);
  past.at(1, host, from, {}, {}, () => 0); assert.deepEqual(groundTime.watersThen?.map((w) => [w.id, w.level]), [[entityId('p1'), -.3]], 'the river draws its own');
  past.at(null, host, null); assert.equal(groundTime.watersThen, null);
});

/** The world's own door, lamp and bowl as the layer has them, and the page's reader of kinds. */
function house() {
  const defs: Record<string, unknown> = { door: { ref: 'door', state: { open: { type: 'bool' } } }, lamp_post: { ref: 'lamp_post', state: { on: { type: 'bool' } } }, bowl: { ref: 'bowl', state: { servings: { type: 'int' } } } };
  const kinds = new CreatorKinds(), table = { 'eden:door': { open: [6, 'bool'] }, 'eden:lamp_post': { on: [28, 'bool', 1] }, 'eden:bowl': { servings: [30, 'int', 0], maker: [31, 'int'] } };
  setKindFields(table as never);
  const entity = (id: string, def: string, state: Record<string, unknown>) => ({ id, def, in: { parent: 'world' }, p: [1, 0, 1], state }) as never;
  const own = (id: string, kind: string, fields?: Record<number, unknown>, extra = {}) => node(id, `eden:${kind}@1`, [1, 0, 1], { origin: `e_${id.replace('.', '').padEnd(8, '0')}`, ...(fields ? { fields } : {}), ...extra });
  const eid = (id: string) => `e_${id.replace('.', '').padEnd(8, '0')}`;
  const entities = new Map<string, never>([[eid('d.1'), entity(eid('d.1'), 'door', { open: false })], [eid('l.1'), entity(eid('l.1'), 'lamp_post', { on: false })], [eid('b.1'), entity(eid('b.1'), 'bowl', { servings: 0 })]]);
  const made: { e: { id: string; state?: Record<string, unknown> }; gone: number }[] = [], lacks = new Set<string>();
  const host: ThenHost = { worldNow: () => ({ entities, defs: { has: () => true }, resolvedDef: (ref: string) => defs[ref] }) as never, draws: () => true, near: () => true,
    pictureThen: ({ e }) => { if (lacks.has(e.id)) return null; const m = { e: e as never, gone: 0 }; made.push(m); return { object: { userData: {} } as never, dispose: () => { m.gone++; } }; } };
  const seen = (then: NodeRec[], now: NodeRec[]) => {
    const from = { changes: [], parts: { recorded: { *nodesAt() { yield root; yield* then; }, hasSamples: () => false } } } as unknown as PastWindow, past = new ThingsPast(() => world(...now), () => kinds);
    return { past, from, out: past.at(1, host, from, {}, {}, () => 0) };
  };
  return { kinds, host, own, eid, made, lacks, seen };
}

test('a door that stood open, a lamp that was lit and a bowl that was full are drawn so, on the spot, and today\'s again in the present', () => {
  const { own, eid, made, seen, host } = house();
  // the lamp was never touched before it was put out: its record then says nothing, its kind that it burns
  const { past, out } = seen([own('d.1', 'door', { 6: 1 }), own('l.1', 'lamp_post'), own('b.1', 'bowl', { 30: 4 })], [own('d.1', 'door', { 6: 0 }), own('l.1', 'lamp_post', { 28: 0 }), own('b.1', 'bowl', { 30: 0 })]);
  assert.deepEqual(made.map((m) => [m.e.id, m.e.state]), [[eid('d.1'), { open: true, tint: '' }], [eid('l.1'), { on: true, tint: '' }], [eid('b.1'), { servings: 4, tint: '' }]]);
  for (const id of ['d.1', 'l.1', 'b.1'].map(eid)) assert.deepEqual([out[id].pose, out[`${id}@then`].pose!.p, out[`${id}@then`].inPlaceOf, out[`${id}@then`].e!.id], [null, [1, 0, 1], id, id]);
  assert.deepEqual([past.was(eid('l.1')), past.was('e_other')], [{ on: true, tint: '' }, undefined], 'what a sound asks for');
  assert.deepEqual(past.at(null, host, null), {}); assert.deepEqual(made.map((m) => m.gone), [1, 1, 1]);
  assert.equal(past.was(eid('l.1')), undefined);
});

test('what a picture does not show is no difference; a thing with no picture of then stays as it is; a painted thing has its paint of then', () => {
  const { own, eid, made, lacks, seen } = house();
  assert.deepEqual(seen([own('b.1', 'bowl', { 30: 2, 31: 7, 99: 1 })], [own('b.1', 'bowl', { 30: 2, 31: 8, 99: 2 })]).out, {}, 'its maker, and a field no look reads');
  lacks.add(eid('d.1'));
  assert.deepEqual(seen([own('d.1', 'door', { 6: 1 })], [own('d.1', 'door', { 6: 0 })]).out, {});
  const paint = seen([own('b.1', 'bowl', undefined, { tint: [['tint:whole', 0xff0000]] })], [own('b.1', 'bowl')]);
  assert.deepEqual([made.at(-1)!.e.state!.tint, Object.keys(paint.out).length], ['#ff0000', 2]);
});

test('a field today\'s record does not hold is not told of then: it may be one that is no longer everyone\'s', () => {
  const { own, made, seen } = house();
  assert.deepEqual([seen([own('b.1', 'bowl', { 30: 4 })], [own('b.1', 'bowl')]).out, made.length], [{}, 0]);
});

test('a thing put down since was not there; one only moved since was as it is', () => {
  const { own, eid, seen } = house(), lamp = own('l.1', 'lamp_post', { 28: 1 });
  const { past } = seen([{ ...lamp, pos: [5e6, 0, 5e6] } as NodeRec], [lamp, own('d.1', 'door', { 6: 1 })]);
  assert.deepEqual([past.was(eid('d.1')), past.was(eid('l.1'))], [null, undefined]);
});

test('a thing moved and switched since stands where it stood, lit; one gone since is made in its state of then', () => {
  const { own, eid, made, seen } = house(), lamp = own('l.1', 'lamp_post', { 28: 1 });
  const { out } = seen([{ ...lamp, pos: [5e6, 0, 5e6] } as NodeRec], [own('l.1', 'lamp_post', { 28: 0 })]);
  assert.deepEqual([out[`${eid('l.1')}@then`].pose!.p, out[`${eid('l.1')}@then`].inPlaceOf, made[0].e.state!.on, (made[0].e as unknown as { p: number[] }).p], [[5, 0, 5], undefined, true, [5, 0, 5]]);
  const p = picturesOf(new Set(['g.1']), world(own('g.1', 'bench', { 6: 1 })), world(), { entities: new Map(), defs: { has: () => false }, resolvedDef: () => undefined } as never, () => ({ open: true }));
  assert.deepEqual(p.get(eid('g.1'))!.e.state, { open: true });
});

test('a creator\'s thing is drawn by the revision of its kind it was made from, in its state of then', () => {
  const entry = (n: number) => bytes({ format: 'souls-entry/1', kind: 'x:jar', owner: 'thing', geometry: { bounds_mm: [100, 200, 100] }, looks: { shape: { shapes: [{ kind: 'cyl', at: [0, 100, 0], r: 50, h: 200, tint: 'clay' }, { kind: 'cyl', at: [0, 200, 0], r: 40, h: 10, tint: 'clay', when: '@full' }], palette: { clay: '#9a6044' } } }, state: { full: { n, type: 'bool', default: false } } });
  const defined = [node('k1', 'souls:kind', [0, 0, 0], { defines: 'x:jar@aa', entry: entry(40) }), node('k2', 'souls:kind', [0, 0, 0], { defines: 'x:jar@bb', entry: entry(41) })];
  const kinds = new CreatorKinds(), jar = (fields: Record<number, unknown>) => node('j.1', 'x:jar@aa', [1, 0, 0], { fields });
  const now = world(...defined, jar({ 40: 0, 41: 0 })), layer = { seq: 1, model: { entities: new Map<string, unknown>(), defs: new Map() } }; kinds.apply([...now.values()] as never, []);
  const sent = kinds.next(layer as never, 0)!, e = (sent.diff.upserts as { id: string; state: unknown }[]).find((u) => u.id === entityId('j.1'))!;
  const differs = [...all(thingsThen(world(...defined, jar({ 40: 1, 41: 0 })), now, () => e as never, (n, x) => kinds.stateOf(n as never, x, () => undefined))).values()];
  assert.deepEqual(differs.map((d) => [d.node, d.state, d.still]), [['j.1', { full: true, tint: '' }, true]]);
  assert.deepEqual([...all(thingsThen(world(...defined, jar({ 40: 0, 41: 1 })), now, () => e as never, (n, x) => kinds.stateOf(n as never, x, () => undefined))).keys()], [], 'the newer revision\'s field says nothing of it');
});

test('a thing gone or made another since: only what is drawn of its state makes a picture, and only fields today\'s record has are told', () => {
  const { host, made, own, eid } = house(), asked: Record<string, unknown>[] = [];
  const kinds = { stateOf: (n: { fields?: Record<number, unknown> }) => { asked.push(n.fields ?? {}); return { full: !!n.fields?.[40] }; } };
  const run = (then: (us: number) => NodeRec[], now: NodeRec[], until: number) => {
    const from = { changes: Array.from({ length: until }, (_, i) => i + 1), parts: { recorded: { *nodesAt(us: number) { yield root; yield* then(us); }, hasSamples: () => false } } } as unknown as PastWindow, past = new ThingsPast(() => world(...now), () => kinds as never);
    let ms = 0; for (let us = 1; us <= until; us++) for (let f = 0; f < 4; f++) past.at(us, host, from, {}, {}, () => (ms += 1));
    return past;
  };
  run((us) => [own('g.1', 'bench', { 99: us })], [], 50); assert.equal(made.length, 1, 'fifty changes of a counter: one picture');
  run((us) => [own('g.2', 'bench', { 40: us % 2 })], [], 50); assert.equal(made.length, 3, 'two states to and fro: two pictures');
  asked.length = 0; run(() => [own('g.3', 'bench', { 40: 1, 41: 5 }, { scale: 2000 })], [own('g.3', 'bench', { 41: 6 })], 1);
  assert.ok(asked.length && asked.every((f) => !('40' in f)), 'made another since: what today does not say is not said of then'); void eid;
});

test('jumps left early keep no more pictures than a look back does', () => {
  const { own, eid, host } = house(), N = 500, now = world(...Array.from({ length: N }, (_, i) => own(`t.${i + 1000}`, 'bowl', { 30: 0 })));
  const entities = new Map(Array.from({ length: N }, (_, i) => { const id = eid(`t.${i + 1000}`); return [id, { id, def: 'bowl', in: { parent: 'world' }, p: [i, 0, 0] }] as const; }));
  let ms = 0, live = 0, peak = 0; const clock = () => ms;
  const h = { ...host, worldNow: () => ({ entities, defs: { has: () => true }, resolvedDef: () => ({}) }), pictureThen: () => { ms += 2; peak = Math.max(peak, ++live); return { object: { userData: {} }, dispose: () => { live--; } }; } } as unknown as ThenHost;
  const past = new ThingsPast(() => now, () => ({ stateOf: (n: { fields?: Record<number, number> }) => ({ servings: n.fields?.[30] ?? 0 }) }) as never);
  const at = (k: number) => ({ changes: [], parts: { recorded: { *nodesAt() { yield root; for (let i = 0; i < N; i++) yield own(`t.${i + 1000}`, 'bowl', { 30: k }); }, hasSamples: () => false } } }) as unknown as PastWindow;
  for (let k = 1; k <= 20; k++) { const w = at(k); for (let f = 0; f < 60; f++) { past.at(1, h, w, {}, {}, clock); ms += 10; } }
  assert.ok(peak <= N + 10, `at most the moment being made: ${peak}`); past.at(null, h, null, {}, {}, clock); assert.equal(live, 0, 'back in the present: none');
});

test('a thing of a creator’s own kind that had a size of its own is, in the past, as its definition makes it and that much larger', () => {
  const kind = 'mine:lantern@1220ab', entry = bytes({ format: 'souls-entry/1', kind: 'mine:lantern', geometry: { bounds_mm: [600, 1500, 600], parts: [{ kind: 'cyl', at: [0, 750, 0], r: 300, h: 1500, tint: 'stone' }], palette: { stone: '#27ae60' } } });
  const then = world(node('k', 'souls:kind', [0, 0, 0], { defines: kind, entry }), node('l', kind, [3, 0, 0], { origin: 'e_abcd1234', scale: 1_500_000 })), now = world(node('k', 'souls:kind', [0, 0, 0], { defines: kind, entry }));
  const model = new WorldModel({ constants: { ground: 'land' }, seed: 'then' }), p = picturesOf(new Set(['l']), then, now, model as never).get('e_abcd1234')!;
  assert.match(p.e.def, /^v2-mine-lantern-/); assert.ok(p.defs.some((d) => d.ref === p.e.def)); assert.equal(p.e.s, 1.5);
});

/** A gate that takes 4 s to rise, looked back on; field 40 is one its picture does not show. */
function gateHouse() {
  const { host, own, eid } = house(), def = { ref: 'gate', state: { open: { type: 'bool' } }, make: { kind: 'gen', args: { looks_table: [{ part: 'bars', field: 'open', do: 'slide', axis: 'y', at: { true: 3000, false: 0 }, over_us: 4e6 }] } } };
  const id = eid('p.1'), entities = new Map([[id, { id, def: 'gate', in: { parent: 'world' }, p: [1, 0, 1], state: { open: true } }]]), made: Picture[] = [], placed: number[] = [];
  const h = { ...host, worldNow: () => ({ entities, defs: { has: () => true }, resolvedDef: () => def }), pictureThen: (p: Picture) => { made.push(p); return { object: { userData: {} }, dispose() {}, at: (us: number) => placed.push(us) }; } } as unknown as ThenHost;
  const rec = (open: number, count = 0) => own('p.1', 'gate', { 6: open, 40: count }), kinds = { stateOf: (n: { fields?: Record<number, number> }) => ({ open: !!n.fields?.[6] }) };
  const window = (steps: [number, NodeRec][]) => {
    const at = (us: number) => [...steps].reverse().find(([t]) => t <= us)![1], bundle = { start: 0, nodes: [steps[0][1]], timeline: { from: 0, transitions: steps.slice(1).map(([t, n]) => ({ at: t, nodes: [n], removed: [], samples: [] })) } } as never;
    return { changes: changesIn(bundle), sets: fieldsSet(bundle, new Map(), false), parts: { recorded: { *nodesAt(us: number) { yield root; yield at(us); }, nodeAt: (_: string, us: number) => at(us), hasSamples: () => false } } } as unknown as PastWindow;
  };
  return { h, id, rec, kinds, window, made, placed };
}
test('#11563: a gate that was rising is a picture of its own until it is up, though it is open today; it is told each moment shown', () => {
  const { h, id, rec, kinds, window, made, placed } = gateHouse(), past = new ThingsPast(() => world(rec(1)), () => kinds as never), from = window([[0, rec(0)], [10e6, rec(1)]]);
  let ms = 0; const show = (us: number) => past.at(us, h, from, {}, {}, () => (ms += 0.01))[`${id}@then`];
  assert.ok(show(9e6)); assert.deepEqual([made[0].e.state!.open, made[0].before], [false, undefined], 'shut, and nothing before it is known');
  assert.ok(show(11e6)); assert.deepEqual([made[1].e.state!.open, made[1].before], [true, { state: { open: false }, since: 10e6 }], 'today\'s stands open at once: not it');
  show(12e6); show(12e6); show(10.5e6);
  assert.deepEqual([made.length, placed.slice(-4)], [2, [11e6, 12e6, 12e6, 10.5e6]], 'paused and backwards with the one picture');
  ms += 600; assert.equal(show(15e6), undefined, 'it is up: today\'s picture is the same again');
});
test('#11563: a field its picture does not show, set while the gate rises, begins nothing', () => {
  const { h, rec, kinds, window, made } = gateHouse(), past = new ThingsPast(() => world(rec(1)), () => kinds as never), from = window([[0, rec(0)], [10e6, rec(1)], [11e6, rec(1, 7)]]);
  past.at(12e6, h, from, {}, {}, () => 0); assert.equal(made[0].before!.since, 10e6);
});
test('#11563: a creator\'s gate that is gone today rises as it did', () => {
  const entry = { format: 'souls-entry/1', kind: 'x:gate', owner: 'thing', geometry: { bounds_mm: [2000, 3000, 200] }, state: { open: { n: 40, type: 'bool', default: false } },
    looks: { shape: { shapes: [{ kind: 'box', at: [0, 1500, 0], size: [2000, 3000, 100], role: 'gate' }] }, table: [{ part: 'gate', field: 'open', do: 'slide', axis: 'y', at: { true: 3000, false: 0 }, over_us: 4e6 }] } };
  const kind = node('k', 'souls:kind', [0, 0, 0], { defines: 'x:gate@aa', entry: bytes(entry) }), rec = (open: number) => node('g.7', 'x:gate@aa', [2, 0, -1], { fields: { 40: open } }), made: Picture[] = [];
  const kinds = new CreatorKinds(); kinds.apply([kind], []);
  const model = new WorldModel({ constants: { ground: 'land' }, seed: 'then' }), h = { worldNow: () => model, draws: () => false, near: () => true, pictureThen: (p: Picture) => { made.push(p); return { object: { userData: {} }, dispose() {} }; } } as unknown as ThenHost;
  const from = { changes: [10e6], sets: [{ id: 'g.7', at: 10e6, was: rec(0) }], parts: { recorded: { *nodesAt() { yield root; yield rec(1); }, nodeAt: () => rec(1), hasSamples: () => false } } } as unknown as PastWindow;
  new ThingsPast(() => world(kind), () => kinds).at(12e6, h, from, {}, {}, () => 0);
  assert.deepEqual([made.length, made[0]?.e.state?.open, made[0]?.before?.since, made[0]?.before?.state.open], [1, true, 10e6, false]);
});
test('#11563: what a bundle leaves is what the next is read against, but for hours that are kept in part; how long the slowest kind takes is read from the kinds', () => {
  const b = (start: number, open: number) => ({ start, nodes: [node('p', 'x:gate', [0, 0, 0], { fields: { 6: open } }), node('s', 'x:body', [0, 0, 0], { soul: 's', fields: { 6: open } })] }) as never, known = new Map<string, NodeRec>();
  assert.deepEqual(fieldsSet(b(0, 0), known, false), []);
  assert.deepEqual(fieldsSet(b(60e6, 1), known, true).map((f) => [f.id, f.at, f.was.fields]), [['p', 60e6, { 6: 0 }]]);
  assert.deepEqual(fieldsSet(b(120e6, 0), known, false), [], 'nobody knows when');
  const kind = (over_us: number) => node('k', 'souls:kind', [0, 0, 0], { defines: 'x:gate@a', entry: bytes({ looks: { table: [{ part: 'bars', over_us }] } }) });
  assert.deepEqual([slowestKind([kind(4e6), kind(24e6), root]), slowestKind([root]), slowestKind([kind(600e6)])], [24e6, 0, 60e6]);
  setKindEntries(new Map([['eden:car_lift', bytes({ looks: { table: [{ part: 'deck', over_us: 8e6 }] } })]]));
  try { assert.deepEqual([slowestKind([node('l', 'eden:car_lift@3', [0, 0, 0]), kind(4e6)]), slowestKind([node('l', 'eden:car_lift@3', [0, 0, 0]), kind(24e6)]), slowestKind([root])], [8e6, 24e6, 0], 'the library\'s kinds too'); } finally { setKindEntries(new Map()); }
});

test('#11518: a pier laid, taken away and another laid: each moment has the planks of then', () => {
  const planks = (half: number): [number, number[][]][] => Array.from({ length: 3 }, (_, i) => [i * 50, [[half, i * 1500], [-half, i * 1500], [-half, i * 1500 + 1500], [half, i * 1500 + 1500]]]);
  const pier = (id: string, x: number, half: number) => [
    node(`${id}.1`, 'eden:pier', [0, 0, 0], { line: [[x * 1000, 0], [x * 1000, 4500]], lineWidth: half * 2 }),
    node(`${id}.2`, 'eden:floor', [x, 0.15, 0], { parent: `${id}.1`, fields: { 173: 1 }, surfaces: planks(half) })];
  const first = pier('a', 10, 4500), second = pier('b', 20, 1000), now = world(...second), eid = (id: string) => entityId(`${id}.1`);
  const window = { changes: [5e6, 8e6], parts: { recorded: { *nodesAt(us: number) { yield root; if (us < 5e6) yield* first; if (us >= 8e6) yield* second; }, hasSamples: () => false } } } as unknown as PastWindow;
  const model = new WorldModel({ constants: { ground: 'land' }, seed: 'then' }), pictures: Picture[] = [];
  const host: ThenHost = { worldNow: () => model as never, draws: (id) => id === eid('b'), near: () => true, pictureThen: (p) => { pictures.push(p); return { object: { userData: { laid: true } } as never, dispose() {} }; } };
  const past = new ThingsPast(() => now), at = (us: number) => past.at(us, host, window, {}, {}, () => 0);
  const one = at(1e6);
  assert.equal(one[eid('b')].pose, null, 'today\'s pier did not stand yet');
  const laid = one[`${eid('a')}@then`].e!.params?.planks as unknown as { y: number; ring: number[][] }[];
  assert.deepEqual(laid?.map((k) => k.y), [0.15, 0.2, 0.25], 'as the world had laid it');
  assert.deepEqual(laid[0].ring, [[14.5, 0], [5.5, 0], [5.5, 1.5], [14.5, 1.5]], '9 m wide');
  assert.deepEqual(at(6e6), { [eid('b')]: { pose: null } }, 'between the two: none');
  assert.deepEqual([at(9e6), past.at(null, host, null), pictures.length], [{}, {}, 1], 'then today\'s own');
});

test('#12178: a thing a creator placed is drawn like the world\'s own of its kind only where that one stood then; one taken away and back since does not lend its look', () => {
  const placed = node('new', 'eden:carousel@1', [0, 0, 0]), own = node('old', 'eden:carousel@1', [0, 0, 0], { origin: 'round' });
  const model = new WorldModel({ constants: { ground: 'land' }, seed: 'then' });
  model.entities.set('round', { id: 'round', def: 'mine-round@1', in: { parent: 'world' }, p: [0, 0], r: 0 } as never);
  const def = (then: ReturnType<typeof world>) => picturesOf(new Set(['new']), then, world(own), model as never).get(entityId('new'))?.e.def;
  assert.equal(def(world(placed, own)), 'mine-round@1', 'both stood there');
  assert.equal(def(world(placed)), 'core-carousel@1', 'the world\'s own was away then: as the library has it');
  assert.equal(def(world(placed, { ...own, gone: true } as never)), 'core-carousel@1', 'or out of the world for that time');
});

test('#11518: the ground is raised under a pier that is gone today: each moment has the planks laid then', () => {
  const pier = (up: number) => [node('a.1', 'eden:pier', [0, 0, 0], { line: [[10_000, 0], [10_000, 1500]], lineWidth: 2_000 }),
    node('a.2', 'eden:floor', [10, 0.15, 0], { parent: 'a.1', fields: { 173: 1 }, surfaces: [[up, [[1000, 0], [-1000, 0], [-1000, 1500], [1000, 1500]]]] })];
  const window = { changes: [5e6], parts: { recorded: { *nodesAt(us: number) { yield root; yield* pier(us < 5e6 ? 0 : 700); }, hasSamples: () => false } } } as unknown as PastWindow;
  const model = new WorldModel({ constants: { ground: 'land' }, seed: 'then' }), pictures: Picture[] = [];
  const host: ThenHost = { worldNow: () => model as never, draws: () => false, near: () => true, pictureThen: (p) => { pictures.push(p); return { object: { userData: { laid: true } } as never, dispose() {} }; } };
  const past = new ThingsPast(() => world()), height = (us: number) => (past.at(us, host, window, {}, {}, () => 0)[`${entityId('a.1')}@then`].e!.params?.planks as unknown as { y: number }[])[0].y;
  assert.deepEqual([height(1e6), height(6e6), height(2e6)], [0.15, 0.85, 0.15]);
  assert.equal(pictures.length, 2, 'and each is made once');
});
