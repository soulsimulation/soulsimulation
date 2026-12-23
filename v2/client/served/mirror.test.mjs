// The copy the served tests keep beside a daemon's (`mirror.mjs`) meets the daemon's at each turn, from its frames
// alone. The daemon here is the pinned client's own keeper over a `wire.Copy`, answered from a small world's records.
import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { pinnedClient } from '../test/compat/pinned/source.mjs';
import { mirrorOf } from './mirror.mjs';

const client = await pinnedClient();
const { Keep } = await client.module('sync/keep.mjs');
const { belowOf, encode, hashOf } = await client.module('sync/apply.mjs');
const { decode, idText, sequenceOf } = await client.module('brief/copy.mjs');
const pkg = process.env.SOULS_REPLICA_PKG ?? resolve(dirname(fileURLToPath(import.meta.url)), '../../target/wasm-load/pkg');
const wire = await import(pathToFileURL(join(pkg, 'replica.js')).href);
wire.initSync({ module: readFileSync(join(pkg, 'replica_bg.wasm')) });

const S = Uint8Array.from(Buffer.alloc(16, 0x2b)), SOUL = Uint8Array.from(Buffer.alloc(16, 0x5a)), PUBLIC = new Map([[1, 1]]);
const hex = (b) => Buffer.from(b).toString('hex');
const pose = (frame, x) => new Map([[1, frame], [2, [x, 0, 0]], [3, [1_000_000, 0, 0, 0]], [4, new Map([[1, 1]])]]);

/** A world's records at `seq`: a root over two rooms of three bodies each, body k's field 20 being `fields[k]`. */
function world(seq, fields) {
  const records = new Map();
  const put = (m) => { const b = encode(m), h = hashOf(m, b); records.set(hex(h), b); return h; };
  const rooms = [2, 3].map((r) => put(new Map([[1, [S, r]], [2, 'souls:room'], [3, [S, 1]], [5, PUBLIC], [6, new Map()], [7, pose([[S, 1]], 0)], [9, []],
    [10, [0, 1, 2].map((k) => k + (r - 2) * 3).map((k) => put(new Map([[1, [SOUL, 100 + k]], [2, 'souls:body'], [3, [S, r]], [5, PUBLIC], [6, new Map([[20, fields[k]]])], [7, pose([[S, r]], k * 1000)], [9, []]])))]])));
  const root = put(new Map([[1, [S, 1]], [2, 'souls:place'], [5, PUBLIC], [6, new Map([[3, 'Eden']])], [9, []], [10, rooms]]));
  const version = [Uint8Array.from(Buffer.alloc(16, 1)), [S, 0], 1, seq];
  return { seq, records, root: hex(root), hashes: (n) => encode(new Map([[1, version], [20, n], [21, [root]], [25, [[S, 1]]]])) };
}

/** A daemon signed in, with a mirror beside it that is shown each frame that goes by. */
function daemon() {
  const copy = new wire.Copy(), held = new wire.Copy(), out = [];
  let version = null, n = 0;
  const mirror = mirrorOf({ copy: held, Keep, encode, belowOf, decode, idText, sequenceOf });
  const send = (m) => { mirror.ask(m); out.push(m); return m.get(20); };
  const from = (w, m) => (m.has(22) ? encode(new Map([[20, m.get(20)], [22, m.get(22).map((h) => w.records.get(hex(h)))]])) : w.hashes(m.get(20)));
  const get = (w, m) => { const b = from(w, m); assert.ok(mirror.answer(decode(b), b)); return b; };
  const keep = new Keep({ copy, version: () => sequenceOf(version), canAsk: () => true, near: { took() {},
    askRoots: () => send(new Map([[20, ++n], [21, []]])), ask: (hs) => send(new Map([[20, ++n], [22, hs.map((h) => Uint8Array.from(Buffer.from(h, 'hex')))]])) } });
  keep.signedIn(); mirror.signedIn();
  return {
    mirror, keep,
    together: () => mirror.at(JSON.parse(copy.roots())), root: () => Object.values(JSON.parse(copy.roots()))[0],
    /** The whole copy compared with world `w`; `during` runs once its hashes have come. */
    compare(w, during = () => {}) {
      keep.begin(null);
      const roots = get(w, (send(new Map([[20, ++n], [21, []]])), out.at(-1)));
      during();
      const at = copy.onHashes(roots);
      for (;;) { const ask = copy.next(BigInt(++n)); if (!ask.length) break; const m = decode(ask); send(m); copy.onRecords(get(w, m)); }
      const done = JSON.parse(copy.finish());
      version = at;
      keep.compared({ hashes: roots, done });
    },
    /** Bodies `ks` come near; the daemon fetches them from world `w`, unless its answer is `early`. */
    near(w, ks) {
      const item = new Map([[1, 2], [2, ks.map((k) => [SOUL, 100 + k])]]);
      keep.item(2, item); mirror.item(2, item);
      const from0 = out.length;
      keep.fetchNear();
      for (let k = from0; k < out.length; k++) keep.nearAnswer(out[k].get(20), false, get(w, out[k]));
    },
    /** Entry `seq`: body `k`'s field 20 set to `v`. */
    entry(seq, k, v) {
      const raw = new Map([[1, seq], [6, [SOUL, 100]], [7, [new Map([[1, 4], [2, [SOUL, 100 + k]], [3, 20], [4, v]])]]]);
      keep.entry(raw, { seq, changes: 1 }); mirror.item(1, new Map([[1, 1]]), raw, { seq, changes: 1 });
    },
  };
}

test('a body fetched alone, while more of the world differs: the copies meet then, after each entry, and at the next compare', () => {
  const d = daemon();
  d.compare(world(40, [0, 1, 2, 3, 4, 5]));
  assert.ok(d.together());
  // Body 1 changed while away, and so did body 4, which the daemon does not know of and does not ask for.
  const w = world(41, [0, 11, 2, 3, 14, 5]);
  d.near(w, [1]);
  assert.equal(d.keep.counts.near, 1);
  assert.notEqual(d.root(), w.root, 'the daemon has the one body, not the world\'s copy');
  assert.ok(d.together());
  d.entry(41, 2, 22);
  assert.ok(d.together(), 'an entry applied since');
  const after = world(42, [0, 11, 22, 3, 14, 5]);
  d.compare(after);
  assert.equal(d.root(), after.root);
  assert.ok(d.together(), 'compared, though the daemon asked for nothing of what it had applied');
});

test('a fetch answered too early is asked again, and the entries heard meanwhile are applied', () => {
  const d = daemon();
  d.compare(world(40, [0, 1, 2, 3, 4, 5]));
  d.entry(44, 0, 10);
  d.near(world(41, [0, 11, 2, 3, 14, 5]), [1]); // the world's seal lags the stream
  assert.equal(d.keep.counts.near, 0);
  d.entry(45, 2, 22);
  const w = world(46, [10, 11, 22, 3, 14, 5]);
  d.near(w, []);
  assert.equal(d.keep.counts.near, 1);
  assert.ok(d.together());
  d.compare(w);
  assert.ok(d.together() && d.root() === w.root);
});

test('an entry heard during a compare whose hashes are from before it is in both copies after', () => {
  const d = daemon();
  d.compare(world(40, [0, 1, 2, 3, 4, 5]));
  d.compare(world(41, [0, 1, 2, 3, 14, 5]), () => d.entry(41, 0, 10));
  assert.equal(d.root(), world(42, [10, 1, 2, 3, 14, 5]).root);
  assert.ok(d.together());
});

test('a copy that differs from the daemon\'s is told', () => {
  const d = daemon();
  d.compare(world(40, [0, 1, 2, 3, 4, 5]));
  d.keep.entry(new Map([[1, 40], [6, [SOUL, 100]], [7, [new Map([[1, 4], [2, [SOUL, 101]], [3, 20], [4, 9]])]]]), { seq: 40, changes: 1 });
  assert.ok(!d.together());
});
