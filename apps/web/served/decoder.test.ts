// The page's stream reader on the engine's real decoder (the replica's WASM build), against streams made here byte by
// byte: what the reader's other tests give a stand-in for. #3639: a thing whose frame the public may not know, and a
// world that goes over to generations while a page is open; #3603: where a thing on a course is; #11615: an intent's bytes.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { decode, encode } from 'cborg';
import { coursePlaces } from '../src/v2-engine/course-samples.ts';
import { readStream, replica, serve, sleep } from './world.ts';

const m = (rows: [number, unknown][]) => new Map<number, unknown>(rows);
const sha = (v: Uint8Array) => new Uint8Array(createHash('sha256').update(v).digest());
const id = (n: number) => [new Uint8Array(16).fill(n), 0] as const;
const hash = (label: string, bytes: Uint8Array) => new Uint8Array([18, 32, ...sha(new Uint8Array([...encode(label), ...bytes]))]);
const root = id(11), hidden = id(12), child = id(13), transfer = id(14);
const publicAudience = m([[1, 1]]);
const rootKind = 'eden:world@1220e1771ee3471091196ed3afb3796e05602c106a5e95aae791d1d5ba0ba5c01b86';
const childKind = 'souls:body@1220ee1ad75a34f067112ef6d2a095fe5bd3e121a75611a1a95ba85198efcb131cb2';
const pose = (parent: unknown) => m([[1, [parent]], [2, [123, 0, 456]], [3, [1 << 30, 0, 0, 0]], [4, m([[1, 1], [2, parent], [3, 0]])]]);
const local = (parent: unknown) => { const p = pose(parent); p.delete(1); return p; };
const node = (parent: unknown) => m([[1, childKind], [2, parent], [4, publicAudience], [5, m([])], [6, local(parent)]]);
const rootNode = m([[1, rootKind], [4, publicAudience], [5, m([])]]);
const state = (next: number, parent: unknown) => m([[1, next], [2, [[root, rootNode], [child, node(parent)]]], [3, []], [4, []], [6, []], [7, []], [8, []], [9, []]]);
// Use the current canonical fixture's schema; a stand-in build hash is sufficient for this consumer unit case.
const schemaHex = readFileSync(new URL('../../../v2/crates/replica/fixtures/effects/header.diag', import.meta.url), 'utf8').match(/^\s*2: h'([0-9a-f]+)'/m)?.[1];
assert.ok(schemaHex, 'the authoritative effects fixture names its schema');
const schema = new Uint8Array(Buffer.from(schemaHex, 'hex'));
const header = encode(m([[1, new Uint8Array([18, 32, ...new Uint8Array(32)])], [2, schema], [3, root[0]], [4, root], [5, 1], [6, [rootKind, childKind]], [7, []]]));
const headerHash = hash('souls/header/1', header);
const before = state(10, hidden), after = state(12, root);
const baseline = encode(m([[1, 1], [2, headerHash], [3, before], [4, 4]]));
const baselineHash = sha(baseline), generation = Buffer.from(baselineHash).toString('hex');
const effect = (seq: number, at: number, owner: unknown, body: unknown) => m([[1, seq], [2, at], [3, m([[1, 3]])], [4, m([[1, 3]])], [5, publicAudience], [6, owner], [9, body]]);
const raw = encode(m([[1, headerHash], [2, [
  effect(10, 0, hidden, m([[1, 1], [2, transfer], [3, child], [4, root[0]], [5, root], [6, pose(root)]])),
  effect(11, 1, root, m([[1, 2], [2, transfer]])),
]]]));
const variable = (n: number) => { const out: number[] = []; do { const b = n & 127; n = Math.floor(n / 128); out.push(b | (n ? 128 : 0)); } while (n); return out; };
const packed = new Uint8Array([...variable(raw.length), ...variable(raw.length), ...raw, 0]);
const context = encode(m([[1, 1], [2, baselineHash], [3, sha(encode(before))], [4, sha(encode(after))], [5, m([[1, 12], [2, [[child, node(root)]]]])], [6, 5], [7, []], [8, [[root, 12], [child, 12]]]]));
const part = encode(m([[1, 0], [2, 0], [3, 500_000], [4, 10], [5, 2], [6, packed], [7, sha(encode(after))], [10, context]]));
const pointer = (newest: boolean) => encode(m([...(newest ? [[1, 0] as [number, unknown]] : []), [2, 500_000], [3, headerHash], ...(newest ? [[4, 500_000] as [number, unknown]] : []), [5, 0], [6, 0], [8, baselineHash]]));
const until = async (f: () => boolean, ms = 5000) => { for (const end = Date.now() + ms; !f() && Date.now() < end;) await sleep(10); };
const key = (n: readonly [Uint8Array, number]) => `${Buffer.from(n[0]).toString('hex')}.${n[1]}`;

test('public WASM keeps an opaque frame queryable; the reader draws it only after the real transfer resolves its frame', async () => {
  const player = replica.StreamPlayer.fromBaseline(header, baseline);
  const query = (which: number, arg: unknown) => decode(player.query(encode(m([[1, which], [2, arg]]))), { useMaps: true });
  assert.deepEqual((query(1, child) as Map<number, unknown>).get(3), hidden);
  assert.throws(() => query(1, hidden), /node-missing/);
  assert.throws(() => query(4, child), /frame-unavailable/);
  for (const [which, arg] of [[2, root], [3, root], [5, 0], [6, root]] as const) query(which, arg);
  assert.equal(JSON.parse(player.play(part)).version, 12);
  assert.deepEqual((query(1, child) as Map<number, unknown>).get(3), root);
  assert.deepEqual(query(4, child), [child, root]);
  player.free();

  const base = 'https://stream.example.invalid/root/', g = new URL(`g/${generation}/`, base).href;
  let written = false;
  serve((url) => url.href === `${base}pointer` ? new Response(pointer(written))
    : url.pathname.endsWith(`/headers/${Buffer.from(headerHash).toString('hex')}`) ? new Response(header)
    : url.href === `${g}baseline` ? new Response(baseline)
    : url.href === `${g}baseline.text` || url.href === `${g}0.text` ? new Response(encode([]))
    : written && url.href === `${g}0` ? new Response(part) : null);
  const page = await readStream(base);
  await until(() => page.snapshots.length > 0);
  assert.deepEqual([page.errors, page.snapshots.length, page.parts.length], [[], 1, 0]);
  assert.ok(!('from' in page.snapshots[0]!) && !('to' in page.snapshots[0]!), 'a baseline makes up no time from the pointer');
  assert.deepEqual(page.snapshots[0]!.nodes.map((n) => n.id), [key(root)], 'the child whose frame is not known is not drawn at an invented one');
  written = true;
  await until(() => page.parts.length > 0);
  assert.deepEqual([page.errors, page.parts.length, page.parts[0]?.from, page.parts[0]?.to, page.parts[0]?.hash], [[], 1, 0, 500_000, true]);
  assert.equal(page.parts[0]!.nodes.find((n) => n.id === key(child))?.parent, key(root));

  // a page that opens now: the pointer names the part already, and the baseline still makes up no time from it
  const later = await readStream(base);
  await until(() => later.parts.length > 0);
  assert.deepEqual([later.errors, later.snapshots.length, later.parts.length, later.parts[0]?.from, later.parts[0]?.to], [[], 1, 1, 0, 500_000]);
  assert.ok(!('from' in later.snapshots[0]!) && !('to' in later.snapshots[0]!), 'nor one that opens with the part written');
  assert.deepEqual(later.snapshots[0]!.nodes.map((n) => n.id), [key(root)]);
});

test('an open reader of a stream from before generations plays its last part once, then goes over to the baseline that matches it', async () => {
  const placeKind = 'souls:place@122000b30799a02576f5eb1e24e91387f425ab9cb7b479f02e700e76e6bf620baa63';
  const h = decode(header, { useMaps: true }) as Map<number, unknown>;
  h.set(6, [placeKind]); const oldHeader = encode(h), oldHash = hash('souls/header/1', oldHeader);
  const change = m([[1, 4], [2, root], [3, 77], [4, 7]]);
  const e = effect(0, 0, root, m([])); e.delete(9); e.set(7, [change]);
  const source = encode(m([[1, oldHash], [2, [e]]]));
  const oldPart = encode(m([[1, 0], [2, 0], [3, 500_000], [4, 0], [5, 1], [6, new Uint8Array([...variable(source.length), ...variable(source.length), ...source, 0])]]));
  const projected = m([[1, 1], [2, [[root, m([[1, placeKind], [4, publicAudience], [5, m([[77, 7]])]])]]], [3, []], [4, []], [6, []], [7, []], [8, []], [9, []]]);
  const baseBytes = encode(m([[1, 1], [2, oldHash], [3, projected], [4, 0]]));
  const baseHash = sha(baseBytes), gen = Buffer.from(baseHash).toString('hex');
  const legacy = new replica.StreamPlayer(oldHeader); legacy.play(oldPart);
  assert.equal(legacy.publicHash(), Buffer.from(sha(encode(projected))).toString('hex'));
  const initial = encode(m([[2, 500_000], [3, oldHash], [5, 0], [6, 0]]));
  const successor = encode(m([[2, 500_000], [3, oldHash], [5, 0], [6, 0], [8, baseHash], [9, [1, 1, sha(encode(projected))]]]));
  let pointers = 0, oldReads = 0;
  const base = 'https://stream.example.invalid/legacy/';
  serve((url) => {
    if (url.href === `${base}pointer`) return new Response(++pointers === 1 ? initial : successor);
    if (url.pathname.endsWith(`/headers/${Buffer.from(oldHash).toString('hex')}`)) return new Response(oldHeader);
    if (url.href === `${base}0`) { oldReads++; return new Response(oldPart); }
    if (url.href === new URL(`g/${gen}/baseline`, base).href) return new Response(baseBytes);
    return url.pathname.endsWith('.text') ? new Response(encode([])) : null;
  });
  const page = await readStream(base);
  await until(() => page.snapshots.length > 0);
  await until(() => pointers > 4); // and looks on
  assert.deepEqual([page.errors, page.parts.length, page.snapshots.length, oldReads], [[], 1, 1, 1], 'each once: no part and no baseline is played again');
  assert.ok(!('from' in page.snapshots[0]!) && !('to' in page.snapshots[0]!) && !('samples' in page.snapshots[0]!), 'a baseline moves no time on and makes up no motion');
  legacy.free();
});

test('courseAt gives the place and velocity on the course at a world time, and the page its places from there', () => {
  const S = 1_000_000, M = 1_000_000;
  // a loop on the water: 2 s at the landing (0, 0, 0), then 10 m east at 1 m/s and back; it starts at world 100 s
  const loop = encode(m([[1, [[[0, 0, 0], 2 * S], [[10 * M, 0, 0], 0]]], [2, 1], [3, 1 * M], [4, 100 * S], [5, 30 * S]]));
  const at = (s: number) => replica.courseAt(loop, BigInt(s * S)) as BigInt64Array;
  assert.ok(at(107) instanceof BigInt64Array, 'whole units');
  assert.deepEqual(Array.from(at(107), Number), [5 * M, 0, 0, 1 * M, 0, 0], '2 s at the landing, then 5 s east');
  assert.deepEqual(Array.from(at(117), Number), [5 * M, 0, 0, -1 * M, 0, 0], '2 and 10 s out, 5 s back');
  assert.throws(() => at(50), /before-track-start/);
  assert.throws(() => replica.courseAt(encode(7), 0n), /schedule-malformed/);
  const places = coursePlaces(replica.courseAt, [{ id: 'punt', course: loop }, { id: 'bad', course: encode(7) }], 106 * S, 108 * S, S);
  assert.deepEqual(places, { punt: [106 * S, 4 * M, 0, 0, 107 * S, 5 * M, 0, 0, 108 * S, 6 * M, 0, 0] });
});

test('#11615: an intent carries bytes as {"hex"}, also none of them: a join with a look and no body', () => {
  const params = JSON.stringify({ 3: { 23: '{}' }, 4: { hex: '' }, 5: { hex: '0aff' } });
  const sent = (p: string) => decode(replica.wireIntent(new Uint8Array(16), 1n, 'life:join', 1n, new Uint8Array(), 1n, '', 'Ada', undefined, p), { useMaps: true }) as Map<number, Map<number, unknown>>;
  const got = sent(params).get(4)!;
  assert.deepEqual([got.get(3), got.get(4), got.get(5)], [new Map([[23, new TextEncoder().encode('{}')]]), new Uint8Array(), new Uint8Array([10, 255])]);
  assert.throws(() => sent('{"4":{"hex":"0"}}'), /param-unsupported/);
});
