// Lane PERF: adaptive resolution for new (entity) worlds. On the M3 Max the GPU time of littlemartians-two at dpr 2 is
// ~8.5 ms a frame (4.4 M triangles, ~460 textures); a small laptop's GPU is several times slower, so the same scene
// would run well under 60 fps at full retina resolution. Rendering at 1 instead of 2 drawing-buffer pixels per CSS
// pixel cut that GPU time by a third (8.6 → 5.8 ms), so the pixel ratio is the dial:
//   - every 2 s window the median rAF interval is compared with 60 frames a second, on any display. The best pace ever
//     seen is not the goal: on a 120 Hz display it made 60 frames a second count as slow (#10205);
//   - two slow windows in a row (median > 1.3× that) step the pixel ratio down by 15%, never below 0.5;
//   - a step that does not make frames faster (CPU-bound) is undone, and no step down is tried for 2 min. Below 30 frames a
//     second a second step is tried before that is concluded: on a 60 Hz display a frame lasts 33.3 or 50 ms and nothing
//     between, so one step can save real time and show none. A view that holds 30 keeps its sharpness;
//   - two good windows bring it back up to twice the pixels, so from 0.5 to 2 takes four steps, about 16 s;
//   - a step up that makes it slow is undone at once. For a minute it then tries only sizes between the two, and each
//     further minute's wait is twice as long (8 min at most), so a slow machine settles and does not swing.
// While the full look of a world is on (a phone's has little to gain and keeps the goal above), the goal is a steady 30 at full sharpness instead (#10205), read anew at every frame:
//   - a window is slow when more than 10% of its frames last over 43 ms, or the mean is over 35; what a step gained is read from the mean, since on
//     a 60 Hz display the median says 33.3 or 50 ms and nothing between;
//   - a frame lasts 33.3 ms there whether there is room or not. So the size that was slow is left alone for a minute and
//     then tried for one window, and again after waits that double (8 min at most). Where frames are so quick that the
//     step up would hold 30 even if all of the time went with the pixels, it is taken at once: a charger was plugged in;
//   - the slower the frames, the larger the step down, so a fine screen on battery is not slow for long;
//   - a display held at 30 shows 33.3 or 66.7 ms and nothing between, so a third step is tried before it is concluded that
//     fewer pixels do not help. That is asked again after waits that double too, or once the frames have become slower still.
// A fast machine never leaves its device ratio (capped at 2, as before). Nothing adapts in the first 8 s (loading). After
// that a window with a stall (one frame over 250 ms and over 4× the window's median: a hitch, a hidden tab) does not
// count, but a renderer that is slow on every frame does: SwiftShader drew Eden at about 2 fps and, when every 2 s
// window held a frame over 250 ms, it never stepped down. A software renderer (SwiftShader, llvmpipe: no GPU) starts at
// 0.5 and LiveWorld turns its shadows off. `?dpr=fixed` turns it off; `?dpr=<n>` pins a ratio.
import type * as THREE from 'three';

const q = typeof location !== 'undefined' ? new URLSearchParams(location.search) : new URLSearchParams();
const MODE = q.get('dpr');
/** The lowest pixel ratio adaptive resolution steps down to, and where a software renderer starts. */
export const MIN_PIXEL_RATIO = 0.5;

/** The pace the page steers for, ms a frame: steady 60 a second is good enough on any display. */
const GOAL = 1000 / 60, SLOW = GOAL * 1.3, GOOD = GOAL * 1.15, HOLDS_30 = 1000 / 30 * 1.1;
/** The pace while the look is on: a frame over LATE ms is late, and the share of late ones tells a slow window and a good one. */
// No display's own step may lie on the limit: 40.0 ms is three pictures of a 75 Hz one, 41.7 five of a 120 Hz one. Those are
// late only if there are so many that the mean of the frames in time says it.
const LATE = 43, LATE_SLOW = 0.1, LATE_GOOD = 0.05, MEAN_30 = 35;
const STEP = 0.85, STEP_MOST = 0.6, NO_DOWN = 120_000;
const UP = Math.SQRT2, HOLD = 60_000, HOLD_MOST = 480_000;

/** A WebGL renderer string that names a software rasterizer (no GPU): SwiftShader, llvmpipe, softpipe. */
export function softwareRenderer(name: string | null | undefined) {
  return !!name && /swiftshader|llvmpipe|softpipe|software/i.test(name);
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

/** Whether the page steers for a steady 30 at full sharpness: while the full look is on. */
export const steadyThirty = (look: { on: boolean } | null | undefined, tier: string) => tier === 'full' && !!look?.on;

export class AdaptiveResolution {
  private readonly max: number;
  private ratio: number;
  private last = 0;
  private window: number[] = [];
  private windowStart = 0;
  private slowRuns = 0;
  private goodRuns = 0;
  private raised: { from: number; at: number; pace: number } | null = null;   // the last step up, until it has stood for 6 s
  private up = { at: -Infinity, pace: 0 };                      // the same, for good
  private quick = HOLDS_30;                                     // for 30: only a quicker pace than this takes a step up at once
  private tooMuch = Infinity;                                   // a ratio that proved too much, until heldUntil
  private heldUntil = 0;
  private hold = HOLD;                                          // how long the next one is held
  private noDownUntil = 0;
  private noDown = NO_DOWN;                                     // how long no step down is tried the next time none helped
  private noDownPace = Infinity;                                // the pace that was found not to go with the pixels
  private lastDown: { from: number; pace: number; again?: number } | null = null;
  private thirty = false;
  private readonly started = performance.now();
  private late = 0;
  readonly log: { t: number; ratio: number; median: number; /** % of late frames, while the look is on */ late?: number }[] = [];
  // An explicit field, not a parameter property, so Node's strip-only TypeScript loader can run the tests.
  private readonly renderer: THREE.WebGLRenderer;

  constructor(renderer: THREE.WebGLRenderer, deviceRatio: number, start?: number) {
    this.renderer = renderer;
    this.max = Math.min(deviceRatio, 2);
    const pinned = MODE && Number.isFinite(Number(MODE)) ? Math.max(0.5, Math.min(2, Number(MODE))) : null;
    this.ratio = pinned ?? start ?? this.max;
    if (pinned) renderer.setPixelRatio(pinned);
  }
  get pixelRatio() { return this.ratio; }
  get enabled() { return MODE !== 'fixed' && !(MODE && Number.isFinite(Number(MODE))); }

  /** Call once per rendered frame; `thirty` as steadyThirty says. */
  frame(now: number, thirty = false) {
    if (!this.enabled) return;
    if (thirty !== this.thirty) {   // another goal: what was learned for the old one does not count
      this.thirty = thirty; this.window = []; this.windowStart = this.last = 0; this.slowRuns = this.goodRuns = 0;
      this.raised = this.lastDown = null; this.tooMuch = Infinity; this.heldUntil = this.noDownUntil = 0; this.hold = HOLD; this.noDown = NO_DOWN; this.noDownPace = Infinity; this.quick = HOLDS_30; this.up.at = -Infinity;
    }
    if (this.last) this.window.push(now - this.last);
    this.last = now;
    if (!this.windowStart) this.windowStart = now;
    // a window is 2 s, held open (up to 10 s) until it has 3 frames, so a renderer at 1 fps is judged too
    if (now - this.windowStart < 2000 || (this.window.length < 3 && now - this.windowStart < 10_000)) return;
    const iv = this.window; this.window = []; this.windowStart = now;
    if (iv.length < 3 || now - this.started < 8000) { this.slowRuns = 0; return; }
    const s = [...iv].sort((a, b) => a - b), median = s[s.length >> 1];
    // a stall (one long frame among quicker ones) says nothing of the renderer; a frame that is slow like the rest does
    if (s[s.length - 1] > Math.max(250, median * 4)) { this.slowRuns = 0; return; }
    const late = iv.filter((ms) => ms > LATE).length / iv.length, pace = thirty ? iv.reduce((a, b) => a + b, 0) / iv.length : median;
    // a late frame counts in the share, not in the mean as well: a hitch a second would leave a quick page soft for good
    const inTime = iv.filter((ms) => ms <= LATE), usual = inTime.length ? inTime.reduce((a, b) => a + b, 0) / inTime.length : Infinity;
    const slow = thirty ? late > LATE_SLOW || usual > MEAN_30 : median > SLOW, good = thirty ? late <= LATE_GOOD && usual <= MEAN_30 : median < GOOD;
    this.late = late;
    // a step down that did not help: the frame is CPU-bound, fewer pixels only blur it; undo and leave it for 2 min
    if (this.lastDown) {
      const d = this.lastDown; this.lastDown = null;
      if (pace > d.pace * 0.95 && (slow || !thirty)) {
        this.slowRuns = 0;
        const again = (d.again ?? 0) + 1;
        if ((thirty || median > HOLDS_30) && again < (thirty ? 3 : 2) && this.ratio > MIN_PIXEL_RATIO) this.down({ ...d, again }, pace, now, median);
        else {
          this.noDownUntil = now + this.noDown;
          if (thirty) { this.tooMuch = Infinity; this.noDown = Math.min(HOLD_MOST, this.noDown * 2); this.noDownPace = d.pace; }
          this.set(d.from, now, median);
        }
        return;
      }
      if (thirty) { this.noDownUntil = 0; this.noDown = NO_DOWN; this.noDownPace = Infinity; }   // it helped: the next one may too
    }
    const up = this.raised; if (up && now - up.at > 6000) this.raised = null;
    if (slow) {
      this.goodRuns = 0;
      if (this.raised) {   // the step up was too much: back to what was good
        this.tooMuch = this.ratio; this.quick = Math.min(this.quick, this.raised.pace * 0.8); this.raised = null; this.slowRuns = 0;
        if (now > this.heldUntil) { this.heldUntil = now + this.hold; this.hold = Math.min(HOLD_MOST, this.hold * 2); }
        this.set(up!.from, now, median);
      } else if (++this.slowRuns >= 2) {
        this.slowRuns = 0;
        if ((now > this.noDownUntil || pace > this.noDownPace * 1.2) && this.ratio > MIN_PIXEL_RATIO) this.down({ from: this.ratio, pace }, pace, now, median);
      }
      return;
    }
    this.slowRuns = 0;
    // frames between good and slow neither add to the good ones nor undo them
    if (!good || ++this.goodRuns < 2) return;
    if (thirty && this.ratio >= this.max && this.goodRuns < 15) return;   // half a minute at the full size, before what was too much is forgotten
    this.goodRuns = 0;
    if (this.ratio >= this.max) { this.quick = HOLDS_30; this.hold = HOLD; this.noDown = NO_DOWN; this.noDownPace = Infinity; return; }
    let next = Math.min(this.max, this.ratio * UP);
    if (now > this.heldUntil || (thirty && pace < this.quick && pace * (next / this.ratio) ** 2 < HOLDS_30)) {   // more pixels cannot cost more than their own share
      if (thirty && now > this.heldUntil) next = Math.min(next, this.tooMuch);   // the size that was slow, not one beyond it
      this.tooMuch = Infinity;
    }
    if (next > this.tooMuch * 0.97) { next = Math.sqrt(this.ratio * this.tooMuch); if (next < this.ratio * (thirty ? 1.1 : 1.08)) return; }
    this.raised = { from: this.ratio, at: now, pace }; this.up = { at: now, pace }; this.set(next, now, median);
  }
  private down(from: { from: number; pace: number; again?: number }, pace: number, now: number, median: number) {
    this.lastDown = from; let step = STEP;
    if (this.thirty) {
      if (now - this.up.at < HOLD) { this.quick = Math.min(this.quick, this.up.pace * 0.8); this.hold = Math.min(HOLD_MOST, this.hold * 2); this.up.at = -Infinity; }   // it held for a while only: too much as well
      this.tooMuch = this.ratio; this.heldUntil = now + this.hold; step = Math.max(STEP_MOST, Math.min(STEP, Math.sqrt(40 / pace)));
    }
    this.set(Math.max(MIN_PIXEL_RATIO, this.ratio * step), now, median);
  }
  private set(r: number, now: number, median: number) {
    r = Math.round(r * 100) / 100;
    if (Math.abs(r - this.ratio) < 0.01) return;
    this.ratio = r; this.renderer.setPixelRatio(r);
    this.log.push({ t: Math.round(now), ratio: r, median: Math.round(median * 10) / 10, ...(this.thirty && { late: Math.round(this.late * 100) }) });
  }
}
