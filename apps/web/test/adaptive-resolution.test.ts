import test from 'node:test';
import assert from 'node:assert/strict';
import { AdaptiveResolution, MIN_PIXEL_RATIO, SHARP, softwareRenderer, worldResolution } from '../src/adaptive-resolution.ts';

const fakeRenderer = () => { const r = { ratio: 0, setPixelRatio(v: number) { r.ratio = v; } }; return r; };
/** Frames every `ms` (with a little jitter) for `seconds`, from performance.now() as the controller's own clock. */
function run(a: AdaptiveResolution, ms: number | ((t: number) => number), seconds: number) {
  let t = performance.now();
  const end = t + seconds * 1000;
  for (let i = 0; t < end; i++) { a.frame(t); t += (typeof ms === 'number' ? ms : ms(t)) + (i % 3) * 0.1; }
}

// fill-bound: the frame time goes with the drawn pixels, so each step down helps
const fillBound = (a: AdaptiveResolution, msAt1: number) => () => msAt1 * a.pixelRatio ** 2;

test('a renderer slow from its first frame (2 fps) steps down below 1, to the floor', () => {
  const r = fakeRenderer();
  const a = worldResolution(r as never, 2, true, false)!;
  run(a, fillBound(a, 500 / 4), 120);
  assert.ok(a.log.some((e) => e.ratio < 1), `stepped below 1: ${JSON.stringify(a.log)}`);
  assert.equal(a.pixelRatio, MIN_PIXEL_RATIO);
  assert.equal(r.ratio, MIN_PIXEL_RATIO);
});

test('a renderer at 1 fps is judged too (a window waits for 3 frames)', () => {
  const a = worldResolution(fakeRenderer() as never, 1, true, false)!;
  run(a, fillBound(a, 1000), 90);
  assert.ok(a.pixelRatio < 1, `ratio ${a.pixelRatio}`);
});

test('a fast renderer never leaves its device ratio, stalls included', () => {
  const a = worldResolution(fakeRenderer() as never, 2, true, false)!;
  // 60 fps with a 600 ms hitch every 5 s
  let next = performance.now() + 5000;
  run(a, (t) => (t > next ? (next = t + 5000, 600) : 16.7), 120);
  assert.deepEqual(a.log, []);
  assert.equal(a.pixelRatio, 2);
});

test('a step down that does not help (CPU-bound) is undone', () => {
  const a = worldResolution(fakeRenderer() as never, 2, true, false)!;
  run(a, 500, 60);
  assert.equal(a.pixelRatio, 2);
  assert.deepEqual(a.log.map((e) => e.ratio), [1.7, 1.44, 2]);   // below 30 frames a second two steps are tried
  assert.ok(a.log[2].t - a.log[0].t < 6000, `back after ${a.log[2].t - a.log[0].t} ms`);
});

// #10205: the page steers for 60 frames a second, not for the best pace it ever had.
const vsync = (hz: number, ms: number) => Math.ceil(ms * hz / 1000 - 1e-6) * 1000 / hz;
/** One clock over several stretches, each with its own frame time. */
function stretches(a: AdaptiveResolution, ...parts: [seconds: number, ms: (t: number) => number][]) {
  let t = performance.now(), i = 0; const seen: { from: number; ratio: number }[] = [];
  for (const [seconds, ms] of parts) { const from = t; while (t < from + seconds * 1000) { a.frame(t); t += ms(t) + (i++ % 3) * 0.1; } seen.push({ from, ratio: a.pixelRatio }); }
  return seen;
}

test('a 120 Hz display, quick at first and then steady at 60, stays sharp', () => {
  const a = worldResolution(fakeRenderer() as never, 2, true, false)!;
  stretches(a, [20, () => 8.3], [120, () => 16.7]);
  assert.deepEqual(a.log, []);
});

for (const [name, after] of [['quick frames at 120 Hz', () => 8.3], ['steady 60', () => 16.7], ['frames wavering between 14 and 22 ms', (t: number) => [18.2, 14, 22, 18.3, 17][Math.floor(t / 17) % 5]]] as const)
  test(`after a slow minute the full size is back within 20 s: ${name}`, () => {
    const a = worldResolution(fakeRenderer() as never, 2, true, false)!;
    const [, slow, back] = stretches(a, [12, () => 8.3], [60, () => 60 * a.pixelRatio ** 2 + 22], [20, after]);
    assert.ok(slow.ratio < 1, `went down: ${slow.ratio}`);
    assert.equal(back.ratio, 2, JSON.stringify(a.log));
  });

test('a machine that is slow at full size settles below it and does not swing', () => {
  const a = worldResolution(fakeRenderer() as never, 2, true, false)!;
  const cost = () => vsync(120, 4 + 30 * (a.pixelRatio / 2) ** 2);   // 60 a second up to about 1.3
  const [, rest] = stretches(a, [120, cost], [600, cost]);
  assert.ok(rest.ratio > 0.9 && rest.ratio < 1.31, `${rest.ratio} ${JSON.stringify(a.log)}`);
  const back = a.log.filter((e) => e.t > rest.from && e.median > 21.7).length;
  assert.ok(back <= 9, `${back} sizes that proved too much in ten minutes: ${JSON.stringify(a.log)}`);
});

for (const full of [45, 60])
  test(`a 60 Hz display, ${full} ms a frame at full size: goes down until 30 a second holds, and stays`, () => {
    const a = worldResolution(fakeRenderer() as never, 2, true, false)!;
    const cost = () => vsync(60, 4 + (full - 4) * (a.pixelRatio / 2) ** 2);
    const [, rest] = stretches(a, [60, cost], [900, cost]);
    assert.ok(cost() < 33.4 && rest.ratio === 1.44, `${rest.ratio}, ${cost()} ms`);
    // 60 a second is still tried for, every 2 minutes for one window, and never slower than 30
    const later = a.log.filter((e) => e.t > rest.from);
    assert.ok(later.length <= 16 && later.every((e) => e.median < 33.6 && e.ratio >= 1.22), JSON.stringify(later));
  });

test('a 60 Hz display, 34 ms a frame at full size: holds 30 after one step and gets no softer for 60', () => {
  const a = worldResolution(fakeRenderer() as never, 2, true, false)!;
  const [first, rest] = stretches(a, [60, () => vsync(60, 4 + 30 * (a.pixelRatio / 2) ** 2)], [900, () => vsync(60, 4 + 30 * (a.pixelRatio / 2) ** 2)]);
  assert.deepEqual([first.ratio, rest.ratio], [1.7, 1.7]);
});

test('nothing adapts in the first 8 s', () => {
  const a = worldResolution(fakeRenderer() as never, 2, true, false)!;
  run(a, 500, 7.5);
  assert.deepEqual(a.log, []);
});

test('a software renderer starts at the floor; shot mode stays at 1', () => {
  const r = fakeRenderer();
  const a = worldResolution(r as never, 2, true, false, true)!;
  assert.equal(r.ratio, MIN_PIXEL_RATIO);
  assert.equal(a.pixelRatio, MIN_PIXEL_RATIO);
  assert.equal(worldResolution(r as never, 2, false, false, true), null);
  assert.equal(r.ratio, MIN_PIXEL_RATIO);
  worldResolution(r as never, 2, true, true, true);
  assert.equal(r.ratio, 1);
});

test('software renderer strings', () => {
  for (const s of ['ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device (LLVM 10.0.0) (0x0000C0DE)), SwiftShader driver)', 'llvmpipe (LLVM 15.0.7, 256 bits)', 'Google SwiftShader', 'Software Rasterizer'])
    assert.equal(softwareRenderer(s), true, s);
  for (const s of ['ANGLE (Apple, ANGLE Metal Renderer: Apple M3 Max, Unspecified Version)', 'NVIDIA GeForce RTX 3080/PCIe/SSE2', 'ANGLE (Intel, Mesa Intel(R) UHD Graphics 620 (KBL GT2), OpenGL 4.6)', '', null])
    assert.equal(softwareRenderer(s), false, String(s));
});

test('frames that were not drawn count neither as quick nor as slow', () => {
  const counted = worldResolution(fakeRenderer() as never, 2, true, false, true)!, told = worldResolution(fakeRenderer() as never, 2, true, false, true)!, quick = worldResolution(fakeRenderer() as never, 2, true, false)!;
  run(counted, 16.5, 20); assert.ok(counted.pixelRatio > MIN_PIXEL_RATIO, 'taken for a quick renderer');
  let t = performance.now(); for (const end = t + 20_000; t < end; t += 16.5) told.undrawn(); told.frame(t); assert.equal(told.pixelRatio, MIN_PIXEL_RATIO); assert.deepEqual(told.log, []);
  // a third of a second without a frame, then one, over and over: the time in between is not the renderer's
  t = performance.now(); for (const end = t + 40_000; t < end; t += 16.5) { for (let i = 0; i < 20; i++, t += 16.5) quick.undrawn(); quick.frame(t); } assert.deepEqual(quick.log, []);
});

/** Ten minutes of a machine whose picture takes `4 + full * (drawn pixels / all pixels)` ms, on a display of `hz`. */
function settles(look: boolean, full: number, ratio = 2, hz = 60) {
  const a = worldResolution(fakeRenderer() as never, ratio, true, false)!; let t = performance.now();
  for (const end = t + 600_000; t < end; t += vsync(hz, 4 + full * (a.pixelRatio / ratio) ** 2)) a.frame(t, look);
  return { low: Math.min(ratio, ...a.log.map((e) => e.ratio)), log: a.log };
}
/** The middle picture times the page saw on an M1 Pro, by pixel ratio, in two large worlds with the new look. */
const EDEN = [[1.04, 19], [1.22, 21.9], [1.44, 25.5], [1.7, 30], [2, 36.4]], MARTIANS = [[1.04, 20.4], [1.22, 23.4], [1.44, 26.9], [1.7, 32.4], [2, 39.9]];
const laptop = (a: AdaptiveResolution, world: number[][], add = 0) => () => { const i = Math.max(1, world.findIndex(([r]) => r >= a.pixelRatio)), [r0, m0] = world[i - 1], [r1, m1] = world[i]; return m0 + (m1 - m0) * (a.pixelRatio - r0) / (r1 - r0) + add; };
const stands = (look: boolean, world: number[][]) => { const a = worldResolution(fakeRenderer() as never, 2, true, false)!; let t = performance.now(); for (const end = t + 300_000, ms = laptop(a, world); t < end; t += ms()) a.frame(t, look); return a.log.map((e) => e.ratio); };

test('with the new look a view that holds 38 pictures a second at SHARP gets no softer', () => {
  for (const full of [40, 32, 26]) { const { low, log } = settles(true, full, 2, 120); assert.ok(low >= SHARP, `${full} ms: ${JSON.stringify(log)}`); }
  assert.ok(settles(false, 40, 2, 120).low < SHARP, 'without the look it goes on down');
});

test('a laptop that holds 38 a second at SHARP goes there in two steps and moves no more; one that does not goes on as without the look', () => {
  assert.deepEqual(stands(true, EDEN), [1.7, SHARP]);
  assert.ok(stands(false, EDEN).some((r) => r < SHARP), 'without the look it goes on down');
  assert.deepEqual(stands(true, MARTIANS), stands(false, MARTIANS)); assert.ok(stands(true, MARTIANS).includes(1.04));
});

test('a machine far too slow for SHARP goes as low with the look as without it', () => {
  for (const full of [60, 150, 400, 1000]) { const on = settles(true, full), off = settles(false, full); assert.ok(on.low < SHARP, `${full} ms: ${JSON.stringify(on.log)}`); assert.deepEqual(on.log.map((e) => e.ratio), off.log.map((e) => e.ratio), `${full} ms`); }
  const later = worldResolution(fakeRenderer() as never, 2, true, false)!; let t = performance.now();
  for (const [seconds, add] of [[60, 0], [30, 30]]) for (const end = t + seconds * 1000, ms = laptop(later, EDEN, add); t < end; t += ms()) later.frame(t, true);
  assert.ok(later.pixelRatio < SHARP, `slower while it stands at SHARP: ${JSON.stringify(later.log)}`);
});

test('once at SHARP it stays for a minute, however quick the pictures get', () => {
  const a = worldResolution(fakeRenderer() as never, 2, true, false)!; let t = performance.now();
  for (const ms = laptop(a, EDEN); a.pixelRatio !== SHARP; t += ms()) a.frame(t, true);
  const there = t; for (const end = t + 58_000; t < end; t += 16.6) a.frame(t, true);
  assert.equal(a.pixelRatio, SHARP, JSON.stringify(a.log));
  for (const end = t + 12_000; t < end; t += 16.6) a.frame(t, true);
  assert.equal(a.pixelRatio, 2); assert.ok(a.log.at(-1)!.t - there >= 59_900);
});

test('a machine that is quick at SHARP and slow above it tries a larger size once a minute at most', () => {
  const { log } = settles(true, 24, 2, 60), ups = log.filter((e, i) => i && e.ratio > log[i - 1].ratio);
  assert.ok(ups.length <= 10 && ups.every((e, i) => !i || e.t - ups[i - 1].t >= 60_000), JSON.stringify(log));
});

test('a phone and a screen of few pixels a point are judged as before, look or no look', () => {
  for (const ratio of [1, 1.25, 1.5]) for (const full of [24, 40, 150]) assert.deepEqual(settles(true, full, ratio).log.map((e) => e.ratio), settles(false, full, ratio).log.map((e) => e.ratio), `${ratio}, ${full} ms`);
});
