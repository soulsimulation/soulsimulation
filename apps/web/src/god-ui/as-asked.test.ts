// #11506: Build's edits start from where a thing stands by now, not from what the page still shows, and presses of a turn
// add up. The page here is behind its world by as many edits as `late` says.
import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { moveOp, removeOp, turnOp, placeOp, type BuildNode } from '../v2-engine/creator-build.ts';
import type { Op } from '../v2-engine/creator-socket.ts';
import { AsAsked, Turns } from './as-asked.ts';

const S = '1a'.repeat(16), Q = 1 << 30, STEP = Math.PI / 12, bench = `${S}.3`;
const start = (): Map<string, BuildNode> => new Map<string, BuildNode>([
  [`${S}.1`, { id: `${S}.1`, kind: 'eden:world', parent: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0] }],
  [`${S}.2`, { id: `${S}.2`, kind: 'eden:ground', parent: `${S}.1`, pos: [0, 0, 0], rot: [Q, 0, 0, 0], tiles: [[0, 0]] }],
  [bench, { id: bench, kind: 'eden:park_bench@x', parent: `${S}.2`, pos: [4e6, 0, -2e6], rot: [Q, 0, 0, 0] }],
]);
const degrees = (n: BuildNode | undefined) => (n ? Math.round(2 * Math.atan2(n.rot![2], n.rot![0]) * 180 / Math.PI) : null), x = (n: BuildNode | undefined) => n?.pos?.[0];
const must = (op: Op | { why: string }): Op => { if ('why' in op) throw new Error(op.why); return op; };
class Page {
  states = [start()]; clock = 0; asked = new AsAsked(() => this.clock); late = 0;
  get world() { return this.states.at(-1)!; } get shows() { return this.states[Math.max(0, this.states.length - 1 - this.late)]!; } get now() { return this.asked.over(this.shows); }
  put(op: Op, id = 'node' in op ? op.node : '') {
    const next = new Map(this.world); if (op.op === 'remove') next.delete(id); else if (op.op === 'move' || op.op === 'place') next.set(id, { ...(next.get(id) ?? { id, kind: (op as { kind: string }).kind, parent: `${S}.2`, rot: [Q, 0, 0, 0] as BuildNode['rot'] }), pos: [op.at.x, op.at.y, op.at.z], ...(op.op === 'move' && op.rot ? { rot: op.rot } : {}) } as BuildNode);
    this.states.push(next);
  }
  hand(op: Op, id?: string) { this.put(op, id); this.late++; this.asked.took(this.shows, op, id); }
}

test('a turn right after a move keeps the new spot, a move right after a turn keeps the turn, and three turns are three', () => {
  const p = new Page();
  p.hand(must(moveOp(p.now, bench, [9, 0, 1]))); p.hand(must(turnOp(p.now, bench, STEP)));
  assert.deepEqual([x(p.world.get(bench)), degrees(p.world.get(bench))], [9e6, 15]); assert.equal(x(p.shows.get(bench)), 4e6, 'the page still shows the old spot');
  p.hand(must(turnOp(p.now, bench, STEP))); p.hand(must(turnOp(p.now, bench, STEP))); p.hand(must(moveOp(p.now, bench, [2, 0, 2])));
  assert.deepEqual([x(p.world.get(bench)), degrees(p.world.get(bench))], [2e6, 45]);
  while (p.late) { p.late--; assert.deepEqual([x(p.now.get(bench)), degrees(p.now.get(bench))], [2e6, 45], 'on the way there each stand asked for since is passed by'); }
  assert.equal(p.now, p.shows, 'and then the page\'s own word counts');
});

test('a thing just placed can be turned before the page shows it; removed at once it is gone', () => {
  const p = new Page(), lamp = `${S}.9`; p.hand(must(placeOp(p.now, 'eden:lamp', [1, 0, 1])), lamp);
  assert.equal(p.shows.get(lamp), undefined); p.hand(must(turnOp(p.now, lamp, 6 * STEP))); assert.equal(degrees(p.world.get(lamp)), 90);
  p.hand(removeOp(lamp)); assert.equal(p.now.get(lamp), undefined);
});

test('what another hand did, what the world settled otherwise, an undo, and a page that never shows it: the page\'s word counts', () => {
  const p = new Page(); p.hand(must(moveOp(p.now, bench, [9, 0, 1]))); p.put({ op: 'move', node: bench, at: { x: 7e6, y: 0, z: 0 } }); p.late = 0; assert.equal(x(p.now.get(bench)), 7e6);
  const u = new Page(); u.hand(must(turnOp(u.now, bench, STEP))); assert.equal(degrees(u.now.get(bench)), 15); u.asked.forget(); assert.equal(degrees(u.now.get(bench)), 0);
  const s = new Page(); s.hand(must(turnOp(s.now, bench, STEP))); s.clock = 5001; assert.equal(degrees(s.now.get(bench)), 0);
});

test('presses add up while the world answers; one held goes when it is let go; there and back asks nothing; a refusal drops the rest', async () => {
  const sent: number[] = []; let answer: ((ok: unknown) => void)[] = [], free = true; const settle = () => new Promise((r) => { setImmediate(r); });
  const t = new Turns((_, yaw) => { sent.push(Math.round(yaw / STEP)); return new Promise((r) => { answer.push(r); }); }, () => free);
  t.step('a', STEP); for (let i = 0; i < 5; i++) t.step('a', STEP); assert.deepEqual(sent, [1], 'the first goes at once'); assert.equal(Math.round(t.waiting!.yaw / STEP), 5);
  answer.shift()!(true); await settle(); assert.deepEqual(sent, [1, 5], 'and the other five as one: 90 degrees in two edits'); answer.shift()!(true); await settle();
  for (let i = 0; i < 4; i++) t.step('a', -STEP, true); await settle(); assert.deepEqual(sent, [1, 5], 'held'); t.letGo(); assert.deepEqual(sent, [1, 5, -4]); answer.shift()!(true); await settle();
  t.step('a', STEP, true); t.step('a', -STEP, true); t.letGo(); assert.equal(sent.length, 3);
  free = false; t.step('a', STEP); assert.equal(sent.length, 3, 'another edit is on its way'); free = true; t.go(); assert.equal(sent.length, 4); t.step('a', STEP); answer.shift()!(null); await settle(); assert.equal(sent.length, 4); assert.equal(t.waiting, null);
});
