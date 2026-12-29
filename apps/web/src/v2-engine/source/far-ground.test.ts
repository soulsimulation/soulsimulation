// #10197: how the page's worker asks for a large world's ground (far-ground.ts): the squares wanted, nearest first and four at
// once; one off the list is not begun; an edit brings the changed sheet and the changed square alone; a file that does not
// come is said and asked for again, ever less often, and holds up nothing else. The files' own bytes are the engine's to
// test (v2/crates/replica/tests/far.rs); here a file is JSON.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { FarGround, type GroundMsg, type Sheet, type SheetName, type Tile } from './far-ground.ts';

type Square = [x: number, z: number, hash: string];
/** A world whose files are held here; a read waits until `answer` lets it go, unless `quick`. */
function world(quick = true) {
  const sheets = new Map<string, Square[]>(), absent = new Set<string>(), asked: string[] = [], told: GroundMsg[] = [];
  const waiting: { hash: string; go: () => void }[] = [], timers: { at: number; f: () => void }[] = [];
  let now = 0, hidden = false, most = 0;
  const far = new FarGround({
    file: async (hash) => {
      asked.push(hash);
      if (!quick) await new Promise<void>((go) => { waiting.push({ hash, go }); most = Math.max(most, waiting.length); });
      if (absent.has(hash)) return null;
      return new TextEncoder().encode(hash);
    },
    sheet: (name, file) => {
      assert.equal(new TextDecoder().decode(file), name.hash);
      const n = <T>(a: T) => a;
      return { ...name, heights: n(new Int32Array(1)), slopeX: new Int16Array(1), slopeZ: new Int16Array(1), steepest: new Uint8Array(1), lowest: new Int32Array(1), highest: new Int32Array(1), classes: new Uint8Array(1),
        squares: sheets.get(name.hash)!.map(([x, z, hash]) => ({ x, z, hash, bytes: 1, miss: 0 })) } satisfies Sheet;
    },
    square: (ground, name, file) => {
      assert.equal(ground, 'g.1');
      assert.equal(new TextDecoder().decode(file), name.hash);
      return [[name.x * 4, name.z * 4, new Uint8Array([1]), new Uint8Array([2])] as Tile];
    },
    post: (m) => told.push(m),
    idle: () => hidden,
    later: (f, ms) => { timers.push({ at: now + ms, f }); },
  });
  return {
    far, asked, told, absent, sheets, waiting,
    most: () => most,
    hide: (h: boolean) => { hidden = h; if (!h) far.go(); },
    name: (x: number, z: number, hash: string, squares: Square[]): SheetName => { sheets.set(hash, squares); return { x, z, hash, bytes: 1 }; },
    pass: async (ms: number) => {
      now += ms;
      for (let t = timers.findIndex((x) => x.at <= now); t >= 0; t = timers.findIndex((x) => x.at <= now)) { timers.splice(t, 1)[0]!.f(); await settled(); }
    },
    squares: () => told.flatMap((m) => (m.t === 'square' ? [`${m.x},${m.z}:${m.hash}`] : [])),
  };
}
const settled = async () => { for (let k = 0; k < 20; k++) await Promise.resolve(); };
const row = (n: number, v = 'a'): Square[] => Array.from({ length: n }, (_, x) => [x, 0, `q${x}${v}`]);

test('a page is told of the sheets first, then of the squares it wants, nearest first and four at once', async () => {
  const w = world(false);
  const named = w.far.named('g.1', [w.name(0, 0, 's0', row(8))]);
  w.far.want([5, 4, 3, 2, 1, 0].map((x) => [x, 0]));   // before any sheet is here: no square can be asked for yet
  assert.deepEqual(w.asked, ['s0']);
  w.waiting.shift()!.go();
  await named;
  assert.deepEqual(w.asked, ['s0', 'q5a', 'q4a', 'q3a', 'q2a']);
  const said = w.told[0]!;
  assert.ok(said.t === 'sheets' && said.sheets.length === 1 && said.sheets[0]!.changed.length === 8);
  while (w.waiting.length) { w.waiting.shift()!.go(); await settled(); }
  assert.deepEqual(w.squares(), ['5,0:q5a', '4,0:q4a', '3,0:q3a', '2,0:q2a', '1,0:q1a', '0,0:q0a']);
  assert.equal(w.most(), 4);
});

test('a square off the list is not begun, one under way is not handed over, and one that comes back is read again', async () => {
  const w = world(false);
  const named = w.far.named('g.1', [w.name(0, 0, 's0', row(8))]);
  w.waiting.shift()!.go();
  await named;
  w.far.want([0, 1, 2, 3, 4, 5].map((x) => [x, 0]));
  w.far.want([[7, 0]]);
  while (w.waiting.length) { w.waiting.shift()!.go(); await settled(); }
  assert.deepEqual(w.asked, ['s0', 'q0a', 'q1a', 'q2a', 'q3a', 'q7a']);
  assert.deepEqual(w.squares(), ['7,0:q7a']);
  w.far.want([]);
  w.far.want([[7, 0]]);
  while (w.waiting.length) { w.waiting.shift()!.go(); await settled(); }
  assert.deepEqual(w.squares(), ['7,0:q7a', '7,0:q7a']);
});

test('after a land edit the page is given the changed sheet, the changed squares\' numbers and the wanted one of them', async () => {
  const w = world();
  const one = w.name(0, 0, 's0', row(8)), two = w.name(1, 0, 's1', [[8, 0, 'q8a']]);
  await w.far.named('g.1', [one, two]);
  w.far.want([[0, 0], [1, 0], [8, 0]]);
  await settled();
  const before = w.asked.length;
  const squares = row(8);
  squares[1] = [1, 0, 'q1b']; squares[6] = [6, 0, 'q6b'];
  await w.far.named('g.1', [w.name(0, 0, 's0b', squares), two]);
  await settled();
  assert.deepEqual(w.asked.slice(before), ['s0b', 'q1b']);
  const last = w.told.filter((m) => m.t === 'sheets').at(-1)!;
  assert.deepEqual(last.sheets.map((s) => [s.x, s.hash, s.changed]), [[0, 's0b', [[1, 0], [6, 0]]]]);
  assert.deepEqual(w.squares().slice(-1), ['1,0:q1b']);
  // the same names again, as a page that takes a new copy reads them: nothing is asked for
  await w.far.named('g.1', [w.name(0, 0, 's0b', squares), two]);
  assert.equal(w.asked.length, before + 2);
  // ground taken away altogether
  await w.far.named('g.1', [two]);
  assert.deepEqual(w.told.at(-1), { t: 'sheets', ground: 'g.1', sheets: [], gone: [[0, 0]] });
});

test('a file that does not come is said, asked for again after 2, 4, 8, 16 and then every 30 s, and holds up no other', async () => {
  const w = world();
  w.absent.add('q0a');
  await w.far.named('g.1', [w.name(0, 0, 's0', row(8))]);
  w.far.want([[0, 0], [1, 0]]);
  await settled();
  assert.deepEqual(w.squares(), ['1,0:q1a']);
  const tries = () => w.asked.filter((h) => h === 'q0a').length;
  assert.equal(tries(), 1);
  for (const [ms, n] of [[1999, 1], [1, 2], [3999, 2], [1, 3], [8000, 4], [16_000, 5], [29_999, 5], [1, 6], [30_000, 7]] as const) {
    await w.pass(ms);
    assert.equal(tries(), n, `after ${ms} ms more`);
  }
  assert.deepEqual(w.told.filter((m) => m.t === 'late').map((m) => [m.what, m.x, m.z, m.tries, m.why])[0], ['square', 0, 0, 1, 'not there']);
  w.absent.delete('q0a');
  await w.pass(30_000);
  assert.deepEqual(w.squares(), ['1,0:q1a', '0,0:q0a']);
});

test('a sheet that is late does not keep the first picture, and its squares follow it', async () => {
  const w = world();
  w.absent.add('s0');
  w.far.want([[0, 0], [8, 0]]);
  await w.far.named('g.1', [w.name(0, 0, 's0', row(8)), w.name(1, 0, 's1', [[8, 0, 'q8a']])]);   // answers though one is not there
  await settled();
  assert.deepEqual(w.squares(), ['8,0:q8a']);
  assert.deepEqual(w.told.filter((m) => m.t === 'late').map((m) => [m.what, m.x, m.z]), [['sheet', 0, 0]]);
  w.absent.delete('s0');
  await w.pass(2000);
  assert.deepEqual(w.squares(), ['8,0:q8a', '0,0:q0a']);
});

test('a page nobody looks at asks for nothing until it is shown again', async () => {
  const w = world();
  await w.far.named('g.1', [w.name(0, 0, 's0', row(8))]);
  w.hide(true);
  w.far.want([[0, 0]]);
  await settled();
  assert.deepEqual(w.squares(), []);
  w.hide(false);
  await settled();
  assert.deepEqual(w.squares(), ['0,0:q0a']);
});
