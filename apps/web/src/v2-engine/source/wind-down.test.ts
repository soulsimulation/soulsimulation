// #10989: what a body's own record says of its wind-down, read by the live page and by the past, and in the page's list.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { V2Bridge } from '../bridge.ts';
import { nodeRec } from '../history-nodes.ts';
import type { NodeRec } from './source.ts';
import { windDownOf } from './wind-down.ts';

const Q = 2 ** 30, S = 1e6, field = (v: unknown) => windDownOf(new Map([[171, v]]));

test('the field is read as the engine writes it; a state it does not know is awake, anything else says nothing', () => {
  assert.deepEqual([[0, 5], [1, 5], [2, 5n], [3, 5], [7, 5]].map(field), ['awake', 'idle', 'zombie', 'asleep', 'awake'].map((word) => ({ at: 5, word })));
  assert.deepEqual([undefined, 3, [3], [3, 5, 6], ['asleep', 5], [3, 'x']].map(field), Array(6).fill(undefined));
  const id = (n: number) => [new Uint8Array(16).fill(1), n], rec = (f: [number, unknown][]) => nodeRec(new Map<number, unknown>([[1, id(9)], [2, 'souls:humanoid@1'], [6, new Map(f)]]));
  assert.deepEqual(rec([[171, [3, 5]]]).windDown, { at: 5, word: 'asleep' });
  assert.equal('windDown' in rec([]), false);
});

const root = { id: 'w.0', kind: 'souls:world@1', parent: null, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null, soul: null } as unknown as NodeRec;
const body = (windDown?: NodeRec['windDown'], id = 'b.1') => ({ ...root, id, kind: 'souls:humanoid@1', parent: 'w.0', soul: `soul-${id}`, ...(windDown ? { windDown } : {}) }) as NodeRec;
function page() {
  const b = new V2Bridge({ rulesVersion: 'test/1' } as never);
  let n = 0;
  return {
    picture: (...nodes: NodeRec[]) => b.receive({ t: 'snapshot', s: { nodes: [root, ...nodes], removed: [] } } as never),
    part: (to: number, nodes: NodeRec[] = [], happened: object[] = []) => b.receive({ t: 'part', p: { number: n++, from: (to - 1) * S, to: to * S, nodes, removed: [], samples: [], happened } } as never),
    state: () => [...b.view.souls.values()].map((s) => s.state).join(),
  };
}
const word = (name: string, at: number) => ({ node: 'b.1', name, at: at * S });

test('a page that was away for a while: the new picture says who fell asleep in the gap, and who woke', () => {
  const p = page();
  p.picture(body()); p.part(100); p.part(105);
  assert.equal(p.state(), 'awake');
  p.picture(body({ at: 300 * S, word: 'asleep' })); p.part(400); p.part(405);
  assert.equal(p.state(), 'asleep');
  p.picture(body({ at: 500 * S, word: 'awake' })); p.part(600); p.part(605);
  assert.equal(p.state(), 'awake');
});

test('the record and the event agree, in either order; an older record that comes again takes nothing back', () => {
  const p = page();
  p.picture(body()); p.part(100);
  p.part(110, [body({ at: 109 * S, word: 'idle' })], [word('souls:idle', 109)]); p.part(115);
  assert.equal(p.state(), 'idle');
  p.part(120, [], [word('souls:zombie', 119)]); p.part(125, [body({ at: 109 * S, word: 'idle' })]);
  assert.equal(p.state(), 'zombie');
  p.part(130, [], [word('souls:awake', 129)]); p.part(135);
  assert.equal(p.state(), 'awake');
});

test('a world that writes no such field: the page goes by the events, also after a new picture', () => {
  const p = page();
  p.picture(body()); p.part(100); p.part(110, [], [word('souls:asleep', 109)]); p.part(115);
  assert.equal(p.state(), 'asleep');
  p.picture(body()); p.part(120); p.part(125);
  assert.equal(p.state(), 'asleep');
});

test('from one word to the next nobody stands up in between: the picture is behind the world, and shows the word of its own moment', () => {
  const p = page(), seen: string[] = [];
  p.picture(body()); p.part(100);
  p.part(110, [body({ at: 109 * S, word: 'idle' })], [word('souls:idle', 109)]);
  for (let to = 111; to <= 140; to++) {
    p.part(to, to === 120 ? [body({ at: 119.9 * S, word: 'zombie' })] : [], to === 120 ? [word('souls:zombie', 119.9)] : to === 130 ? [word('souls:asleep', 129.9)] : []);
    if (seen.at(-1) !== p.state()) seen.push(p.state());
  }
  assert.deepEqual(seen, ['idle', 'zombie', 'asleep']);
});
