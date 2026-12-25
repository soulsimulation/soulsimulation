import test from 'node:test';
import assert from 'node:assert/strict';
import { AdaptiveResolution, MIN_PIXEL_RATIO, softwareRenderer, steadyThirty, worldResolution } from '../src/adaptive-resolution.ts';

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

// #10205: while the look is on the goal is a steady 30 at full sharpness. Times are what the card needs for a frame.
/** A 60 Hz display that shows the last finished frame: the mean goes with the card, each frame lasts 16.7, 33.3 or 50 ms … */
function screen(card: () => number, hz = 60) {
  let done = 0, shown = 0;
  return () => { done += card(); const was = shown; shown = Math.max(shown + 1000 / hz, Math.ceil(done * hz / 1000 - 1e-6) * 1000 / hz); done = Math.max(done, shown - 1000 / hz); return shown - was; };
}
function look(a: AdaptiveResolution, ...parts: [seconds: number, ms: () => number, on?: boolean][]) {
  let t = performance.now(); const seen: { from: number; ratio: number }[] = [];
  for (const [seconds, ms, on = true] of parts) { const from = t; while (t < from + seconds * 1000) { a.frame(t, on); t += ms(); } seen.push({ from, ratio: a.pixelRatio }); }
  return seen;
}
const filled = (a: AdaptiveResolution, full: number, own = 4) => () => own + (full - own) * a.pixelRatio ** 2;
const one = () => worldResolution(fakeRenderer() as never, 1, true, false)!;

for (const [shown, how] of [['a frame waits for the display', (a: AdaptiveResolution, ms: number) => () => vsync(60, filled(a, ms)())], ['the display shows the last finished frame', (a: AdaptiveResolution, ms: number) => screen(filled(a, ms))]] as const) {
  test(`look on, 28 ms a frame stays at full size (${shown})`, () => {
    const a = one(); look(a, [600, how(a, 28)]);
    assert.deepEqual(a.log, []);
  });
  test(`look on, 36 ms a frame goes one step down and stays (${shown})`, () => {
    const a = one(), [first, rest] = look(a, [60, how(a, 36)], [1740, how(a, 36)]);
    assert.deepEqual([first.ratio, rest.ratio], [0.85, 0.85], JSON.stringify(a.log)); assert.ok(a.log.every((e) => e.ratio >= 0.85));
    // the full size is tried again for one window at a time, ever more seldom
    const tries = a.log.filter((e) => e.ratio === 1), back = a.log.filter((e) => e.t > tries[0]?.t && e.ratio < 1);
    assert.ok(tries.length >= 2 && tries.length <= 7, JSON.stringify(a.log)); assert.ok(tries.every((e, i) => back[i].t - e.t < 2200));
  });
  test(`look on, 90 ms a frame finds its size and does not swing (${shown})`, () => {
    const a = one(), [first, rest] = look(a, [60, how(a, 90)], [600, how(a, 90)]);
    assert.ok(filled(a, 90)() < 34 && filled(a, 90)() > 24 && first.ratio === rest.ratio, `${first.ratio} ${rest.ratio} ${JSON.stringify(a.log)}`);
    const later = a.log.filter((e) => e.t > rest.from);
    assert.ok(later.length <= 10 && later.every((e) => e.ratio <= first.ratio / 0.85 + 0.02), JSON.stringify(later));
  });
}
test('look on, slow for another reason than its size: the steps are undone', () => {
  const a = one(); look(a, [60, () => 50]);
  assert.deepEqual(a.log.map((e) => e.ratio), [0.85, 0.72, 0.61, 1]);
  // asked again after 2, 4 and 8 minutes, or at once when the frames have become slower still
  const b = one(); look(b, [1200, () => 50]); assert.equal(b.log.filter((e) => e.ratio === 1).length, 4, JSON.stringify(b.log)); assert.equal(b.pixelRatio, 1);
  const c = one(), cost = filled(c, 90), [, slower] = look(c, [30, () => 50], [30, cost]); assert.ok(slower.ratio < 0.65 && cost() < 40, JSON.stringify(c.log));
});
test('look on, one long frame a second leaves the full size alone', () => {
  const a = one(); let t = 0, next = 1000;
  const cost = () => { const ms = t < next ? vsync(60, filled(a, 28)()) : (next += 1000, 120); t += ms; return ms; };
  const [end] = look(a, [300, cost]);
  assert.equal(end.ratio, 1, JSON.stringify(a.log)); assert.deepEqual(a.log, []);
});
test('look on, the full size is back within 20 s when frames are quick again', () => {
  const a = one(), [slow, back] = look(a, [60, screen(filled(a, 90))], [20, () => 16.7]);
  assert.ok(slow.ratio < 0.6); assert.equal(back.ratio, 1, JSON.stringify(a.log));
});
for (const hz of [60, 72, 75, 90, 120, 144]) for (const full of [29, 33, 35, 45])
  test(`look on, ${full} ms a frame on a ${hz} Hz display: full size if that holds 30, else a steady one`, () => {
    // a display's own steps are not exact: a frame of 40.0 ms on a 75 Hz one is timed as 39.8 or 40.2
    const a = one(), next = screen(filled(a, full), hz); let off = 0, n = 0; const [, rest] = look(a, [60, next], [600, () => { const was = off; off = (n = n * 137 % 1009 + 1) % 60 / 100 - 0.3; return next() + off - was; }]);
    const later = a.log.filter((e) => e.t > rest.from); assert.ok(later.length <= 12, `${later.length} changes: ${JSON.stringify(later)}`);
    if (full <= 33) assert.deepEqual(a.log, []); else assert.ok(rest.ratio >= 0.7, `${rest.ratio}`);
  });
// A laptop: a 120 Hz screen on the mains; on battery it shows 60 or 30, and the card is slower. Times of the card at the screen's full size.
for (const [full, weak, hz, least] of [[20, 1.5, 60, 2], [24, 1.8, 60, 1.4], [24, 3, 60, 1], [32, 2, 60, 1.1], [24, 1.8, 30, 1.4], [24, 3, 30, 0.95], [32, 2, 30, 1.1]] as const)
  for (const waits of [false, true])
    test(`look on, the charger is pulled for 20 minutes and put back: ${full} ms, then ${full * weak} on a ${hz} Hz display${waits ? ', each frame waits for it' : ''}`, () => {
      const a = worldResolution(fakeRenderer() as never, 2, true, false)!, card = (k: number) => () => k * (5 + (full - 5) * (a.pixelRatio / 2) ** 2);
      const shown = (k: number, rate: number) => waits ? () => vsync(rate, card(k)()) : screen(card(k), rate), times: number[] = [], battery = shown(weak, hz);
      const [mains, , rest, back] = look(a, [60, shown(1, 120)], [15, battery], [1185, () => { const ms = battery(); times.push(ms); return ms; }], [16, shown(1, 120)]);
      const said = JSON.stringify(a.log), late = times.filter((ms) => ms > 40).length, changes = a.log.filter((e) => e.t > rest.from && e.t < back.from).length;
      assert.equal(mains.ratio, 2, said); assert.equal(back.ratio, 2, said); assert.ok(rest.ratio >= least, said);
      assert.ok(late < times.length * 0.1, `${late} of ${times.length} late`); assert.ok(changes <= 12, said);
    });
test('the look is switched while the page runs: another goal at once, without a reload', () => {
  const a = one(), cost = () => vsync(120, filled(a, 28)()), [off, on, again] = look(a, [60, cost, false], [30, cost], [60, cost, false]);
  assert.ok(off.ratio < 1, `for 60: ${off.ratio}`); assert.equal(on.ratio, 1, JSON.stringify(a.log)); assert.ok(again.ratio < 1);
});
test('a phone keeps the goal of 60, look on or off', () => {
  assert.deepEqual([[{ on: true }, 'full'], [{ on: true }, 'phone'], [{ on: false }, 'full'], [null, 'full']].map(([look, tier]) => steadyThirty(look as { on: boolean } | null, tier as string)), [true, false, false, false]);
});
test('look off: the goal, the sizes and the log are what they were', () => {
  // written down from the version before the look had a goal of its own
  for (const [full, said] of [[20, '0.85/33.3 1/16.7 0.85/33.3 0.92/16.7 0.85/33.3 1/16.7 0.85/33.3 0.92/16.7 0.85/33.3'], [36, '0.85/50 0.72/33.3 0.85/33.3'], [90, '0.85/100 0.72/66.7 0.61/50 0.52/50 0.5/33.3 0.52/33.3']] as const) {
    const a = one(); look(a, [120, () => vsync(60, filled(a, full)()), false]); assert.equal(a.log.map((e) => `${e.ratio}/${e.median}`).join(' '), said, `${full} ms`); assert.ok(a.log.every((e) => !('late' in e)));
  }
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
