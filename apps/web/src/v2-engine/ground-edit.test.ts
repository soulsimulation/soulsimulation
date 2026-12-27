// #11471: the ground a creator shapes on the page is the ground `land` makes, and is sent so that the world can check it.
import { strict as assert } from 'node:assert';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { amountOf, bytesOf, cellsRow, circle, groundOps, inTheWay, landformOf, shapeSaid, tilesOf, toBe, type Shape } from './ground-edit.ts';
import type { BuildNode } from './creator-build.ts';

const W = 65, S = '1a'.repeat(16), Q = 1 << 30, KIND = 'eden:place@1220' + 'ab'.repeat(32);
const id = (n: number) => `${S}.${n}`;
const flat = (mm = 0) => new Int32Array(W * W).fill(mm);
const rough = (tx: number, tz: number) => Int32Array.from({ length: W * W }, (_, k) => { const x = tx * 64 + (k % W), z = tz * 64 + Math.floor(k / W); return Math.round(900 * Math.sin(x / 9) + 700 * Math.cos(z / 7) - 300); });
type Tiles = [number, number, Int32Array][];
const around = (of: (tx: number, tz: number) => Int32Array): Tiles => [-1, 0].flatMap((tz) => [-1, 0].map((tx): [number, number, Int32Array] => [tx, tz, of(tx, tz)]));
const world = (tiles: Tiles, more: BuildNode[] = []) => new Map<string, BuildNode>([
  { id: id(1), kind: 'eden:world', parent: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0] },
  { id: id(2), kind: 'eden:ground', parent: id(1), pos: [0, 0, 0], rot: [Q, 0, 0, 0], tileSize: 64_000, tiles: tiles.map(([x, z, h]) => [x, z, bytesOf(h), new Uint8Array(64 * 64)]) } as unknown as BuildNode,
  ...more].map((n) => [n.id, n as BuildNode]));
const thing = (n: number, kind: string, at: [number, number, number], more: Partial<BuildNode> = {}): BuildNode => ({ id: id(n), kind, parent: id(2), pos: at, rot: [Q, 0, 0, 0], ...more });
/** What the client's `land` makes of the same ground: written and checked beside it (v2/tools/terrain/patch.test.ts). */
const LAND = JSON.parse(readFileSync(new URL('../../../../v2/tools/terrain/by-hand.cases.json', import.meta.url), 'utf8')) as { shape: Shape; landform: unknown; tiles: Record<string, string> }[];
const make = (nodes: Map<string, BuildNode>, shape: Shape, c: [number, number], r: number) => groundOps(nodes, tilesOf(nodes, null)!, shape, c, r, KIND, () => null, 'l_1');

/** What `replica::edit::cells::apply` makes of a cells row. */
function applied(was: Int32Array, row: Map<number, unknown>): Int32Array {
  assert.equal(row.get(0), 'souls:cells'); assert.deepEqual([row.get(3), row.get(4)], [2, W]);
  assert.deepEqual([...row.get(10) as Uint8Array], [...createHash('sha256').update(bytesOf(was)).digest().subarray(0, 8)]);
  const [x, y, w, h, b] = [5, 6, 7, 8, 9].map((k) => row.get(k)) as [number, number, number, number, Uint8Array], out = new Int32Array(was), above = new Array<number>(w).fill(0); let at = 0;
  const number = () => { let z = 0, i = 0; for (;;) { const c = b[at++]!; z += (c & 0x7f) * 2 ** (7 * i++); if (!(c & 0x80)) return (z >>> 1) ^ -(z & 1); assert.ok(i < 5); } };
  for (let j = 0; j < h; j++) { let left = 0, upLeft = 0; for (let i = 0; i < w; i++) { const up = above[i]!, n = number() + left + up - upLeft; out[(y + j) * W + x + i]! += n; upLeft = up; above[i] = n; left = n; } }
  assert.equal(at, b.length); return out;
}

test('#11471: raised, lowered, flat and with water, over four tiles of rough ground, it is to the millimetre what the client\'s patch makes', async () => {
  for (const shape of ['raise', 'lower', 'flat', 'water'] as const) {
    const tiles = around(shape === 'water' ? () => flat(1234) : rough), nodes = world(tiles), a = await make(nodes, shape, [3.25, -5.5], 12);
    assert.ok('ops' in a, shape); const [place, rows, ...rest] = a.ops; assert.equal(rest.length, 0);
    assert.ok(place?.op === 'place' && place.kind === KIND && place.parent === id(2));
    const want = LAND.find((c) => c.shape === shape)!;
    assert.deepEqual(JSON.parse(new TextDecoder().decode(place.fields!.get(28) as Uint8Array)), want.landform, shape);
    assert.ok(rows?.op === 'rows' && rows.node === id(2) && rows.field === 25);
    const got = rows.rows as Map<number, unknown>[]; assert.equal(got.length, 4, shape); assert.equal(Object.keys(want.tiles).length, 4);
    for (const row of got) {
      const [tx, tz] = [row.get(1), row.get(2)], was = tiles.find((t) => t[0] === tx && t[1] === tz)![2];
      assert.equal(createHash('sha256').update(bytesOf(applied(was, row))).digest('hex'), want.tiles[`${tx},${tz}`], `${shape} ${tx},${tz}`);
    }
    assert.equal(place.fields!.get(20), shape === 'water' ? 'eden:water' : 'eden:landform');
    assert.equal(place.fields!.get(18), shape === 'water' ? 1030 : undefined);
  }
});

test('#11471: what is shown while one drags is the ground that is made, to the millimetre', async () => {
  for (const shape of ['raise', 'lower', 'flat', 'water'] as const) {
    const was = shape === 'water' ? flat(1234) : rough(0, 0), nodes = world([[0, 0, was]]), a = await make(nodes, shape, [30, 31], 12); assert.ok('ops' in a, shape);
    const rows = a.ops[1]!; assert.ok(rows.op === 'rows'); const now = applied(was, rows.rows[0] as Map<number, unknown>);
    const show = toBe(shape, [30, 31], 12, (x, z) => was[Math.floor(z) * W + Math.floor(x)]! / 1000)!; let differs = 0;
    for (let z = 10; z < 52; z++) for (let x = 10; x < 52; x++) { assert.ok(Math.abs(show(x, z) - now[z * W + x]! / 1000) < 0.0011, `${shape} ${x} ${z}`); if (now[z * W + x] !== was[z * W + x]) differs++; }
    assert.ok(differs > 300, `${shape}: ${differs}`);
  }
  assert.equal(toBe('water', [30, 31], 12, (x) => x), null, 'too steep: nothing is shown but the ring');
});

test('#11471: a hill 24 m across is small enough for the socket', async () => {
  const a = await make(world(around(rough)), 'raise', [3.25, -5.5], 12); assert.ok('ops' in a);
  const bytes = (a.ops[1] as { rows: Map<number, Uint8Array>[] }).rows.reduce((n, r) => n + r.get(9)!.length, 0);
  assert.ok(bytes < 3000, `${bytes} bytes`);
});

test('#11471: what rests on the ground goes along by just as much and goes on standing on it; what does not, stays', async () => {
  const on: [number, string, number] = [1, id(2), 0];
  const nodes = world(around(() => flat(0)), [thing(3, 'eden:bench@x', [0, 0, 0], { support: on }), thing(4, 'eden:lamp@x', [30e6, 0, 0], { support: on }),
    thing(5, 'eden:cup@x', [0, 1e6, 0], { parent: id(3) }), thing(6, 'eden:humanoid@x', [20e6, 0, 0], { soul: 'soul-a' }), thing(8, 'eden:humanoid@x', [0, 0.4e6, 0], { parent: id(3), slot: 1, soul: 'soul-b' }), thing(7, 'eden:place@x', [0, 0, 0], { outline: [[0, 0]] } as Partial<BuildNode>)]);
  const a = await make(nodes, 'raise', [0, 0], 12); assert.ok('ops' in a);
  assert.deepEqual(a.ops.slice(2), [{ op: 'move', node: id(3), at: { x: 0, y: 3_000_000, z: 0 }, rot: [Q, 0, 0, 0], support: on }]); assert.equal(a.moved, 1);
});

test('#11471: a pond is not dug under a thing, and the page says which and where; nor on a slope', async () => {
  const nodes = world(around(() => flat(0)), [thing(3, 'eden:park_bench@x', [3e6, 0, 4e6])]), a = await make(nodes, 'water', [0, 0], 8);
  assert.ok('why' in a); assert.equal(a.at, id(3)); assert.match(a.why, /The park bench stands where the water would be, 5\.0 m from its middle/);
  const steep = world(around((tx) => Int32Array.from({ length: W * W }, (_, k) => (tx * 64 + (k % W)) * 200))), b = await make(steep, 'water', [0, 0], 8);
  assert.ok('why' in b); assert.match(b.why, /too steep for a pond/);
});

test('#11471: ground a Soul stands on is not shaped, up to a foot at the very edge; the page says who and how far', async () => {
  const at = (x: number, z: number) => world(around(() => flat(0)), [thing(7, 'souls:body@1', [x * 1e6, 0, z * 1e6], { soul: 'soul-a' })]), refused = async (x: number, z: number, r = 12) => { const a = await make(at(x, z), 'raise', [0, 0], r); return 'why' in a ? [a.at, a.why] : null; };
  assert.deepEqual(await refused(0, 0), [id(7), 'Not now: a Soul stands on that ground, 0.0 m from the middle. Try again when it has moved.']);
  assert.equal((await refused(8.9, 8.9))?.[0], id(7), '12.6 m away, its foot in a square metre that rises at one corner: the world refuses it (seen in a running world)');
  assert.equal(await refused(9.4, 9.4), null, 'a step further it is free'); assert.equal(await refused(-13, 0), null);
  // one that steps in between: the world's trial without the Souls calls its body a thing left behind
  const nodes = at(1, 0); assert.equal(inTheWay(nodes, 'edit.terrain-unsettled', [0, 0], 12)?.id, id(7)); assert.equal(inTheWay(nodes, 'edit.terrain-unsettled', [30, 0], 12), null, 'nobody near: something else came to stand there');
});

test('#11471: at the edge of the world only the ground that is there changes; ground the page does not have is not shaped', async () => {
  const nodes = world([[0, 0, flat(0)]]), a = await make(nodes, 'raise', [2, 30], 12); assert.ok('ops' in a); assert.equal((a.ops[1] as { rows: unknown[] }).rows.length, 1);
  assert.match((await make(nodes, 'raise', [-2, 30], 12) as { why: string }).why, /outside this world/);
  const large = new Map([...nodes]), g = { ...large.get(id(2))!, tiles: undefined, far: [], farBox: [-512, -512, 512, 512] } as unknown as BuildNode; large.set(id(2), g);
  const one = new Float32Array(W * W), land = { tileAt: (x: number, z: number) => (x === 0 && z === 0 ? one : undefined) };
  assert.ok('ops' in await groundOps(large, tilesOf(large, land)!, 'raise', [30, 30], 12, KIND));
  assert.match((await groundOps(large, tilesOf(large, land)!, 'raise', [2, 30], 12, KIND) as { why: string }).why, /too far from the camera/);
  assert.equal(tilesOf(large, null), null);
});

test('#11471: nothing is sent where nothing would change; the building or the Soul in the way is named', async () => {
  assert.match((await make(world(around(() => flat(500))), 'flat', [0, 0], 8) as { why: string }).why, /nothing would change/);
  const nodes = world(around(() => flat(0)), [thing(3, 'eden:hut@x', [5e6, 0, 0]), thing(4, 'eden:hut:floor@x', [0, 0, 0], { parent: id(3) }), thing(5, 'eden:hut@x', [50e6, 0, 0]), thing(6, 'eden:hut:floor@x', [0, 0, 0], { parent: id(5) })]);
  nodes.set(id(7), thing(7, 'eden:humanoid@x', [3e6, 0, 4e6], { soul: 'soul-a' }));
  assert.deepEqual(inTheWay(nodes, 'edit.terrain-under-building', [0, 0]), { id: id(3), says: 'The ground can\'t change there: the hut stands on it, its middle 5.0 m away.' });
  assert.deepEqual(inTheWay(nodes, 'edit.terrain-under-soul', [0, 0]), { id: id(7), says: 'Not now: a Soul stands on that ground, 5.0 m from the middle. Try again when it has moved.' });
  assert.equal(inTheWay(nodes, 'edit.stale', [0, 0]), null); assert.equal(inTheWay(world([]), 'edit.terrain-under-building', [0, 0]), null);
});

test('#11471: the size is said before it is made', () => {
  assert.equal(amountOf(12), 3); assert.equal(shapeSaid('raise', 12), '24 m across, 3 m up'); assert.equal(shapeSaid('water', 5), '10 m across, 1.2 m deep');
  assert.equal(circle([0, 0], 1).length, 24);
  const l = landformOf('flat', [1, 2], 9, () => 1.236, 'x'); assert.ok('landform' in l); assert.deepEqual(l.landform, { id: 'x', kind: 'brush', op: 'flatten', c: [1, 2], r: 9, amount: 1, level: 1.24 });
});

test('#11471: a cells row holds only the part that changed', async () => {
  const was = rough(0, 0), now = new Int32Array(was); now[10 * W + 20]! += 77; now[12 * W + 25]! -= 5;
  const row = await cellsRow(0, 0, was, now); assert.deepEqual([5, 6, 7, 8].map((k) => row.get(k)), [20, 10, 6, 3]); assert.deepEqual(applied(was, row), now);
});
