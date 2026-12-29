// #10158: looking back, a Soul with a look of its own wears the look it had then, under the page's id it has live: the record of a past
// body is read with its look (field 33), as the stream's is. And a Soul that has none wears the look its page makes up from the Soul's
// id, which the record says in the body's public link.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { V2Bridge } from './bridge.ts';
import { nodeRec, nodesOf } from './history-nodes.ts';
import { V2History } from './history.ts';
import type { Seeked } from './history-worker.ts';
import { lookBodyOf, seededLookOf } from './take-bodies.ts';
import { soulIdOf } from './bridge.ts';
import { DT, TICK_US } from './takes.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, S = 1_000_000, END = 12 * S, CHANGED = T0 + 5 * S + 630_000;
const id = (n: number) => [new Uint8Array(16), n], place = 'souls:place@1', kind = 'souls:body@1';
/** A node as the world's history has it. `look`: its own look's params. */
const raw = (n: number, k: string, parent: number | null, look?: object) => new Map<number, unknown>([[1, id(n)], [2, k], ...(parent === null ? [] : [[3, id(parent)]] as [number, unknown][]),
  [6, new Map<number, unknown>(look ? [[33, new TextEncoder().encode(JSON.stringify(look))]] : [])], [7, new Map<number, unknown>([[2, [n * S, 0, 0]], [3, [Q, 0, 0, 0]]])], [8, new Map([[1, T0]])]]);
const WOMAN = { preset: 'woman' }, PUNK = { preset: 'punk' };

/** Twelve seconds of three bodies: the first changes its look in the sixth, the second keeps its own, the third has none.
 *  `still`: nobody moves, so that change is all the record has; else the third takes a step every second. */
async function past(still: boolean) {
  (globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/history/' };
  const nodes = [raw(0, place, null), raw(1, kind, 0, WOMAN), raw(2, kind, 0, PUNK), raw(3, kind, 0)].map(nodeRec), after = nodeRec(raw(1, kind, 0, PUNK));
  const step = (at: number) => ({ at, nodes: [], removed: [], samples: [[nodes[3].id, nodes[0].id, null, at, 3 * S + at % 2, 0, 0]] as Seeked['samples'] });
  const transitions = [...Array.from({ length: still ? 0 : 11 }, (_, k) => step(T0 + (k + 1) * S)), { at: CHANGED, nodes: [after], removed: [], samples: [] }].sort((x, y) => x.at - y.at);
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    const s: Seeked = { seq: m.seq, at: m.at, start: T0, length: END, next: null, nodes, samples: [], timeline: { from: T0, transitions } };
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  return new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' }).chunks(T0 / TICK_US, (T0 + END - S) / TICK_US, 40);
}
type Change = [number, string, string, unknown];
/** Who a chunk draws, and in which body: by the page's id. */
const drawn = (c: { take: unknown }) => Object.fromEntries((c.take as { changes: Change[] }).changes.filter(([, , what]) => what === 'body').map(([, who, , body]) => [who, body]));
/** The same three on the live page, whose reader gives a body's look with its record. */
function live() {
  const bridge = new V2Bridge({ rulesVersion: 'test/1' }), body = (n: number, look?: object) => ({ ...nodeRec(raw(n, kind, 0)), ...(look ? { look: JSON.stringify(look) } : {}) });
  const give = (m: object) => bridge.receive(m as never);
  give({ t: 'snapshot', s: { nodes: [nodeRec(raw(0, place, null)), body(1, WOMAN), body(2, PUNK), body(3)], removed: [] } });
  for (let n = 0; n < 8; n++) give({ t: 'part', p: { number: n, from: T0 + n * S / 2, to: T0 + (n + 1) * S / 2, nodes: [], removed: [], samples: [] } });
  return bridge.view.takes.chunks;
}

for (const still of [false, true]) test(`a look back shows each Soul in its own look of that time, and under the id it has on the live page${still ? ', in a world where nothing else happens' : ''}`, async () => {
  const chunks = await past(still), now = live(), ids = Object.keys(drawn(now[0])), woman = lookBodyOf(JSON.stringify(WOMAN)), punk = lookBodyOf(JSON.stringify(PUNK));
  assert.ok(chunks.length >= 10 && ids.length >= 2 && woman && punk);
  assert.deepEqual(drawn(chunks[0]), drawn(now[0]), 'the first second: as the live page draws them');
  const [first, second] = ids; let before = 0, after = 0;
  for (const c of chunks) {
    const d = drawn(c) as Record<string, unknown>;
    assert.deepEqual(d[second], punk, `the second keeps its look at ${c.fromTick}`);
    // a second is drawn in one look, and made a moment after it: a new look may show from the second before it
    if (c.toTick * TICK_US <= CHANGED - S) { before++; assert.deepEqual(d[first], woman, `before the first changed, at ${c.fromTick}`); }
    if (c.fromTick * TICK_US >= CHANGED) { after++; assert.deepEqual(d[first], punk, `once it had changed, at ${c.fromTick}`); }
  }
  assert.ok(before >= 4 && after >= 3, `${before} seconds before, ${after} after`);
});

test('nobody walks in jerks for it: one who walks alone, a step written every 1.1 s, goes on evenly', async () => {
  const [w0, walker] = [raw(0, place, null), raw(1, kind, 0, WOMAN)].map(nodeRec), x = (at: number) => Math.round((at - T0) * 1.2);
  const steps = Array.from({ length: 10 }, (_, k) => T0 + (k + 1) * 1_100_000).map((at) => ({ at, nodes: [], removed: [], samples: [[walker.id, w0.id, null, at, x(at), 0, 0]] as Seeked['samples'] }));
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    const s: Seeked = { seq: m.seq, at: m.at, start: T0, length: END, next: null, nodes: [w0, walker], samples: [[walker.id, w0.id, null, T0, 0, 0, 0]], timeline: { from: T0, transitions: steps } };
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  const chunks = await new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' }).chunks(T0 / TICK_US, (T0 + 9 * S) / TICK_US, 40);
  let was: number | null = null, most = 0;
  for (const c of chunks) for (let k = 0; k <= c.toTick - c.fromTick; k++) {
    const p = Object.values(sampleTake(c.take as unknown as Take, k * DT).entities)[0].p[0];
    if (was !== null) most = Math.max(most, Math.abs(p - was)); was = p;
  }
  assert.ok(most < 0.1, `at 1.2 m/s: ${most.toFixed(2)} m in one tick`);
});

test('a Soul with no look of its own wears the one made up from its id, as on the live page, also one that arrives in the window; a figure that is no Soul stays the default person', async () => {
  (globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/history/' };
  const w = new Uint8Array(16).fill(7), everyone = new Map([[1, 1]]), some = new Map<number, unknown>([[1, 2], [2, id(9)]]), arrives = T0 + 4 * S + 500_000;
  const link = (body: number, soul: unknown, audience: unknown = everyone, type = 'souls:body-of@1') => [id(100 + body), new Map<number, unknown>([[1, type], [2, [id(body), soul]], [3, 0], [4, audience]])];
  // 1: a Soul; 2: a Soul that arrives; 3: a figure; 4: a Soul the record does not name to everyone; 5: a link of another kind; 6: two Souls named
  const bundle = new Map<number, unknown>([[5, new Map([[2, [link(1, [w, 1]), link(4, [w, 4], some), link(5, [w, 5], everyone, 'souls:member@1'), link(6, [w, 6]), link(6, [w, 7]), 'no link']]])],
    [6, new Map([[8, [new Map<number, unknown>([[2, arrives], [7, [new Map<number, unknown>([[1, 5], [2, id(102)], [3, 'souls:body-of@1'], [4, [id(2), [w, 2]]], [5, 0], [6, everyone]])]]])]]])]]);
  const read = nodesOf(bundle), soul = (n: number) => `soul-${'07'.repeat(16)}-${n}`, [w0, ...bodies] = [raw(0, place, null), ...[1, 2, 3, 4, 5, 6].map((n) => raw(n, kind, 0))].map(read);
  assert.deepEqual(bodies.map((n) => n.soul), [soul(1), soul(2), undefined, undefined, undefined, undefined]);
  // the other places a link can come in: with what was on its way as the window begins, and with an arrival from elsewhere
  const map = (o: object) => new Map<number, unknown>(Object.entries(o).map(([k, v]) => [Number(k), v])), made = (n: number, to: unknown) => map({ 1: 5, 2: id(110 + n), 3: 'souls:body-of@1', 4: [id(n), [w, n]], 5: 0, 6: to });
  const ways = map({ 6: map({ 8: [map({ 0: map({ 1: 1, 2: [], 3: [link(1, [w, 1]), link(2, [w, 2], some)] }) }), map({ 2: arrives, 9: map({ 1: 2, 2: id(60), 3: [made(3, everyone), made(4, some)] }) }), map({ 2: arrives, 7: [made(5, some)], 9: map({ 1: 1, 3: [made(6, everyone)] }) })] }) });
  assert.deepEqual([1, 2, 3, 4, 5, 6].map((n) => nodesOf(ways)(raw(n, kind, 0)).soul), [soul(1), undefined, soul(3), undefined, undefined, undefined]);
  assert.deepEqual([undefined, new Map(), new Map([[5, 1]])].map((b) => nodesOf(b)(raw(1, kind, 0)).soul), [undefined, undefined, undefined], 'a record that cannot be read names nobody');
  const worker = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    const s: Seeked = { seq: m.seq, at: m.at, start: T0, length: END, next: null, nodes: [w0, bodies[0], bodies[2]], samples: [], timeline: { from: T0, transitions: [{ at: arrives, nodes: [bodies[1]], removed: [], samples: [] }] } };
    queueMicrotask(() => worker.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  const chunks = await new V2History('/s/x/history/', () => worker as unknown as Worker, { rulesVersion: 'test/1' }).chunks(T0 / TICK_US, (T0 + 10 * S) / TICK_US, 40);
  const bridge = new V2Bridge({ rulesVersion: 'test/1' }), give = (m: object) => bridge.receive(m as never);
  give({ t: 'snapshot', s: { nodes: [w0, ...bodies.slice(0, 3)], removed: [] } });
  for (let n = 0; n < 8; n++) give({ t: 'part', p: { number: n, from: T0 + n * S / 2, to: T0 + (n + 1) * S / 2, nodes: [], removed: [], samples: [] } });
  const look = (n: number) => seededLookOf(soulIdOf(soul(n))), last = chunks.at(-1)!;
  assert.ok(look(1) && look(2)); assert.notDeepEqual(look(1), look(2));
  assert.deepEqual(Object.values(drawn(chunks[0])), [look(1)], 'from the very first second: the Soul in its look, the figure in none');
  assert.deepEqual(drawn(last), drawn(bridge.view.takes.chunks[0]), 'once the other has arrived: all as the live page draws them');
  assert.equal(Object.values(drawn(last)).length, 2);
});
