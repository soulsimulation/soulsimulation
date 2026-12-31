// Whoever gets out of a bed goes over its edge, also when the world sets them down some way along it (#11264): that landing is
// farther off than an edge can be, and the body was drawn sinking through the bed to the floor.
import { readFileSync } from 'node:fs';
import test from 'node:test';
import assert from 'node:assert/strict';
import { overAnEdge } from '../../../../mars/viewer/app/engine-view/seat-transition.ts';
import { V2Bridge } from './bridge.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, us = (s: number) => T0 + Math.round(s * 1e6);
const world = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null };
const entry = JSON.parse(readFileSync(new URL('../../../../content/kinds/rest/bed.json', import.meta.url), 'utf8'));
const [x, up, z] = entry.slots.left.at_mm.map((v: number) => v / 1000), [sx, , sz] = entry.points.left_side.at_mm.map((v: number) => v / 1000);

/** The point beside the bed's left place the page takes them out by, m, when the world lands them `dx`, `dz` from that place; `high`: the
 *  place that high instead, mm. */
function outBy(dx: number, dz: number, high?: number): readonly number[] {
  const made = high === undefined ? entry : { ...entry, slots: Object.fromEntries(Object.entries(entry.slots as Record<string, { at_mm: number[] }>).map(([k, s]) => [k, { ...s, at_mm: [s.at_mm[0], high, s.at_mm[2]] }])) };
  const b = new V2Bridge({ rulesVersion: 'lying-out/1' }), S = us(2), C = us(2.8);
  const body = { ...world, id: 'b.7', kind: 'souls:body@1', soul: 'soul-7', name: 'Ada' }, off = [Math.round(x * 1e6), 0, Math.round(z * 1e6)];
  b.receive({ t: 'snapshot', s: { nodes: [world, { ...world, id: 'w.k', kind: 'souls:kind', defines: `${entry.kind}@1`, entry: Buffer.from(JSON.stringify(made)) },
    { ...world, id: 'w.5', kind: `${entry.kind}@1`, parent: 'w.0', origin: 'e_thing' }, { ...body, parent: 'w.5', slot: 1 }], removed: [] } } as never);
  let by: readonly number[] | undefined;
  for (let n = 0; n < 12; n++) {
    const from = T0 + n * PART, to = from + PART, here = (t: number) => t >= from && t < to;
    b.receive({ t: 'part', p: { number: n, from, to, removed: [], samples: here(C) ? [['b.7', 'w.0', null, C, ...off]] : [],
      moves: [S, C].filter(here).map((t) => ({ body: 'b.7', name: 'souls:rise', target: 'w.5', start: S, ends: [C, C + 600_000], run: 'r.1',
        ...(t === C ? { land: { on: 'w.0', at: C + 600_000, position: [Math.round((x + dx) * 1e6), 0, Math.round((z + dz) * 1e6)] } } : {}) })),
      nodes: here(C) ? [{ ...body, at: C, parent: 'w.0', pos: off }] : [] } } as never);
    for (const c of b.view.takes.chunks) for (const [, , key, value] of c.take.changes as [number, string, string, { by?: readonly number[] } | null][]) if (key === 'seatMove' && value?.by) by = value.by;
  }
  assert.ok(by, 'no point beside the bed at all'); return by;
}
const edge = (by: readonly number[]) => overAnEdge(up, Math.hypot(by[0] - x, by[2] - z)), near = (a: readonly number[], bx: number, bz: number) => Math.hypot(a[0] - bx, a[2] - bz) < .01;

test('set down 1.26 m off, half towards its head end: over the edge of the bed on that side', () => {
  const by = outBy(-.86, -.92);
  assert.ok(edge(by), `the way out is by ${by}`); assert.ok(near(by, sx, sz), `by its own side, not ${by}`);
});
test('set down straight out or near by: as before', () => {
  assert.ok(near(outBy(sx - x, 0), sx, sz)); assert.ok(near(outBy(-.6, -.65), x - .6, z - .65));
});
test('set down on the other side: never out by the near one', () => { assert.ok(!near(outBy(1.4, 0), sx, sz)); });
test('set down near by, 60 degrees off its side, from a high bunk or a mat on the floor: as before', () => {
  for (const high of [1300, 100]) assert.ok(near(outBy(-.4, -.7, high), x - .4, z - .7), `from ${high} mm`);
});
