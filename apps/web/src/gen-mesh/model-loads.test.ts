import { test } from 'node:test';
import assert from 'node:assert/strict';
import { ModelLoads, modelLoadsOf } from './model-loads.ts';

const tick = () => new Promise((r) => setTimeout(r, 0));
test('#8120: a phone takes in a few models at a time, in the order asked, and one that fails frees its place', async () => {
  const loads = new ModelLoads(2, 1024), began: number[] = [], end: ((ok: boolean) => void)[] = [];
  const all = [0, 1, 2, 3].map((n) => loads.take(() => { began.push(n); return new Promise<number>((y, no) => { end[n] = (ok) => (ok ? y(n) : no(new Error('gone'))); }); }));
  await tick(); assert.deepEqual(began, [0, 1]);
  const failed = assert.rejects(all[1]!, /gone/); end[1]!(false); await failed; await tick(); assert.deepEqual(began, [0, 1, 2]);
  end[0]!(true); await tick(); assert.deepEqual(began, [0, 1, 2, 3]);
  end[2]!(true); end[3]!(true); assert.deepEqual(await Promise.all([all[0], all[2], all[3]]), [0, 2, 3]);
});
test('#8120: a load that throws as it starts is refused, not lost, and holds nobody up', async () => {
  const loads = new ModelLoads(1, 0);
  await assert.rejects(loads.take(() => { throw new Error('at once'); }), /at once/);
  assert.equal(await loads.take(async () => 5), 5);
});
test('#8120: a computer takes them all at once and leaves pictures as they are; the address can ask otherwise', async () => {
  const computer = modelLoadsOf('', false); assert.deepEqual([computer.most, computer.cap], [0, 0]);
  let n = 0; for (let i = 0; i < 9; i++) void computer.take(() => { n++; return new Promise(() => {}); });
  assert.equal(n, 9, 'in the same turn, as ever');
  assert.deepEqual([modelLoadsOf('', true).most, modelLoadsOf('', true).cap], [3, 1024]);
  const asked = modelLoadsOf('?modelLoads=0,0', true); assert.deepEqual([asked.most, asked.cap], [0, 0]);
});
test('#8120: in a world with very many things a phone takes one at a time from then on, unless the address asked otherwise; a computer never', async () => {
  const phone = modelLoadsOf('', true), end: (() => void)[] = [], began: number[] = [];
  const all = [0, 1, 2, 3, 4].map((n) => phone.take(() => { began.push(n); return new Promise<void>((y) => { end[n] = y; }); }));
  await tick(); assert.deepEqual(began, [0, 1, 2]);
  phone.tighten({ most: 1, cap: 256 }); assert.equal(phone.cap, 256);
  end[0]!(); end[1]!(); await tick(); assert.deepEqual(began, [0, 1, 2], 'one is still under way');
  end[2]!(); await tick(); assert.deepEqual(began, [0, 1, 2, 3]);
  end[3]!(); await tick(); end[4]!(); await Promise.all(all); assert.deepEqual(began, [0, 1, 2, 3, 4]);
  for (const other of [modelLoadsOf('', false), modelLoadsOf('?modelLoads=3,1024', true)]) { const was = [other.most, other.cap]; other.tighten({ most: 1, cap: 256 }); assert.deepEqual([other.most, other.cap], was); }
});
