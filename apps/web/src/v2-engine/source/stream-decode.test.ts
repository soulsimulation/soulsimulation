// The stream worker reads everything with the page's own decoder (profile.ts), where it carried the cborg library before.
// Held to that library here, over a small sample of a real stream of the town (`worlds/templates/hello-hamlet.json`):
// six parts, their words, and the replica's answers to them (its events, what changed, the changed nodes).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { decode as library, encode as write } from 'cborg';
import { decode } from './profile.ts';
import { unpack } from './sound-record.ts';

type Entry = { part: string; words: string; events: string; changed: string; nodes: string };
const sample = JSON.parse(readFileSync(new URL('./town-stream.sample.json', import.meta.url), 'utf8')) as Entry[];
const plain = (b: Uint8Array) => Uint8Array.from(b);
const before = (b: Uint8Array): unknown => library(b, { useMaps: true });
/** Every file and answer of the sample, and what is packed inside each part. */
const all: [string, Uint8Array][] = sample.flatMap((e, n) => {
  const rows = Object.entries(e).map(([k, v]): [string, Uint8Array] => [`${n} ${k}`, plain(Buffer.from(v, 'base64'))]);
  return [...rows, [`${n} inside`, unpack((before(rows[0][1]) as Map<number, unknown>).get(6) as Uint8Array)] as [string, Uint8Array]];
});
/** Maps as lists of their pairs: a deep comparison passes over the order of a map's keys, and the page goes through them. */
const ordered = (v: unknown): unknown => (v instanceof Map ? [...v].map(([k, x]) => [k, ordered(x)]) : Array.isArray(v) ? v.map(ordered) : v);
const strings = (v: unknown, out: Uint8Array[] = []): Uint8Array[] => {
  if (v instanceof Uint8Array) out.push(v); else if (Array.isArray(v)) for (const x of v) strings(x, out);
  else if (v instanceof Map) for (const [k, x] of v) { strings(k, out); strings(x, out); }
  return out;
};

test('a real stream reads to the same values as before, in the same order', () => {
  assert.equal(all.length, 36);
  for (const [what, bytes] of all) {
    assert.deepStrictEqual(decode(bytes), before(bytes), what);
    assert.deepStrictEqual(ordered(decode(bytes)), ordered(before(bytes)), `${what}, in order`);
  }
});

test('a file cut off anywhere is refused as before, never read by half', () => {
  for (const [what, bytes] of all) for (let k = 0; k < bytes.length; k += bytes.length > 400 ? 37 : 1) {
    assert.throws(() => before(bytes.subarray(0, k)), Error, `${what} at ${k}, the library`);
    assert.throws(() => decode(bytes.subarray(0, k)), Error, `${what} at ${k}`);
  }
});

test('a file with one byte changed reads as before, or is refused; it is never read as something else', () => {
  let alike = 0, refused = 0, stricter = 0;
  for (const [what, bytes] of all) for (let k = 0; k < bytes.length; k += 13) {
    const bad = plain(bytes); bad[k] ^= 1 << (k % 8);
    let own: unknown, was: unknown, ownRefused = false, wasRefused = false;
    try { own = decode(bad); } catch { ownRefused = true; }
    try { was = before(bad); } catch { wasRefused = true; }
    if (ownRefused) { refused++; if (!wasRefused) stricter++; continue; }
    assert.ok(!wasRefused, `${what} at ${k}: refused before, so refused now`);
    assert.deepStrictEqual(own, was, `${what} at ${k}`); alike++;
  }
  assert.ok(alike > 100 && refused > 100, `${alike} alike, ${refused} refused`);
  assert.ok(stricter < refused / 2, `${stricter} the library read: text that is not UTF-8, null, true, a float or an open-ended list`);
});

// What the library read and this decoder refuses. The engine writes none of it (v2/docs/encoding.md), and its own reader,
// which has every file first, refuses it too.
test('what the engine never writes is refused, where the library read it', () => {
  for (const [hex, was] of [['62ff41', '\ufffdA'], ['63eda080', '\ufffd\ufffd\ufffd'], ['f6', null], ['a101f6', new Map([[1, null]])], ['f5', true], ['f93c00', 1], ['9f01ff', [1]]] as [string, unknown][]) {
    const bytes = plain(Buffer.from(hex, 'hex'));
    assert.deepStrictEqual(before(bytes), was, hex);
    assert.throws(() => decode(bytes), Error, hex);
  }
  const none = decode(plain(write(new Map([[1, 0]])))) as Map<number, unknown>;
  assert.equal(none.has(2), false); assert.equal(none.get(2), undefined, 'what is not there is absent, not null');
});

test('byte strings are copies of their own: one can be handed over alone, and none keeps its file', () => {
  for (const [what, bytes] of all) for (const s of strings(decode(bytes))) {
    assert.notEqual(s.buffer, bytes.buffer, what);
    assert.equal(s.buffer.byteLength, s.length, `${what}: it keeps no more than itself`);
  }
  const file = plain(write([new Uint8Array(4000).fill(1), new Uint8Array(4000).fill(2)]));
  const [one, two] = decode(file) as [Uint8Array, Uint8Array];
  const given = structuredClone(one, { transfer: [one.buffer as ArrayBuffer] });
  assert.equal(given.length, 4000); assert.equal(one.length, 0, 'handed over');
  assert.ok(two.length === 4000 && two.every((x) => x === 2), 'its neighbour stays');
  assert.equal(file.length, 8007, 'and the file');
});
