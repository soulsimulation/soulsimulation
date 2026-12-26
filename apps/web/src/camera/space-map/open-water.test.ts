// A large lake is kept once per water level: tiles that hold nothing but water share one set of arrays.
//   node --test apps/web/src/camera/space-map/open-water.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { drawTile, type Item } from './build.ts';
import { itemsOf, terrainOf, type MapNode } from './inputs.ts';
import { SpaceMap, emptyRooms } from './space-map.ts';
import { SpaceWorkerState, transferables } from './space-map.worker.ts';

const Q = 2 ** 30;
const node = (id: string, kind: string, extra: Partial<MapNode>): MapNode => ({ id, kind, parent: null, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], ...extra });
const lake = (id: string, level: number, outline: number[][]) => node(id, 'eden:water', { waterLevel: level, outline: outline.map(([x, z]) => [x * 1000, z * 1000]) as never });
/** Ground of 64 m tiles, `side` each way from the middle, its heights in mm by `at`. */
function ground(side: number, at: (x: number, z: number) => number): MapNode {
  const tiles: [number, number, Uint8Array][] = [], n = 65;
  for (let tz = -side; tz < side; tz++) for (let tx = -side; tx < side; tx++) {
    const h = new Int32Array(n * n);
    for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) h[j * n + i] = Math.round(at(tx * 64 + i, tz * 64 + j));
    tiles.push([tx, tz, new Uint8Array(h.buffer)]);
  }
  return node('ground', 'eden:ground', { tileSize: 64000, tiles: tiles as never });
}
/** Each tile of the map says what one drawn cell by cell from the same items says, whatever a tile holds. */
function sameAsDrawn(map: SpaceMap, items: Item[], terrain: ReturnType<typeof terrainOf>): void {
  for (const t of map.tiles.values()) {
    const w = drawTile(t.tx, t.tz, items, terrain, () => 0, emptyRooms())!, where = `tile ${t.tx},${t.tz}`;
    assert.deepEqual(Object.keys(t).sort(), Object.keys(w).sort(), where);
    for (const k of Object.keys(w) as (keyof typeof w)[]) {
      const a = t[k], b = w[k];
      if (k === 'base') continue; // told with the heights over it
      if (typeof a === 'number' || typeof b === 'number') assert.ok(a === b, `${where}: ${k}`);
      else if (k !== 'ground') assert.ok(Buffer.from(a.buffer).equals(Buffer.from(b.buffer)), `${where}: ${k}`);
    }
    assert.equal(t.ground.length, w.ground.length, where);
    for (let i = 0; i < w.ground.length; i++) if (Math.abs(t.base * 100 + t.ground[i] - w.base * 100 - w.ground[i]) > 1e-6) assert.fail(`${where}: ground ${i}`);
  }
}
const BAY = [[-300, -280], [310, -300], [290, 40], [40, 60], [20, 300], [-290, 310]]; // a shore with a corner cut into it

test('a map with open water says what one drawn cell by cell says, tile by tile: shores, an island, a boat, a pond over a lake, a river', () => {
  const land = ground(6, (x, z) => (Math.hypot(x + 150, z + 150) < 20 ? 3000 : -1500 + 400 * Math.sin(x / 9) * Math.cos(z / 7)));
  const things = [lake('lake', 1234, BAY), lake('deep', 200, [[-200, -200], [0, -200], [0, 0], [-200, 0]]), lake('pond', 2500, [[100, -200], [240, -200], [240, -60], [100, -60]]),
    node('river', 'eden:river', { line: [[-280000, 200000], [-100000, 190000]] as never, lineWidth: 6000, waterLevel: 1500 }),
    node('boat', 'eden:boat', { pos: [200e6, 1.2e6, -250e6], solids: [[0, 0, 2000, 900, 0, 0, 1500, 1, 0]] })];
  const st = new SpaceWorkerState(), map = new SpaceMap(), u = st.receive({ t: 'snapshot', s: { nodes: [land, ...things], removed: [] } })!;
  const levels = u.water!.map((w) => [w.level, w.keys.length]).sort((a, b) => a[0] - b[0]);
  assert.deepEqual(levels.map(([l]) => l), [1.234, 2.5]);
  assert.ok(levels[0][1] > 150 && levels[1][1] >= 4, JSON.stringify(levels));
  map.apply(u);
  assert.deepEqual([...map.tiles.keys()].sort(), [...st.builder.allTiles()].sort());
  const nodes = new Map([land, ...things].map((n) => [n.id, n])), items: Item[] = things.flatMap((n) => itemsOf(nodes, n)), terrain = terrainOf(land);
  sameAsDrawn(map, items, terrain);
  // and the camera's questions have the same answers
  const drawn = new SpaceMap(), seen = new Set<number>(); let seed = 7;
  drawn.apply({ tiles: [...map.tiles.values()].map((t) => drawTile(t.tx, t.tz, items, terrain, () => 0, emptyRooms())!), gone: [], terrain });
  const r = (a: number, b: number) => { seed = (Math.imul(seed, 1103515245) + 12345) >>> 0; return a + ((seed >>> 8) / 2 ** 24) * (b - a); };
  for (let k = 0; k < 20_000; k++) {
    const a = [r(-320, 320), r(-1, 6), r(-320, 320)] as const, b = [a[0] + r(-60, 60), r(-1, 6), a[2] + r(-60, 60)] as const, s = map.sight(...a, ...b); seen.add(s);
    assert.equal(s, drawn.sight(...a, ...b), `sight ${a} to ${b}`);
    assert.ok(Math.abs(map.clearance(...a) - drawn.clearance(...a)) < 1e-9, `clearance ${a}`);
    assert.ok(Math.abs(map.groundAt(a[0], a[2]) - drawn.groundAt(a[0], a[2])) < 1e-9, `ground ${a}`);
  }
  assert.ok(seen.size >= 2, 'some seen, some not');
});

// The map is given no heights of a large world's ground, only how far it goes; it takes the ground as flat at 0 there, over a
// lake's level too. The same past the edge of a ground it was given.
test('open water under level 0 is shared too where the map has no ground: a large world, and past the edge of a small one', () => {
  const half = 2000, sea = lake('sea', -300, [[-half, -half], [half, -half], [half, half], [-half, half]]), far = node('ground', 'eden:ground', { farBox: [-half, -half, half, half] });
  const st = new SpaceWorkerState(), map = new SpaceMap(), u = st.receive({ t: 'snapshot', s: { nodes: [far, sea], removed: [] } })!, open = () => u.water!.reduce((n, w) => n + w.keys.length, 0);
  assert.equal(open(), 124 * 124);
  map.apply(u);
  sameAsDrawn(map, itemsOf(new Map([[sea.id, sea]]), sea), null);
  assert.equal(map.groundAt(100, 100), 0);
  // a ground of 256 m whose bed is under the sea, which goes on 200 m past it
  const land = ground(2, () => -4000), small = lake('sea', -300, [[-330, -330], [330, -330], [330, 330], [-330, 330]]), at = new SpaceWorkerState(), near = new SpaceMap();
  near.apply(at.receive({ t: 'snapshot', s: { nodes: [land, small], removed: [] } })!);
  sameAsDrawn(near, itemsOf(new Map([[small.id, small]]), small), terrainOf(land));
  assert.equal(new Set([...near.tiles.values()].map((t) => t.c2)).size, 2 + near.tiles.size - 20 * 20, 'one set on the ground, one past it, and the shore\'s own');
});

test('a lake 4 km across is quick, small and sent with no array of its own for the open water; its level can change, and it can go', () => {
  const half = 2000, sea = (level: number) => lake('sea', level, [[-half, -half], [half, -half], [half, half], [-half, half]]);
  const st = new SpaceWorkerState(), map = new SpaceMap(), u = st.receive({ t: 'part', p: { nodes: [node('ground', 'eden:ground', { farBox: [-half, -half, half, half] }), sea(500)], removed: [] } })!;
  const open = u.water!.reduce((n, w) => n + w.keys.length, 0);
  assert.equal(open, 124 * 124); // all but the shore's
  const arrays = u.tiles.reduce((n, t) => n + [t.ground, t.bottom, t.top, t.flags, t.room, t.c2, t.c8, t.rooms].filter((a) => typeof a !== 'number').length, 0);
  assert.equal(transferables(u).length, arrays); assert.ok(arrays <= 6 * u.tiles.length, 'nothing stands on the shore and no room is there');
  map.apply(u);
  assert.equal(map.tiles.size, 126 * 126);
  assert.ok(map.bytes() < 25e6, `${map.bytes()} bytes`);
  assert.equal(map.groundAt(100, 100), 0.5);
  map.apply(st.receive({ t: 'part', p: { nodes: [sea(900)], removed: [] } })!);
  assert.ok(Math.abs(map.groundAt(100, 100) - 0.9) < 1e-9);
  map.apply(st.receive({ t: 'part', p: { nodes: [], removed: ['sea'] } })!);
  assert.equal(map.tiles.size, 0);
});

test('a boat put on one tile of open water gives that tile arrays of its own: its neighbours and the shared ones are as they were', () => {
  const st = new SpaceWorkerState(), map = new SpaceMap();
  map.apply(st.receive({ t: 'part', p: { nodes: [lake('lake', 500, [[-200, -200], [200, -200], [200, 200], [-200, 200]])], removed: [] } })!);
  const at = map.tileAt(1, 1)!, next = map.tileAt(2, 1)!, bytes = (t: typeof at) => (['ground', 'bottom', 'top', 'flags', 'room', 'c2', 'c8', 'rooms'] as const).map((k) => Buffer.from(t[k].buffer.slice(0)).toString('base64'));
  assert.equal(at.top, next.top, 'they share');
  const was = bytes(next), boat = (removed: boolean) => map.apply(st.receive({ t: 'part', p: removed ? { nodes: [], removed: ['boat'] } : { nodes: [node('boat', 'eden:boat', { pos: [48e6, 0.5e6, 48e6], solids: [[0, 0, 2000, 900, 0, 0, 1500, 1, 0]] })], removed: [] } })!);
  boat(false);
  const drawn = map.tileAt(1, 1)!;
  assert.ok(drawn !== at && drawn.top !== next.top && drawn.top.some((v) => v > -32768), 'the boat is in a tile of its own');
  assert.equal(map.tileAt(2, 1), next); assert.deepEqual(bytes(next), was);
  boat(true);
  assert.equal(map.tileAt(1, 1)!.top, next.top, 'the boat has gone: open water again'); assert.deepEqual(bytes(next), was);
  // @ts-expect-error a tile's arrays are only read: writing into one does not compile
  const write = () => { next.top[0] = 0; };
  assert.equal(typeof write, 'function'); // never called
});

// A road, a deck and a hut in open country: most tiles hold no room, many nothing that stands.
test('tiles share what says the same in every cell (no room, nothing standing, level ground), and answer as ones drawn cell by cell', () => {
  const land = ground(6, (x, z) => (x < 0 ? 0 : 900 * Math.sin(x / 11) * Math.cos(z / 9)));
  const things = [node('road', 'eden:path', { solids: [[0, 0, 300000, 4000, 0, 0, 60, 1, 0]], line: [[-300000, 0], [300000, 0]] as never }), node('floor', 'eden:deck', { surfaces: [[400, [[-300000, 40000], [0, 40000], [0, 200000], [-300000, 200000]]]] as never }),
    node('hut', 'eden:room', { pos: [-100e6, 0, 100e6], outline: [[-9000, -9000], [9000, -9000], [9000, 9000], [-9000, 9000]], fields: { 9: 2500 } })];
  const st = new SpaceWorkerState(), map = new SpaceMap(), u = st.receive({ t: 'snapshot', s: { nodes: [land, ...things], removed: [] } })!, sent = transferables(u);
  assert.equal(new Set(sent).size, sent.length, 'no array is handed over twice');
  map.apply(structuredClone(u, { transfer: sent }));
  const nodes = new Map([land, ...things].map((n) => [n.id, n])), items: Item[] = things.flatMap((n) => itemsOf(nodes, n)), tiles = [...map.tiles.values()];
  for (const t of tiles) for (const f of ['ground', 'bottom', 'top', 'flags', 'room'] as const) assert.equal(t[f].length, 4096, `${f} is a whole array`);
  const alone = (f: 'ground' | 'bottom' | 'room') => new Set(tiles.map((t) => t[f])).size;
  assert.ok(alone('room') < 6 && alone('bottom') < tiles.length / 2 && alone('ground') < tiles.length, `${tiles.length} tiles: ${alone('room')} ${alone('bottom')} ${alone('ground')}`);
  const terrain = terrainOf(land), rooms = map.rooms, at = (id: string) => rooms.ids.indexOf(id);
  for (const t of tiles) {
    const w = drawTile(t.tx, t.tz, items, terrain, at, rooms)!;
    for (const f of ['ground', 'bottom', 'top', 'flags', 'room', 'c2', 'c8', 'rooms'] as const) assert.deepEqual([...t[f] as Iterable<number>], [...w[f] as Iterable<number>], `${f} of ${t.tx},${t.tz}`);
  }
});
