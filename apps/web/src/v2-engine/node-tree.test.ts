// What a body holds, found from the body down (node-tree.ts), against the rule itself: each thing in the world asked up through its
// frames for the first body, at most 32 frames on.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { NodeTree } from './node-tree.ts';
import { isBody } from './world-state.ts';
import type { NodeRec } from './source/source.ts';

const node = (id: string, parent: string | null, kind = 'eden:cup') => ({ id, kind, parent, slot: null, pos: [0, 0, 0], rot: [1, 0, 0, 0] }) as unknown as NodeRec;
/** By body, the ids of all it has, asked of every node in turn. */
function plainly(nodes: ReadonlyMap<string, NodeRec>): Map<string, string[]> {
  const out = new Map<string, string[]>();
  for (const n of nodes.values()) {
    if (isBody(n)) { if (!out.has(n.id)) out.set(n.id, []); continue; }
    let up = n.parent ? nodes.get(n.parent) : undefined, deep = 0;
    while (up && !isBody(up) && deep++ < 32) up = up.parent ? nodes.get(up.parent) : undefined;
    if (up && isBody(up)) out.set(up.id, [...out.get(up.id) ?? [], n.id]);
  }
  for (const ids of out.values()) ids.sort();
  return out;
}
const found = (nodes: NodeTree) => new Map([...plainly(nodes).keys()].map((id) => [id, nodes.carriedBy(id).map((n) => n.id).sort()]));

test('takes, puts, things in things, frames that go and come back: what each body has is what the rule says, after every change', () => {
  let s = 11; const roll = (n: number) => (s = (s * 1_664_525 + 1_013_904_223) >>> 0) % n;
  const nodes = new NodeTree(), ids = Array.from({ length: 40 }, (_, i) => `n.${i}`);
  let had = 0;
  for (let k = 0; k < 6000; k++) {
    const id = ids[roll(40)];
    // the first six are bodies, one of them only now and then; a frame may be one not in the copy, or, for a moment, the node's own
    if (roll(8) === 0) nodes.delete(id);
    else nodes.set(id, node(id, roll(9) === 0 ? null : ids[roll(40)], +id.slice(2) < 5 || id === 'n.5' && roll(2) ? 'souls:body@1' : 'eden:cup'));
    const now = found(nodes);
    assert.deepEqual(now, plainly(nodes), `after change ${k}`);
    for (const x of now.values()) had += x.length;
  }
  assert.ok(had > 6000, `${had} things held in all`);
});

test('a thing is a body’s through at most 32 things between them', () => {
  const nodes = new NodeTree(); nodes.set('b', node('b', null, 'souls:body@1'));
  for (let i = 0; i < 40; i++) nodes.set(`t.${i}`, node(`t.${i}`, i ? `t.${i - 1}` : 'b'));
  assert.equal(nodes.carriedBy('b').length, 33);
  assert.deepEqual(found(nodes), plainly(nodes));
  assert.deepEqual(nodes.carriedBy('t.0'), [], 'a thing has nothing of its own');
  nodes.clear(); assert.deepEqual(nodes.carriedBy('b'), []);
});
