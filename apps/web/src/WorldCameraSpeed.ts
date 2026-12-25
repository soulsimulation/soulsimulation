import { CAMERA_GROUND_MARGIN } from './WorldCameraGround.ts';

/** #10724: how fast your camera moves (keys, touch stick), how it starts and stops. Pure: no camera, page or clock here.
 * The speed is a straight line in the eye's height: walking pace at the lowest eye, then SPEED_PER_METRE more for each
 * metre, so the ground passes at the same pace on the screen however high you are, as in map viewers. No flat part. */
export const WALK_SPEED = 1.5, SPEED_PER_METRE = .375;
/** The line ends at the height the wheel can reach (MANUAL_FAR_LIMIT); up and down stop growing at RISE_TOP m/s, so a held
 * E does not run past what the page draws. */
export const SPEED_TOP_HEIGHT = 1400, RISE_TOP = 120;
/** Seconds: the keys' wish is followed as 1 - e^(-t/KEY_EASE): 90% after 0.16 s, 95% after 0.21 s, moving from the first frame. */
export const KEY_EASE = .07;
/** Seconds: how fast a jump of the ground under the eye (a cliff, a door into an upstairs room) fades out of the speed. */
export const CLIFF_EASE = .4;
/** Metres per second for an eye `height` metres above the ground. */
export function cameraSpeed(height: number): number {
  const over = Math.max(0, Math.min(SPEED_TOP_HEIGHT, Number.isFinite(height) ? height : 0) - CAMERA_GROUND_MARGIN);
  return WALK_SPEED + SPEED_PER_METRE * over;
}
/** A gear is `times` the speed at that height plus `plus` m/s. Shift: 6x walking near the ground, 4x high up. Alt: 0.6 m/s
 * near the ground, a fifth high up. A fully pushed touch stick, which has no Shift: 3 m/s near the ground. */
export type Gear = { times: number; plus: number };
export const GEARS = { walk: { times: 1, plus: 0 }, run: { times: 4, plus: 3 }, slow: { times: .2, plus: .3 }, stick: { times: 1, plus: 1.5 } } as const satisfies Record<string, Gear>;

type Axes = { forward: number; right: number; up: number };
const AXES = ['forward', 'right', 'up'] as const, still = (): Axes => ({ forward: 0, right: 0, up: 0 });
/** What the input asks for: shares of the height's speed (`times`) and plain m/s (`plus`), forward/right/up. */
export type MoveWish = { times: Axes; plus: Axes };
/** Keys: a direction of length 1 (or 0) in a gear. Stick: a deflection of length 0..1; a gentle push walks. */
export function moveWish(direction: Axes, gear: Gear, stick: { forward: number; right: number } = { forward: 0, right: 0 }): MoveWish {
  const n = Math.max(1, Math.hypot(stick.forward, stick.right)), f = stick.forward / n, r = stick.right / n, push = Math.hypot(f, r);
  const times = still(), plus = still(), s = GEARS.stick;
  for (const a of AXES) { times[a] = direction[a] * gear.times; plus[a] = direction[a] * gear.plus; }
  times.forward += f * s.times; times.right += r * s.times; plus.forward += f * push * s.plus; plus.right += r * push * s.plus;
  return { times, plus };
}

/** The eased movement. Each frame it returns the exact integral of the eased wish, so 30, 60 or 144 frames a second walk the
 * same path, and a held key covers as many metres as without easing: what the start loses, the stop gives back. */
export class CameraGlide {
  private times = still(); private plus = still();
  get moving() { return AXES.some(a => this.times[a] || this.plus[a]); }
  /** A lost window, Escape, a flight, Follow or Broadcast: at once, nothing left over. */
  stop() { this.times = still(); this.plus = still(); }
  /** Metres for `dt` seconds. `speedAt(rise)`: the height's speed once the eye is `rise` metres higher than now. */
  step(wish: MoveWish, dt: number, speedAt: (rise: number) => number): Axes {
    const out = still(); if (!(dt > 0)) return out;
    const keep = Math.exp(-dt / KEY_EASE), asked = AXES.some(a => wish.times[a] || wish.plus[a]);
    const ease = (now: Axes, want: Axes) => { const metres = still(); for (const a of AXES) { metres[a] = want[a] * dt + (now[a] - want[a]) * KEY_EASE * (1 - keep); now[a] = want[a] + (now[a] - want[a]) * keep; } return metres; };
    const times = ease(this.times, wish.times), plus = ease(this.plus, wish.plus);
    if (!asked && AXES.every(a => Math.abs(this.times[a]) < .01 && Math.abs(this.plus[a]) < .01)) {
      for (const a of AXES) { times[a] += this.times[a] * KEY_EASE; plus[a] += this.plus[a] * KEY_EASE; } this.stop();  // the last millimetres
    }
    // the height changes during the frame while rising: the speed at the middle of the frame
    let v = speedAt(0); if (times.up) for (let i = 0; i < 3; i++) v = speedAt((times.up * Math.min(RISE_TOP, v) + plus.up) / 2);
    for (const a of AXES) out[a] = times[a] * (a === 'up' ? Math.min(RISE_TOP, v) : v) + plus[a];
    return out;
  }
}

/** The speed at the eye, without a step where the ground under it jumps. The eye's own rise counts at once; only the ground's
 * jump fades, in the speed's logarithm, over CLIFF_EASE. Uphill the page lifts the eye with the ground: both together are no
 * change of height. Counting the ground's part alone would add speed in every frame, and more speed takes longer steps. */
export class HeightSpeed {
  private ground: number | null = null; private carry = 0;
  reset() { this.ground = null; this.carry = 0; }
  /** `ground` null (nothing drawn there): the last known ground counts, else 0. `lifted`: metres of `eyeY` that did not come
   * from the camera's own movement since the last frame (the page keeps the eye over the ground). */
  frame(eyeY: number, ground: number | null, dt: number, lifted = 0): (rise: number) => number {
    const now = ground ?? this.ground ?? 0;
    if (this.ground !== null && (now !== this.ground || lifted)) this.carry += Math.log(cameraSpeed(eyeY - lifted - this.ground) / cameraSpeed(eyeY - now));
    this.ground = now;
    const mean = Math.exp(this.carry * Math.exp(-dt / 2 / CLIFF_EASE)); this.carry *= Math.exp(-dt / CLIFF_EASE);
    return rise => cameraSpeed(eyeY + rise - now) * mean;
  }
}

/** The ground the speed counts from: the drawn land or water, never a roof under the open sky; but upstairs indoors (cover
 * within COVER m over the eye and a floor within FLOOR m under it) that floor. Asked only while the camera moves, more than
 * ABOVE_LAND m over the land, at most once every EVERY s: one ray up, and one down when that one meets a cover. */
export const INDOORS = { ABOVE_LAND: 3, COVER: 12, FLOOR: 5, EVERY: .25 } as const;
/** How far the first solid is above (`up`) or below the eye within `far` metres; null: none; undefined: not known yet. */
export type ColumnRay = (up: boolean, far: number) => number | null | undefined;
export class IndoorFloor {
  private floor: number | null = null; private wait = 0;
  reset() { this.floor = null; this.wait = 0; }
  ground(eyeY: number, land: number | null, dt: number, ray: ColumnRay): number | null {
    if (eyeY - (land ?? 0) <= INDOORS.ABOVE_LAND) { this.reset(); return land; }
    if ((this.wait -= dt) <= 0) {
      this.wait = INDOORS.EVERY;
      const cover = ray(true, INDOORS.COVER), under = typeof cover === 'number' ? ray(false, INDOORS.FLOOR) : cover;
      if (under !== undefined) this.floor = under === null ? null : eyeY - under;
    }
    return this.floor === null || eyeY < this.floor ? land : Math.max(this.floor, land ?? this.floor);
  }
}
