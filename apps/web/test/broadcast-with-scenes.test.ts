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

test('#12300: after the first move and its standing the first scene comes at once: no other picture flashes by before it', async () => {
  const { Opener } = await import('../src/camera/first-move.ts'), { fakeStage } = await import('./broadcast-stage-fake.ts'), { arrivalMark } = await import('../src/start/arrival-marks.ts'), { channels } = await import('../src/camera/scene-channels.ts');
  arrivalMark('card-done' as never);
  const views = [{ id: 'god:heart', label: 'The heart', p: [80, 60, 80] as [number, number, number], target: [0, 3, 0] as [number, number, number], radius: 8 }], clock = performance.now; let now = 0;
  const b = new WorldBroadcast({ ...fakeStage(), views: () => new Promise(() => {}), first: async () => ({ Opener }) }, 7), inner = b as unknown as { choice: { key: string } | null; stays: number };
  b.hints = () => ({ soulEntity: () => null, eden: false, daylight: .8, views }); b.opening = views[0]!; await loaded(); performance.now = () => now * 1000;
  const line = channels.subscribe(() => {}); // (the page shows how many scenes go on, counted once a second)
  try {
    const keys: [number, string][] = []; let stood = Infinity, tick = 100;
    for (; now < 60; now += 1 / 30) { // (two dance; others begin to dance elsewhere just when the first picture has stood)
      const more = now > stood - 3, at = { a: [0, 0, 0], b: [1.5, 0, 0], c: [60, 0, 0], d: [61.5, 0, 0], e: [60, 0, 1.5] } as Record<string, [number, number, number]>;
      const frame = Object.fromEntries(Object.entries(at).map(([id, p]) => [id, { p, yaw: 0, pitch: 0, roll: 0, activity: id < 'c' || more ? 'dance' : 'idle', state: {} }])) as unknown as Record<string, SampledEntity>;
      b.sample(frame, Object.fromEntries(Object.keys(at).map((id) => [id, { kind: 'human' }])) as unknown as Record<string, Entity>, { bounds: [-200, -200, 200, 200], levels: [], surfaces: [], obstacles: [], links: [] } as never, tick++, .05, 16 / 9, now, 1 / 30);
      if (now < .5) await loaded(); if (inner.stays > 0) stood = inner.stays; const key = inner.choice?.key; if (stood < Infinity && key && key !== keys.at(-1)?.[1]) keys.push([now, key]); }
    assert.ok(stood < 40, 'the first move was made'); const first = keys.findIndex(([, k]) => k.startsWith('scene:')); assert.ok(first > 0, 'a scene is followed'); assert.equal(first, 1, `straight to it: ${keys.map(([t, k]) => `${t.toFixed(1)} ${k}`).join(' | ')}`);
    assert.ok(keys[1]![0] - stood <= .3, `at once: ${(keys[1]![0] - stood).toFixed(2)} s`);
  } finally { line(); performance.now = clock; b.reset(); }
});
