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

test('#12300: one who rides, alone or with somebody idle elsewhere: another side by a cut within 28 s, where it is free', async () => {
  const clock = performance.now; let now = 0; performance.now = () => now * 1000;
  const ground = { bounds: [-900, -900, 900, 900] as [number, number, number, number], levels: [], surfaces: [], obstacles: [], links: [] }, rest = { yaw: 0, pitch: 0, roll: 0, state: {} };
  try {
    for (const two of [false, true]) { now = 0;
      const ride = { id: 'boat', p: [0, 20, 0] as [number, number, number], yaw: 0 }, c = new WorldBroadcast(undefined as never, 1), of = c as unknown as { framing: { path: string; cut: boolean } | null };
      c.hints = () => ({ soulEntity: () => null, eden: false, daylight: .8, carriers: [ride], views: [] }) as never;
      const gaps: number[] = []; let last: number[] | null = null, at = 0, rides = 0;
      for (; now < 200; now += .1) { ride.p = [now * 1.5, 20, 0];
        const frame: Record<string, SampledEntity> = { a: { ...rest, p: [ride.p[0] + .12, 20, .3], activity: 'ride' } as SampledEntity }; if (two) frame.b = { ...rest, p: [300, 0, 40], activity: 'idle' } as SampledEntity;
        const s = c.sample(frame, { a: { kind: 'human' }, b: { kind: 'human' } } as unknown as Record<string, Entity>, ground, 100 + now * 20, .05, 16 / 9, now, .1); if (!s?.pose) continue; if (of.framing?.path === 'ride') rides++;
        const rel = s.pose.position.map((v, k) => v - ride.p[k]!); if (last && Math.hypot(...rel.map((v, k) => v - last![k]!)) > 2) { assert.ok(of.framing?.cut, `${now.toFixed(1)} s: a jump is a cut`); gaps.push(now - at); at = now; } last = rel; }
      gaps.push(now - at); assert.ok(rides > 1000, `the ride is filmed: ${rides}`); assert.ok(Math.max(...gaps) <= 28, `${two ? 'two' : 'alone'}: ${gaps.map((g) => g.toFixed(0)).join()}`);
    }
  } finally { performance.now = clock; }
});
