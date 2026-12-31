// #11741: what an entry says of a place to lie in (its ends, its slope, the edge one gets in over) comes to the drawing with whoever lies there; and a
// thing put down before its kind said which way one lies in it has them lie as the entry says now, as the world does (`slot_yaw`).
import { readFileSync } from 'node:fs';
import test from 'node:test';
import assert from 'node:assert/strict';
import { V2Bridge } from './bridge.ts';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, us = (s: number) => T0 + Math.round(s * 1e6);
const world = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null };
const tub = JSON.parse(readFileSync(new URL('../../../../content/kinds/washing/bathtub.json', import.meta.url), 'utf8')), slot = tub.slots.soak, [x, y, z] = slot.at_mm as number[];

/** Somebody who lies in a thing of this entry and gets out at 2 s: as they are drawn before, and the record of the way out. `own`: the thing's own row of its place. */
function lain(entry: unknown, own?: number[]) {
  const b = new V2Bridge({ rulesVersion: 'lying-in/1' }), S = us(2), C = us(2.8), kind = `${(entry as { kind: string }).kind}@1`;
  const body = { ...world, id: 'b.7', kind: 'souls:body@1', soul: 'soul-7', name: 'Ada' }, off = [Math.round(x * 1e6), 0, Math.round(z * 1e6)];
  b.receive({ t: 'snapshot', s: { nodes: [world, { ...world, id: 'w.k', kind: 'souls:kind', defines: kind, entry: Buffer.from(JSON.stringify(entry)) },
    { ...world, id: 'w.5', kind, parent: 'w.0', origin: 'e_thing', ...(own ? { slots: [own] } : {}) }, { ...body, parent: 'w.5', slot: 1 }], removed: [] } } as never);
  let move: { by?: number[]; within?: number[]; edge?: number; heading?: number } | undefined, lies: Record<string, unknown> | undefined;
  for (let n = 0; n < 12; n++) {
    const from = T0 + n * PART, to = from + PART, here = (t: number) => t >= from && t < to;
    b.receive({ t: 'part', p: { number: n, from, to, removed: [], samples: here(C) ? [['b.7', 'w.0', null, C, ...off]] : [],
      moves: [S, C].filter(here).map((t) => ({ body: 'b.7', name: 'souls:rise', target: 'w.5', start: S, ends: [C, C + 600_000], run: 'r.1', ...(t === C ? { land: { on: 'w.0', at: C + 600_000, position: [-600_000, 0, 0] } } : {}) })),
      nodes: here(C) ? [{ ...body, at: C, parent: 'w.0', pos: off }] : [] } } as never);
    for (const c of b.view.takes.chunks) {
      for (const [, , key, value] of c.take.changes as [number, string, string, typeof move | null][]) if (key === 'seatMove' && value?.by) move = value;
      if (!lies) lies = Object.values(sampleTake(c.take as unknown as Take, 0.2).entities).find((e) => (e as { activity?: string }).activity === 'lie') as Record<string, unknown> | undefined;
    }
  }
  assert.ok(lies && move, 'nobody lay in it, or nobody got out'); return { lies: lies!, move: move! };
}
const said = [slot.length_mm[0] / 1000, slot.length_mm[1] / 1000, slot.slope_mdeg / 180_000 * Math.PI], away = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b)));

test('the ends, the slope and the edge an entry says come to the drawing with whoever lies there', () => {
  const { lies, move } = lain(tub);
  assert.deepEqual((lies.state as { layIn?: unknown }).layIn, said); assert.deepEqual(move.within, said); assert.equal(move.edge, slot.edge_mm / 1000);
  const { length_mm: _, slope_mdeg: _s, edge_mm: _e, ...flat } = slot, plain = lain({ ...tub, slots: { soak: { ...flat, at_mm: [x, 350, z] } } });
  assert.equal((plain.lies.state as { layIn?: unknown }).layIn ?? null, null); assert.equal(plain.move.within, undefined); assert.equal(plain.move.edge, undefined);
});
test('a tub put down before its entry said which way one lies in it is lain in as the entry says; one turned by its own row keeps that', () => {
  const now = lain(tub), old = lain(tub, [1, 0, 350, 0, 0, 1]), turned = lain(tub, [1, x, y, z, 90_000, 1]);
  assert.ok(away(old.lies.yaw as number, now.lies.yaw as number) < 1e-6, `lies ${old.lies.yaw}, a new one ${now.lies.yaw}`);
  assert.deepEqual(old.lies.p, now.lies.p); assert.ok(Math.abs(away(turned.lies.yaw as number, now.lies.yaw as number) - Math.PI / 2) < 1e-3);
});
