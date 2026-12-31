// #9960: a followed Soul whose body is drawn under another id (its first own look, a body made anew) is followed on.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { FOLLOW_GAP_MS, FollowGap } from './follow-gap.ts';
import { V2Bridge } from '../v2-engine/bridge.ts';
import { seededLooksReady } from '../v2-engine/take-bodies.ts';

const T0 = 1_000_000_000_000, SOUL = 's_abc-7';
const node = (id: string, kind: string, parent: string | null, extra: object = {}) => ({ id, kind, parent, slot: null, pos: [0, 0, 0], rot: [2 ** 30, 0, 0, 0], at: null, ...extra });
const body = (id: string, extra: object = {}) => node(id, 'souls:humanoid@1', 'w.0', { soul: 'soul-abc-7', name: 'Ada', at: T0, ...extra });

/** A world of one Soul, played for three seconds; then `change`, and on. → the Soul's entity id before and after, and
 *  whether the chunk that plays at the change, and the newest one a while later, draw it. */
async function played(change: (b: V2Bridge, part: (nodes?: object[], removed?: string[]) => void) => void) {
  await seededLooksReady();
  const b = new V2Bridge({ rulesVersion: 'test/1' }); let n = 0;
  const part = (nodes: object[] = [], removed: string[] = []) => b.receive({ t: 'part', p: { number: n, from: T0 + n * 500_000, to: T0 + ++n * 500_000, nodes, removed, samples: [] } } as never);
  const draws = (chunk: { take: unknown } | undefined, id: string) => id in (chunk!.take as { finalState: { entities: object } }).finalState.entities;
  b.receive({ t: 'snapshot', s: { nodes: [node('w.0', 'souls:place@1', null), body('b.7')], removed: [] } as never });
  for (let i = 0; i < 6; i++) part();
  const was = b.view.souls.get(SOUL)!.entityId, playing = b.view.takes.chunks.at(-1);
  assert.ok(draws(playing, was));
  change(b, part);
  const now = b.view.souls.get(SOUL)!.entityId, gap = !draws(playing, now);
  for (let i = 0; i < 6; i++) part();
  return { was, now, gap, back: draws(b.view.takes.chunks.at(-1), now) };
}

test('a Soul that puts on its first own look is for a moment nowhere in the picture, under its new id', async () => {
  const { was, now, gap, back } = await played((_, part) => part([body('b.7', { look: '{"preset":"punk"}' })]));
  assert.notEqual(now, was); assert.deepEqual([gap, back], [true, true]);
});

test('so is one whose body is made anew, in a part or in the state read again after a reconnect', async () => {
  for (const anew of [
    (_: V2Bridge, part: (nodes?: object[], removed?: string[]) => void) => part([body('b.8')], ['b.7']),
    (b: V2Bridge) => b.receive({ t: 'snapshot', s: { nodes: [node('w.0', 'souls:place@1', null), body('b.8')], removed: ['b.7'] } as never }),
  ]) {
    const { was, now, gap, back } = await played(anew);
    assert.notEqual(now, was); assert.deepEqual([gap, back], [true, true]);
  }
});

test('following holds through such a moment, and through the next one', () => {
  const g = new FollowGap();
  for (let t = 0; t < 3; t++) {
    const at = t * 60_000;
    assert.equal(g.over(SOUL, true, at), false); assert.equal(g.over(SOUL, true, at + 2_500), false);
    g.seen();
  }
});

test('it ends at once when the Soul has left the world, or nothing that is followed is a Soul; and in the end when it never comes back', () => {
  const g = new FollowGap();
  assert.equal(g.over(SOUL, false, 0), true); assert.equal(g.over(null, true, 0), true);
  assert.equal(g.over(SOUL, true, 1_000), false); assert.equal(g.over(SOUL, false, 1_100), true, 'it leaves meanwhile');
  assert.equal(g.over(SOUL, true, 2_000), false); assert.equal(g.over('s_def-9', true, 9_000), false, 'another Soul has its own time');
  assert.equal(g.over('s_def-9', true, 9_000 + FOLLOW_GAP_MS - 1), false); assert.equal(g.over('s_def-9', true, 9_000 + FOLLOW_GAP_MS), true);
});
