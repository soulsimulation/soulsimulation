import test from 'node:test';
import assert from 'node:assert/strict';
import { AdaptiveResolution, MIN_PIXEL_RATIO, PHONE_PACE, softwareRenderer, worldResolution } from '../src/drawing/adaptive-resolution.ts';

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
  for (const s of ['ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device (LLVM 10.0.0) (0x0000C0DE)), SwiftShader driver)', 'llvmpipe (LLVM 15.0.7, 256 bits)', 'Google SwiftShader', 'Software Rasterizer',
    'Microsoft Basic Render Driver', 'ANGLE (Microsoft, Microsoft Basic Render Driver (0x0000008C) Direct3D11 vs_5_0 ps_5_0, D3D11)', 'ANGLE (Microsoft Basic Render Driver Direct3D11 vs_5_0 ps_5_0)'])
    assert.equal(softwareRenderer(s), true, s);
  for (const s of ['ANGLE (Apple, ANGLE Metal Renderer: Apple M3 Max, Unspecified Version)', 'NVIDIA GeForce RTX 3080/PCIe/SSE2', 'ANGLE (Intel, Mesa Intel(R) UHD Graphics 620 (KBL GT2), OpenGL 4.6)',
    'ANGLE (Intel, Intel(R) UHD Graphics 620 (0x00005917) Direct3D11 vs_5_0 ps_5_0, D3D11)', 'ANGLE (NVIDIA, NVIDIA GeForce RTX 3080 (0x00002206) Direct3D11 vs_5_0 ps_5_0, D3D11)', 'ANGLE (Qualcomm, Adreno (TM) 690 Direct3D11 vs_5_0 ps_5_0, D3D11)', '', null])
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
  return { ratio: a.pixelRatio, log: a.log };
}
test('a phone and a screen of few pixels a point are judged as before, look or no look', () => {
  for (const ratio of [1, 1.25, 1.5]) for (const full of [24, 40, 150]) assert.deepEqual(settles(true, full, ratio).log.map((e) => e.ratio), settles(false, full, ratio).log.map((e) => e.ratio), `${ratio}, ${full} ms`);
});

test('with the look the opening is waited for: what goes on behind the card says nothing', () => {
  const a = worldResolution(fakeRenderer() as never, 2, true, false)!; let t = performance.now(); assert.ok(t < 19_000, 'the arrival still goes on');
  for (const end = t + 15_000; t < end; t += 300) a.frame(t, true); assert.deepEqual(a.log, []);
});

test('#8120: a page that says its least ratio never gets softer, however slow it is, and is raised to it at once', () => {
  const a = worldResolution(fakeRenderer() as never, 1.5, true, false)!, slow = fillBound(a, 45);
  let t = performance.now(); const go = (s: number, least?: number) => { for (const end = t + s * 1000; t < end; t += slow()) a.frame(t, false, least); };
  go(90, 500 / 390); assert.equal(a.pixelRatio, 1.29); assert.ok(a.log.every((e) => e.ratio >= 1.29), JSON.stringify(a.log));
  go(60); assert.ok(a.pixelRatio < 1, `without it ${a.pixelRatio}`);
  go(0.1, 500 / 390); assert.equal(a.pixelRatio, 1.29); go(0.1, 9); assert.equal(a.pixelRatio, 1.5, 'nor above what the page draws at most');
});

test('#8120: a phone steers for 24 to 30 a second: it keeps its size while that holds, and goes softer only below', () => {
  const at = (ms: (r: number) => number, pace?: typeof PHONE_PACE) => { const a = worldResolution(fakeRenderer() as never, 1.5, true, false)!; if (pace) a.pace = pace; stretches(a, [300, () => ms(a.pixelRatio)]); return a; };
  // an iPhone 12 in Eden: some 33 ms, of which the pixels take a tenth
  const eden = (r: number) => 33.3 + (r > 1.2 ? 4 : 0); assert.deepEqual(at(eden, PHONE_PACE).log, []); assert.ok(Math.min(...at(eden).log.map((e) => e.ratio)) < 1.3, 'as it was, it went down for a pace it never reached');
  const heavy = (r: number) => 10 + 45 * (r / 1.5) ** 2, soft = at(heavy, PHONE_PACE); assert.ok(heavy(soft.pixelRatio) < 1000 / 24 && soft.pixelRatio > 1.1, `${soft.pixelRatio}`);
  const relieved = worldResolution(fakeRenderer() as never, 1.5, true, false)!; relieved.pace = PHONE_PACE; stretches(relieved, [60, () => heavy(relieved.pixelRatio)], [150, () => 25]); assert.equal(relieved.pixelRatio, 1.5, 'and back up where there is room');
});
