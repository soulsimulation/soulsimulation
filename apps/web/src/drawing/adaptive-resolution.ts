// Lane PERF: adaptive resolution for new (entity) worlds. On the M3 Max the GPU time of littlemartians-two at dpr 2 is
// ~8.5 ms a frame (4.4 M triangles, ~460 textures); a small laptop's GPU is several times slower, so the same scene
// would run well under 60 fps at full retina resolution. Rendering at 1 instead of 2 drawing-buffer pixels per CSS
// pixel cut that GPU time by a third (8.6 → 5.8 ms), so the pixel ratio is the dial:
//   - every 2 s window the median rAF interval is compared with 60 frames a second, on any display (a phone in a world with very many things: 24 to 30, PHONE_PACE). The best pace ever
//     seen is not the goal: on a 120 Hz display it made 60 frames a second count as slow (#10205);
//   - two slow windows in a row (median > 1.3× that) step the pixel ratio down by 15%, never below 0.5;
//   - a step that does not make frames faster (CPU-bound) is undone, and no step down is tried for 2 min. Below 30 frames a
//     second a second step is tried before that is concluded: on a 60 Hz display a frame lasts 33.3 or 50 ms and nothing
//     between, so one step can save real time and show none. A view that holds 30 keeps its sharpness;
//   - with the new look on, and more than 1.5 pixels a point, look-sharpness.ts decides instead, from the moment the world opens;
//   - two good windows bring it back up to twice the pixels, so from 0.5 to 2 takes four steps, about 16 s;
//   - a step up that makes it slow is undone at once. For a minute it then tries only sizes between the two, and each
//     further minute's wait is twice as long (8 min at most), so a slow machine settles and does not swing.
// A fast machine never leaves its device ratio (capped at 2, as before). Nothing adapts in the first 8 s (loading). After
// that a window with a stall (one frame over 250 ms and over 4× the window's median: a hitch, a hidden tab) does not
// count, but a renderer that is slow on every frame does: SwiftShader drew Eden at about 2 fps and, when every 2 s
// window held a frame over 250 ms, it never stepped down. A software renderer (SwiftShader, llvmpipe: no GPU) starts at
// 0.5 and LiveWorld turns its shadows off. `?dpr=fixed` turns it off; `?dpr=<n>` pins a ratio.
import type * as THREE from 'three';
import { cardGone } from '../start/arrival-marks.ts';
import { LookSharpness } from './look-sharpness.ts';

const q = typeof location !== 'undefined' ? new URLSearchParams(location.search) : new URLSearchParams();
const MODE = q.get('dpr');
/** The lowest pixel ratio adaptive resolution steps down to, and where a software renderer starts. */
export const MIN_PIXEL_RATIO = 0.5;

/** The pace the page steers for, in ms a frame: slower than `slow` it goes softer, quicker than `good` it goes sharper; slower than `holds` a
 *  second step is tried before one that did not help is undone. */
export type Pace = { slow: number; good: number; holds: number };
const GOAL = 1000 / 60;
/** Steady 60 a second is good enough on any display. */
const STEADY_60: Pace = { slow: GOAL * 1.3, good: GOAL * 1.15, holds: 1000 / 30 * 1.1 };
/** In a world with very many things a phone steers for 24 to 30 a second (#8120): an iPhone 12 draws Eden at some 25 to 30 and never at 60, so with the pace of a computer the
 *  picture went down to its floor, 195 pixels across, for the 4 ms of 41 that pixels cost there. */
export const PHONE_PACE: Pace = { slow: 1000 / 24, good: 1000 / 28, holds: 1000 / 24 * 1.1 };
const UP = Math.SQRT2, HOLD = 60_000, HOLD_MOST = 480_000;

/** A WebGL renderer string that names a software rasterizer (no GPU): SwiftShader, llvmpipe, softpipe and Windows' own (WARP), which
 *  calls itself "Microsoft Basic Render Driver" (Microsoft's DXGI overview; Firefox's SanitizeRenderer.cpp). */
export function softwareRenderer(name: string | null | undefined) {
  return !!name && /swiftshader|llvmpipe|softpipe|software|microsoft basic render/i.test(name);
}
/** The renderer's WebGL renderer string (unmasked where the browser allows it); null when it cannot be read. */
export function rendererName(renderer: THREE.WebGLRenderer): string | null {
  try {
    const gl = renderer.getContext(), x = gl.getExtension('WEBGL_debug_renderer_info');
    return String(gl.getParameter(x ? x.UNMASKED_RENDERER_WEBGL : gl.RENDERER) ?? '') || null;
  } catch { return null; }
}

/** W2b: screenshots use one drawing-buffer pixel per requested viewport pixel, even on slow GPUs. A software renderer
 *  (not in shot mode) starts at MIN_PIXEL_RATIO. */
export function worldResolution(renderer: THREE.WebGLRenderer, deviceRatio: number, entityWorld: boolean, shotMode: boolean, software = false) {
  const start = shotMode ? 1 : software ? Math.min(deviceRatio, MIN_PIXEL_RATIO) : Math.min(deviceRatio, 2);
  renderer.setPixelRatio(start);
  return entityWorld && !shotMode ? new AdaptiveResolution(renderer, deviceRatio, start) : null;
}

export class AdaptiveResolution {
  private readonly max: number;
  private ratio: number;
  private last = 0;
  private window: number[] = [];
  private windowStart = 0;
  private slowRuns = 0;
  private goodRuns = 0;
  private raised: { from: number; at: number } | null = null;   // the last step up, until it has stood for 6 s
  private tooMuch = Infinity;                                   // a ratio that proved too much, until heldUntil
  private heldUntil = 0;
  private hold = HOLD;                                          // how long the next one is held
  private noDownUntil = 0;
  private look: LookSharpness | null = null;
  private lastDown: { from: number; median: number; again?: boolean } | null = null;
  private readonly started = performance.now();
  readonly log: { t: number; ratio: number; median: number }[] = [];
  // An explicit field, not a parameter property, so Node's strip-only TypeScript loader can run the tests.
  private readonly renderer: THREE.WebGLRenderer;
  /** What it steers for; the page sets a phone's own where that holds. */
  pace = STEADY_60;

  constructor(renderer: THREE.WebGLRenderer, deviceRatio: number, start?: number) {
    this.renderer = renderer;
    this.max = Math.min(deviceRatio, 2);
    const pinned = MODE && Number.isFinite(Number(MODE)) ? Math.max(0.5, Math.min(2, Number(MODE))) : null;
    this.ratio = pinned ?? start ?? this.max;
    if (pinned) renderer.setPixelRatio(pinned);
  }
  get pixelRatio() { return this.ratio; }
  get enabled() { return MODE !== 'fixed' && !(MODE && Number.isFinite(Number(MODE))); }

  /** In place of `frame` when one was not drawn: the time up to the next says nothing of the renderer, neither that it is quick nor that it is slow. */
  undrawn() { this.last = 0; }
  /** Call once per rendered frame; `look`: the new look is on; `least`: the lowest ratio this page may come to. */
  frame(now: number, look = false, least = MIN_PIXEL_RATIO) {
    if (!this.enabled) return;
    least = Math.min(this.max, Math.ceil(least * 100) / 100); if (this.ratio < least) this.set(least, now, 0);
    const took = this.last ? now - this.last : 0; this.last = now;
    if (look && this.max > 1.5) {
      this.window = []; this.windowStart = 0; this.look ??= new LookSharpness(this.max, MIN_PIXEL_RATIO);
      if (!cardGone()) { this.look.closed(); return; }
      const to = this.look.next(now, took, this.ratio); if (to) this.set(to.ratio, now, to.ms);
      return;
    }
    this.look = null; if (took) this.window.push(took);
    if (!this.windowStart) this.windowStart = now;
    // a window is 2 s, held open (up to 10 s) until it has 3 frames, so a renderer at 1 fps is judged too
    if (now - this.windowStart < 2000 || (this.window.length < 3 && now - this.windowStart < 10_000)) return;
    const iv = this.window; this.window = []; this.windowStart = now;
    if (iv.length < 3 || now - this.started < 8000) { this.slowRuns = 0; return; }
    const s = [...iv].sort((a, b) => a - b), median = s[s.length >> 1];
    // a stall (one long frame among quicker ones) says nothing of the renderer; a frame that is slow like the rest does
    if (s[s.length - 1] > Math.max(250, median * 4)) { this.slowRuns = 0; return; }
    const slow = median > this.pace.slow, good = median < this.pace.good;
    // a step down that did not help: the frame is CPU-bound, fewer pixels only blur it; undo and leave it for 2 min
    if (this.lastDown) {
      const d = this.lastDown; this.lastDown = null;
      if (median > d.median * 0.95) {
        this.slowRuns = 0;
        if (median > this.pace.holds && !d.again && this.ratio > least) { this.lastDown = { ...d, again: true }; this.set(Math.max(least, this.ratio * 0.85), now, median); }
        else { this.noDownUntil = now + 120_000; this.set(d.from, now, median); }
        return;
      }
    }
    const up = this.raised; if (up && now - up.at > 6000) this.raised = null;
    if (slow) {
      this.goodRuns = 0;
      if (this.raised) {   // the step up was too much: back to what was good
        this.tooMuch = this.ratio; this.raised = null; this.slowRuns = 0;
        if (now > this.heldUntil) { this.heldUntil = now + this.hold; this.hold = Math.min(HOLD_MOST, this.hold * 2); }
        this.set(up!.from, now, median);
      } else if (++this.slowRuns >= 2) {
        this.slowRuns = 0;
        if (now > this.noDownUntil && this.ratio > least) { this.lastDown = { from: this.ratio, median }; this.set(Math.max(least, this.ratio * 0.85), now, median); }
      }
      return;
    }
    this.slowRuns = 0;
    // frames between good and slow neither add to the good ones nor undo them
    if (!good || ++this.goodRuns < 2) return;
    this.goodRuns = 0;
    if (this.ratio >= this.max) { this.hold = HOLD; return; }
    if (now > this.heldUntil) this.tooMuch = Infinity;
    let next = Math.min(this.max, this.ratio * UP);
    if (next > this.tooMuch * 0.97) { next = Math.sqrt(this.ratio * this.tooMuch); if (next < this.ratio * 1.08) return; }
    this.raised = { from: this.ratio, at: now }; this.set(next, now, median);
  }
  private set(r: number, now: number, median: number) {
    r = Math.round(r * 100) / 100;
    if (Math.abs(r - this.ratio) < 0.01) return;
    this.ratio = r; this.renderer.setPixelRatio(r);
    this.log.push({ t: Math.round(now), ratio: r, median: Math.round(median * 10) / 10 });
  }
}
