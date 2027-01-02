// Broadcast as a viewer has it: it follows one scene (camera/one-scene.ts, loaded after the page's first picture). The tests of its rides,
// of pictures with nothing to see and of moves round a group, once more with that piece there.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { WorldBroadcast } from '../src/camera/WorldBroadcast.ts';
import { loadScenes } from '../src/camera/scenes-load.ts';
import { loaded } from './broadcast-stage-fake.ts';
import type { Entity } from '../src/things/catalog/types.ts';
import type { SampledEntity } from '../src/replay/take/replay.ts';

await loadScenes(() => import('../src/camera/scenes.ts'));
await import('./world-broadcast-rider.test.ts');
await import('./broadcast-empty.test.ts');
await import('./broadcast-round.test.ts');

// (the scene may last two minutes, a picture of it not: the same bound as `a Soul who begins something late in its turn at night` has without the piece)
test('#12300: one Soul alone, idle or at work: no picture stands longer than 28 s', async () => {
  const g = globalThis as unknown as { Worker?: unknown; location?: unknown; window?: unknown }, was = g.location, clock = performance.now; let now = 0;
  g.Worker ??= class { addEventListener() {} postMessage() {} terminate() {} }; g.window ??= globalThis; g.location = { search: '', pathname: '/w/test/', href: 'http://127.0.0.1/w/test/' }; performance.now = () => now * 1000;
  try {
    const page = await import('../src/camera/broadcast-page.ts'), ground = { bounds: [-500, -500, 500, 500] as [number, number, number, number], levels: [], surfaces: [], obstacles: [], links: [] };
    for (const activity of ['idle', 'paint']) { now = 0;
      class Stage extends page.BroadcastStage { constructor(seed: number) { super(seed); this.follow.world.nodeOf.set('v2_b_1', 'b.1'); } }
      const c = new WorldBroadcast({ load: async () => ({ ...page, BroadcastStage: Stage }) as never, retryMs: 0 }, 1); c.hints = () => ({ soulEntity: () => null, eden: false, daylight: .8, views: [] }); await loaded(); await loaded();
      (c as unknown as { watchEmpty(): void }).watchEmpty = () => {};
      const cuts = [0]; let last: readonly number[] | null = null;
      for (; now < 180; now += .1) { const s = c.sample({ v2_b_1: { p: [0, 0, 0], yaw: 0, pitch: 0, roll: 0, activity, state: {} } as SampledEntity }, { v2_b_1: { kind: 'human', human: {} } } as unknown as Record<string, Entity>, ground, 100 + now * 20, .05, 16 / 9, now, .1); if (!s?.pose) continue;
        const p = s.pose.position; if (last && Math.hypot(...p.map((v, k) => v - last![k]!)) > 1) cuts.push(now); last = [...p]; }
      const gaps = [...cuts, 180].slice(1).map((t, i) => t - cuts[i]!); assert.ok(Math.max(...gaps) <= 28, `${activity}: ${cuts.map((t) => t.toFixed(0)).join()}`);
    }
  } finally { g.location = was; performance.now = clock; }
});
