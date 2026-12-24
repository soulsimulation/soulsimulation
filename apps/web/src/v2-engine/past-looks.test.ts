// #10158: looking back, a Soul with a look of its own wears the look it had then, under the page's id it has live: the record of a past
// body is read with its look (field 33), as the stream's is.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { V2Bridge } from './bridge.ts';
import { nodeRec } from './history-nodes.ts';
import { V2History } from './history.ts';
import type { Seeked } from './history-worker.ts';
import { lookBodyOf } from './take-bodies.ts';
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
