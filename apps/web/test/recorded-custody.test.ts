// #637: who holds what, as the page reads it from a recording, is what the world held at that tick, also at the edges of the parts.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { sampleTake } from '../../../mars/viewer/engine/take/replay.ts';
import { TakePeople } from '../../../mars/viewer/app/engine-view/take-replay.ts';
import type { Take } from '../../../mars/viewer/engine/take/types.ts';

type Holds = Record<string, { support: unknown; held: unknown }>;
// a handover of a bowl that the old engine ran, recorded once (its `source` says how)
const { take, chunks, holds } = JSON.parse(readFileSync(new URL('./fixtures/recorded-handover.json', import.meta.url), 'utf8')) as
  { take: Take; chunks: Take[]; holds: { from: number; holds: Holds }[] };
const DT = take.dt, last = take.startTick + take.ticks;
const heldAt = (tick: number) => holds.findLast((h) => h.from <= tick)!.holds;

test('the bowl changes hands once, and at every tick the whole recording and each part that holds it say who has what', () => {
  assert.deepEqual(holds.map((h) => [h.from, (h.holds.bowl.support as { by: string }).by]), [[1, 'giver'], [59, 'receiver']]);
  let edges = 0;
  for (let tick = take.startTick; tick <= last; tick++) {
    // an edge belongs to two parts: the last frame of one and the first of the next
    const parts = chunks.filter((c) => tick >= c.startTick && tick <= c.startTick + c.ticks); if (parts.length > 1) edges++;
    for (const frame of [sampleTake(take, (tick - take.startTick) * DT), ...parts.map((c) => sampleTake(c, (tick - c.startTick) * DT))])
      for (const [id, want] of Object.entries(heldAt(tick))) {
        assert.deepEqual(frame.entities[id].state.support ?? null, want.support, `${id} support at tick ${tick}`);
        assert.deepEqual(frame.entities[id].state.heldItemsV1 ?? null, want.held, `${id} held at tick ${tick}`);
      }
  }
  assert.equal(edges, chunks.length - 1);
});

test('people drawn from any one part, at any tick, hold what the world said', () => {
  for (let tick = take.startTick; tick <= last; tick += 11) {
    const part = chunks.find((c) => tick >= c.startTick && tick <= c.startTick + c.ticks)!, view = new TakePeople(part);
    view.setWaterHistory(chunks); view.show((tick - part.startTick) * DT, tick * DT);
    assert.deepEqual(view.frame!.entities.bowl.state.support, heldAt(tick).bowl.support, `tick ${tick}`);
  }
});
