import { test } from 'node:test';
import assert from 'node:assert/strict';
import { costs, frameStats, meets, table } from './page-stats.mjs';

test('frame times: quantiles, the worst, and the frames a stream part falls in or just before', () => {
  const ts = [0, 10, 20, 30, 90, 100, 110, 300, 310];
  const s = frameStats(ts, [35]);
  assert.deepEqual([s.frames, s.p50, s.worst, s.over50], [8, 10, 190, 2]);
  assert.deepEqual([s.parts, s.partP95, s.otherP95], [1, 60, 190]);
});
test('a profile\'s costs: idle left out of the shares, a recursive function counted once', () => {
  const f = (functionName, url) => ({ functionName, url });
  const p = { nodes: [{ id: 1, callFrame: f('(root)', ''), children: [2, 5] }, { id: 2, callFrame: f('draw', 'x/a.js'), children: [3] }, { id: 3, callFrame: f('draw', 'x/a.js'), children: [4] }, { id: 4, callFrame: f('pose', 'x/b.js?v') }, { id: 5, callFrame: f('(idle)', '') }], samples: [4, 3, 5], timeDeltas: [30000, 10000, 60000] };
  const c = costs(p);
  assert.equal(c.busy, 0.4);
  assert.deepEqual(c.files, [{ what: 'b.js', ms: 30, share: 0.75 }, { what: 'a.js', ms: 10, share: 0.25 }]);
  assert.deepEqual(c.inclusive[0], { what: 'draw (a.js)', ms: 40, share: 1 });
});
test('the bars, and a table row per arm', () => {
  assert.equal(meets({ souls: 50, tier: 'laptop' }, { p50: 16.7, p95: 40 }), false);
  assert.equal(meets({ souls: 200, tier: 'laptop' }, { p50: 33.3, p95: 90 }), true);
  assert.equal(meets({ souls: 500, tier: 'laptop' }, { p50: 99, p95: 99 }), null);
  const row = (p50) => ({ souls: 50, tier: 'phone', camera: 'free', inView: 40, posed: { mean: 12.4 }, frame: { p50, p95: 30, p99: 40, worst: 60 + p50 }, long: { perMinute: 1, msPerS: 2, worst: 60 }, firstMoveS: 4, draws: { p50: 100, trisK: 900 }, heapMb: 200, geometries: 10, textures: 5, readKbS: 20 });
  assert.match(table([row(20), row(30)]), /\| 50 \| phone \| free \| 40 \| 12.4 \| 25 \/ 30 \/ 40 \/ 90 \|.*\| met \|$/);
  assert.match(table([{ ...row(20), cardS: 9, plainLeft: 0, plainGoneAfterCardS: 12, followedAfterCardS: 0.4, nearAfterCardS: 2 }, { ...row(20), cardS: 11, plainLeft: 3 }]), /\| 9, 11 \| 12, 3 left \(followed: 0\.4, -; within 15 m of the camera: 2, -\) \|/);
  assert.match(table([{ souls: 12, tier: 'desktop', camera: 'free', error: 'a|b' }]), /failed: a\/b/);
});
