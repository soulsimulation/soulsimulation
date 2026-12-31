// #12105: how far a phone draws a world with very many things follows what it holds.
import test from 'node:test';
import assert from 'node:assert/strict';
import { HeldBudget } from './held-budget.ts';
import { StreamRing } from './StreamRing.ts';

/** A town of `n` houses in a line, 20 m apart, each `mb` large; a chair beside each. What is held once the budget has settled. */
function town(n: number, mb: number, budget: number) {
  const ring = new StreamRing({ inner: 5000, outer: 5500, step: 0 }), b = new HeldBudget(budget * 1e6), held = new Map<string, number>(), size = (id: string) => id[0] === 'h' ? mb * 1e6 : 1e5;
  for (let i = 0; i < n; i++) { ring.set(`h${i}`, i * 20, 0, 0, false, 600); ring.set(`c${i}`, i * 20 + 3, 0, 0, false, 40); }
  ring.reachTo(1, 40); const total = () => [...held.values()].reduce((x, y) => x + y, 0), most: number[] = [];
  let now = 0; const go = (x: number, steps: number) => { for (let k = 0; k < steps; k++) { ring.reachTo(b.step(total(), true, x, 0, now += 1000), 40); const { enter, leave } = ring.update(x, 0); for (const id of leave) held.delete(id); for (const id of enter) held.set(id, size(id)); most.push(b.reach); } };
  return { go, held, total, b, ring };
}
test('a world that fits is drawn as far as its things show; one that does not, as far as the budget goes', () => {
  const small = town(10, 1, 90); small.go(0, 30); assert.equal(small.b.reach, 1); assert.equal([...small.held.keys()].filter((k) => k[0] === 'h').length, 10);
  const large = town(200, 5, 90); large.go(0, 60); assert.ok(large.total() <= 90e6 && large.total() > 60e6, `${large.total()}`); assert.ok(large.held.has('h0') && !large.held.has('h100'));
});
test('it stands still where the camera does, and starts anew elsewhere', () => {
  const t = town(200, 5, 90); t.go(0, 80); const was = t.b.reach, ids = [...t.held.keys()].join(); t.go(0, 200); assert.equal(t.b.reach, was); assert.equal([...t.held.keys()].join(), ids);
  t.go(2000, 80); assert.ok(t.total() <= 90e6); assert.ok(t.held.has('h100') && !t.held.has('h0'));
});
test('what was in the way for a while does not keep it in for good, nor does it breathe', () => {
  const t = town(200, 5, 90); t.go(0, 80); const was = t.b.reach; t.held.set('crowd', 40e6); t.go(0, 20); assert.ok(t.b.reach < was); const low = t.b.reach;
  t.held.delete('crowd'); t.go(0, 5); assert.equal(t.b.reach, low, 'not at once'); t.go(0, 100); assert.ok(t.b.reach > low); assert.ok(t.total() <= 90e6);
  const ids = [...t.held.keys()].sort().join(); t.go(0, 300); assert.equal([...t.held.keys()].sort().join(), ids);
});
test('what is near by stays however little room there is', () => {
  const t = town(200, 60, 90); t.go(0, 200); assert.ok(t.held.has('h0') && t.held.has('h1') && t.held.has('c0'));
});
test('near things come first, then the largest in the picture, not the nearest', () => {
  const ring = new StreamRing({ inner: 5000, outer: 6500, step: 0 }); ring.reachTo(1, 40);
  ring.set('chair', 30, 0, 0, false, 40); ring.set('shed', 100, 0, 0, false, 120); ring.set('hall', 300, 0, 0, false, 900); ring.set('cup', 90, 0, 0, false, 40);
  assert.deepEqual(ring.update(0, 0).enter, ['chair', 'hall', 'shed']);
  ring.reachTo(0.5, 40); assert.deepEqual(ring.update(0, 0), { enter: [], leave: ['shed'] }, 'half as far: the shed (60 m and its margin) goes, the hall (450 m) stays');
  ring.reachTo(0.01, 40); assert.deepEqual(ring.update(0, 0).leave, ['hall']); assert.equal(ring.isWanted('chair'), true);
});
test('what Souls hold, sit in or ride stays drawn, however small, far away and short of room', () => {
  const t = town(200, 60, 90); t.ring.set('soul', 3900, 0, 0, true, 40); t.ring.set('cup', 3900, 0, 0, false, 40); t.ring.set('bench', 3000, 0, 0, false, 40); t.ring.hold(new Set(['cup', 'bench']));
  t.go(0, 200); for (const id of ['soul', 'cup', 'bench']) assert.ok(t.ring.isWanted(id), id); assert.ok(!t.ring.isWanted('h195'));
  t.ring.hold(new Set(['cup'])); t.go(0, 1); assert.ok(!t.ring.isWanted('bench'), 'nobody sits there any more'); assert.ok(t.ring.isWanted('cup'));
});
