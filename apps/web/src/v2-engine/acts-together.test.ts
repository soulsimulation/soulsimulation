// #12191: who does something together is what the world's records say, not what the act is called: from the bytes to the take the camera reads.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { V2Bridge, entityOf } from './bridge.ts';
import { nodeRec } from './history-nodes.ts';
import { crewPairs } from './source/acts-together.ts';
import { nativeId } from './source/carry-fields.ts';
import type { NodeRec } from './source/source.ts';
import { TICK_US } from './takes.ts';

const Q = 2 ** 30, S = 1_000_000, T0 = 1_000_000_000_000, PLACE = 0, ACT = 50, MINE = 'town:lantern_waltz@aa';
const id = (n: number) => [new Uint8Array(16), n], name = (n: number) => nativeId(id(n));
const raw = (n: number, kind: string, fields: [number, unknown][] = []) => new Map<number, unknown>([[1, id(n)], [2, kind], ...(n === PLACE ? [] : [[3, id(PLACE)]] as [number, unknown][]),
  [6, new Map<number, unknown>(fields)], [7, new Map<number, unknown>([[2, [n * 700_000, 0, 0]], [3, [Q, 0, 0, 0]]])], [8, new Map([[1, T0]])]]);
const act = (kind: string, state: number, bodies: number[], pairs?: unknown) => nodeRec(raw(ACT, kind, [[2, state], [4, bodies.map((b) => ['town:partner', id(b), id(b + 10), id(b + 20), id(b + 30)])], ...(pairs ? [[5, pairs]] as [number, unknown][] : [])]));
/** What each of `bodies` does together with others, second by second, as the page reads it. */
function told(bodies: number[], parts: Record<number, { nodes?: NodeRec[]; removed?: string[] }>) {
  const bridge = new V2Bridge({ rulesVersion: 'test/1' }), give = (m: object) => bridge.receive(m as never);
  give({ t: 'snapshot', s: { nodes: [nodeRec(raw(PLACE, 'souls:place@1')), ...bodies.map((b) => ({ ...nodeRec(raw(b, 'souls:body@1')), soul: `soul-${'00'.repeat(16)}-${b + 100}` }))], removed: [] } });
  for (let s = 0; s < 10; s += 0.5) give({ t: 'part', p: { number: s * 2, from: T0 + s * S, to: T0 + (s + 0.5) * S, nodes: [], removed: [], samples: [], ...parts[s] } });
  return (s: number) => {
    const tick = (T0 + s * S) / TICK_US, c = [...(bridge.view.takes.chunks as unknown as { take: Take; fromTick: number; toTick: number }[])].reverse().find((x) => x.fromTick <= tick && tick < x.toTick)!; assert.ok(c, `a take holds ${s} s`);
    const e = sampleTake(c.take, (T0 + s * S - c.fromTick * TICK_US) / S).entities as unknown as Record<string, { state?: { together?: string } }>;
    return bodies.map((b) => Object.entries(e).find(([k]) => k.startsWith(entityOf(name(b))))?.[1].state?.together ?? null);
  };
}

test('an act by any name: its Souls share one word from its start to its end, not while it is only proposed', () => {
  const at = told([1, 2, 3], { 0: { nodes: [act(MINE, 1, [1, 2])] }, 3: { nodes: [act(MINE, 2, [1, 2])] }, 7: { removed: [name(ACT)] } });
  assert.deepEqual(at(1), [null, null, null], 'proposed');
  assert.deepEqual(at(5), [name(ACT), name(ACT), null]);
  assert.deepEqual(at(9), [null, null, null], 'over');
});

test('where the act stands its Souls in pairs, partners share a word, not neighbours; a free place is nobody\'s partner', () => {
  const [a, b, c, d, e] = told([1, 2, 3, 4, 5], { 1: { nodes: [act(MINE, 2, [1, 2, 3, 4, 5], [[id(1), id(3)], [id(2), id(4)], [id(5), 0]])] } })(5);
  assert.ok(a && b && a === c && b === d && a !== b, [a, b, c, d].join()); assert.equal(e, null);
  assert.equal(crewPairs(2), undefined, 'an older crew has a number there'); assert.equal(crewPairs([[id(1)]]), undefined);
});

test('one alone in an act, and a talk, are no joint act', () => {
  assert.deepEqual(told([1, 2], { 1: { nodes: [act(MINE, 2, [1])] } })(5), [null, null]);
  assert.deepEqual(told([1, 2], { 1: { nodes: [act('souls:conversation@1', 2, [1, 2])] } })(5), [null, null]);
});

test('a thing with roles: whoever has one plays there with the others; the kind says what its roles are, also when its entry comes later', () => {
  const kind = 'town:marbles@aa', entry = new TextEncoder().encode(JSON.stringify({ roles: { red: {}, blue: {} } }));
  const game = { ...nodeRec(raw(60, kind)), links: [['town:red', name(101)], ['town:blue', name(2)], ['town:looked_at', name(3)], ['souls:owns', name(3)]] as [string, string][] };
  const at = told([1, 2, 3], { 1: { nodes: [game] }, 4: { nodes: [{ ...nodeRec(raw(61, 'souls:kind@1')), defines: kind, entry }] } });
  assert.deepEqual(at(2.5), [null, null, null], 'nothing is known of the kind yet');
  assert.deepEqual(at(7), [name(60), name(60), null], 'a link may name the Soul or the body');
});
