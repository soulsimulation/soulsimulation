// What a recording reads back: poses between its samples, who is there when, and its last state (engine/take/replay.ts).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { PersonRecording } from '../../app/engine-view/test-recording.ts';
import { replayFinalState, sampleTake } from '../take/replay.ts';
import { TAKE_SCHEMA, type Take } from '../take/types.ts';

test('a last state that is not the recorded one is refused', () => {
  const recording = new PersonRecording('last-state', 'n1');
  for (let k = 0; k < 20; k++) { recording.pose.p[0] += 0.05; recording.step(); }
  const take = recording.whole(), bad = structuredClone(take);
  assert.deepEqual(replayFinalState(take), take.finalState);
  bad.finalState.entities.n1.pose.p[0] += 1;
  assert.throws(() => replayFinalState(bad), /corrupt/);
});

test('sampleTake: ends hold, shortest-arc yaw, entities appear/disappear', () => {
  const take: Take = {
    schema: TAKE_SCHEMA, id: 'x', baselineStateHash: 'h', rulesVersion: 'test', dt: 0.05, startTick: 0, ticks: 20, keyframeEvery: 20,
    tracks: { a: [[0, 0, 0, 0, 3100], [10, 1000, 0, 0, -3100]], b: [[5, 0, 0, 0, 0]] },
    changes: [[0, 'a', 'present', true], [0, 'a', 'activity', 'walk'], [10, 'a', 'activity', 'idle'], [5, 'b', 'present', true], [15, 'b', 'present', false]],
    events: [], finalStateHash: '', finalState: null as any,
  };
  const mid = sampleTake(take, 0.25);
  assert.ok(Math.abs(mid.entities.a.p[0] - 0.5) < 1e-9);
  // 3.1 → -3.1 rad goes the short way through ±π, not through 0
  assert.ok(Math.abs(Math.abs(mid.entities.a.yaw) - Math.PI) < 0.01, `yaw ${mid.entities.a.yaw}`);
  assert.equal(mid.entities.a.activity, 'walk');
  assert.equal(sampleTake(take, 0.9).entities.a.p[0], 1);
  assert.equal(sampleTake(take, 0.9).entities.a.activity, 'idle');
  assert.equal(sampleTake(take, 0.1).entities.b, undefined);
  assert.ok(sampleTake(take, 0.5).entities.b);
  assert.equal(sampleTake(take, 0.9).entities.b, undefined);
});
