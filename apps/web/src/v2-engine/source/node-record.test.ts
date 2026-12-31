// One reader for a node's record (node-record.ts): what the live page reads of a thing, a look back reads too, or says why not.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { LEFT_OUT, nodeRec } from '../history-nodes.ts';
import { nodeRecord } from './node-record.ts';

const id = (n: number) => [new Uint8Array(16).fill(n), n], words = (n: number) => new Map([[21, id(n)]]), Q = 1 << 30, say = (x: string) => new TextEncoder().encode(x);
const raw = (fields: [number, unknown][]) => new Map<number, unknown>([[1, id(1)], [2, 'test:thing@1'], [3, id(0)], [7, new Map<number, unknown>([[2, [1, 2, 3]], [3, [Q, 0, 0, 0]]])], [8, new Map([[1, 5]])], [6, new Map(fields)]]);
/** A thing with something in each field that is read, as the importer or a creator writes them. */
const FULL: [number, unknown][] = [[1, say('chair-1')], [2, say('chair@1')], [19, say('{"tall":2}')], [102, [[say('own@1'), say('{}')]]], [103, 'souls:grass'], [12, [[0, 0, 500, 100]]],
  [21, [[['link', 8], 'eden:stairs', ['f', 1], 900, 0, 2010, [[-1250, 0], [1250, 0]]]]], [22, [['link', 1, 10, 20, 0, 900, 2000]]], [20, 'eden:extent'], [24, 32], [25, [[0, 0, say('h'), say('m')]]],
  [30, words(2)], [31, words(3)], [80, new Map([[1, 1]])], [88, new Map([[0, new Map([[1, 1]])]])], [32, say('b')], [33, say('{}')], [4, words(4)], [101, words(5)], [106, words(6)], [107, [id(7), 2]], [108, [0, 0, 0, 1, 1, 1]]];

test('a look back reads of a thing what the live page reads, but for what is left out with a reason', () => {
  const live = nodeRecord(raw(FULL)) as Record<string, unknown>, past = nodeRec(raw(FULL)) as unknown as Record<string, unknown>;
  const less = Object.keys(live).filter((k) => !(k in past)).sort();
  assert.deepEqual(less, ['aliases', 'bounds', 'creatorNamed', 'description', 'doorways', 'groundPalette', 'name', 'partBox', 'placeIn', 'placeName', 'solids', 'texts', 'tileSize', 'tiles', 'ways', 'what'],
    'a field read live and not looking back: read it in both (node-record.ts), or name its row in LEFT_OUT with the reason, and here');
  for (const k of Object.keys(past)) assert.deepEqual(past[k], live[k], k);
  assert.ok(Object.values(LEFT_OUT).every((why) => why.length > 5));
});

test('neither reader reads a field of a node beside the one they share', () => {
  for (const [file, from] of [['./worker.ts', 'function nodeRec('], ['../history-nodes.ts', 'export const nodeRec =']] as const) {
    const src = readFileSync(new URL(file, import.meta.url), 'utf8'), at = src.indexOf(from); assert.ok(at > 0, file);
    const body = src.slice(at, src.indexOf('\n\n', at)); assert.match(body, /nodeRecord\(v/); assert.doesNotMatch(body, /v\.get\(6\)|\bf\.(get|has)\(/, `${file}: a field of a node is read in node-record.ts`);
  }
});

test('#11615: a worn body taken off leaves no bytes, which is no body; its look is read', () => {
  const read = (worn: Uint8Array) => nodeRecord(raw([[32, worn], [33, say('{}')]]));
  assert.equal(read(new Uint8Array(32).fill(7)).body, '07'.repeat(32));
  const off = read(new Uint8Array()) as { body?: string; look?: string };
  assert.deepEqual([off.body, off.look], [undefined, '{}']);
});

test("a thing whose numbers an undo took back is read as one that never had any (#11801)", () => {
  const having = (text: string) => { const all = raw(FULL); (all.get(6) as Map<number, unknown>).set(19, new TextEncoder().encode(text)); return nodeRecord(all) as { params?: unknown }; };
  assert.deepEqual(having('{"sx":1.35}').params, { sx: 1.35 });
  assert.equal('params' in having('{}'), false);
});
