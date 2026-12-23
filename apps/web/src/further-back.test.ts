// #9657: how much further back the live page plays while the world is still and while music made in the world is heard: how
// fast it goes there and home, that a carried thing stays with its carrier on the way, that music keeps its tempo, and that
// what play-delay.ts learns of the connection is not touched by it.
import assert from 'node:assert/strict';
import { afterEach, test } from 'node:test';
import { FurtherBack, MUSIC_BACK, STILL_BACK, musicHeard } from './further-back.ts';
import { HEARD_LAG_S, HEARD_RATE, LiveClock } from './live-clock.ts';
import { stepLive, type TargetTakes } from './live-target.ts';
import { PlayDelay } from './play-delay.ts';
import { framesAt } from './v2-engine/hand-over.ts';
import { TICK_US } from './v2-engine/tick.ts';
import type { LiveTakes } from './WorldGeometry.ts';

const TPS = 20, FRAME = 1000 / 60;
afterEach(() => { musicHeard.now = false; });
/** Keeps what it is told is the newest chunk's end. */
class Told extends PlayDelay { told = 0; override frame(now: number, tick: number, newest: number | null, at: number, quiet = false) { this.told = newest ?? 0; super.frame(now, tick, newest, at, quiet); } }
type Row = { told: number;  s: number; lag: number; rate: number; far: number; trail: number; delay: number };
/** `seconds` of a page at 60 frames a second whose parts arrive in time, every half second; `still` and `heard` by the
 *  second. `lag`: s behind the world's time; `far`: ticks between the picture and its target; `trail`: ticks that a carried
 *  thing, placed just before the frame (hand-over.ts `framesAt`), is behind the picture. */
function play(seconds: number, how: { still?: (s: number) => boolean; heard?: (s: number) => boolean; back?: boolean; hidden?: [number, number]; late?: (part: number) => number }) {
  const clock = new LiveClock(), follow = new Told(12), takes: TargetTakes = { serverTick: 0, receivedAt: 0, follow, ...(how.back === false ? {} : { back: new FurtherBack() }) }, rows: Row[] = [];
  let part = 0, held = 0, last = 0;
  const AT = 1000;   // the world is 50 s old when the page opens
  for (let now = 0; now < seconds * 1000; now += FRAME) {
    const s = now / 1000;
    if (how.hidden && s > how.hidden[0] && s < how.hidden[1]) continue;
    while ((part + 1) * 500 + 150 + (how.late?.(part) ?? 0) <= now) { part++; held = AT + part * 10; takes.serverTick = held; takes.receivedAt = now; takes.quiet = !!how.still?.(s); }
    if (!held) { last = now; continue; }
    musicHeard.now = !!how.heard?.(s);
    const placed = framesAt(takes as LiveTakes, now) / TICK_US;
    const at = stepLive(clock, (now - last) / 1000, takes, [{ fromTick: 0, toTick: held + (takes.quiet && how.back !== false ? 50 : 0) }], TPS, now);
    last = now;
    rows.push({ s, lag: s - (at.tick - AT) / TPS, rate: clock.rate, far: Math.abs(at.target - at.tick), trail: at.tick - placed, delay: follow.ticks, told: follow.told });
  }
  return rows;
}
type Num = 's' | 'lag' | 'rate' | 'far' | 'trail' | 'delay';
const during = (rows: Row[], a: number, b: number) => rows.filter((r) => r.s >= a && r.s < b), most = (rows: Row[], k: Num) => Math.max(...rows.map((r) => r[k])), least = (rows: Row[], k: Num) => Math.min(...rows.map((r) => r[k]));
const near = (a: number, b: number, by: number, what: string) => assert.ok(Math.abs(a - b) <= by, `${what}: ${a.toFixed(3)}, not ${b.toFixed(3)}`);

test('#9657 a still world: 0.6 s further back within 8 s, 10 % slower at most, and home once it moves', () => {
  const R = play(60, { still: (s) => s >= 15 && s < 30 }), before = during(R, 14, 15).at(-1)!.lag;
  near(during(R, 23, 24)[0].lag, before + STILL_BACK / TPS, 0.05, 'after 8 s');
  near(during(R, 29, 30).at(-1)!.lag, before + STILL_BACK / TPS, 0.05, 'and no further');
  assert.ok(least(during(R, 15, 30), 'rate') >= 0.9 - 1e-9, 'no slower than the clock ever is');
  near(during(R, 45, 46)[0].lag, before, 0.05, 'home 15 s after');
  assert.ok(most(during(R, 32, 60), 'rate') <= 1.06, `home at ${most(during(R, 32, 60), 'rate')}`);
});

test('#9657 a short still time, or many, leave the picture no more behind than it came', () => {
  const R = play(60, { still: (s) => s >= 15 && s < 45 && s % 4 < 2 }), before = during(R, 14, 15).at(-1)!.lag;
  assert.ok(most(R.filter((r) => r.s > 15), 'lag') <= before + STILL_BACK / TPS + 0.05);
  near(during(R, 59, 60)[0].lag, before, 0.05, 'home');
  assert.ok(least(R.filter((r) => r.s > 15 && r.s % 4 > 3), 'rate') >= 0.97, 'once the world moves the picture slows down no more');
});

test('#9657 music: 0.45 s further back, within 4 % of its tempo all the while', () => {
  const R = play(120, { heard: (s) => s >= 15 && s < 60, still: (s) => s >= 30 && s < 40 }), before = during(R, 14, 15).at(-1)!.lag, M = during(R, 15, 60);
  near(during(R, 45, 46)[0].lag, before + MUSIC_BACK / TPS, 0.05, 'after 30 s');
  assert.ok(most(M, 'rate') <= 1 + HEARD_RATE + 1e-9 && least(M, 'rate') >= 1 - HEARD_RATE - 1e-9, `${least(M, 'rate')} to ${most(M, 'rate')}`);
  near(during(R, 90, 91)[0].lag, before, 0.05, 'home when it is over');
});

test('#9657 a page that opens on music is further back at once', () => {
  const R = play(10, { heard: () => true }), quiet = play(10, {});
  near(R[0].lag, quiet[0].lag + MUSIC_BACK / TPS, 0.05, 'the first frame');
  assert.ok(least(R.slice(1), 'rate') >= 1 - HEARD_RATE - 1e-9);
});

test('#9657 a tab hidden for 10 s while music plays is caught up as ever, not at 4 %', () => {
  const R = play(80, { heard: () => true, hidden: [20, 30] }), back = R.find((r) => r.s >= 30)!;
  assert.ok(back.lag > HEARD_LAG_S + 5, 'it is far behind');
  assert.ok(most(during(R, 30, 40), 'rate') > 1.9, `${most(during(R, 30, 40), 'rate')}`);
  near(during(R, 45, 46)[0].lag, during(R, 19, 20)[0].lag, HEARD_LAG_S, 'within a second after 15 s');
  near(during(R, 78, 79)[0].lag, during(R, 19, 20)[0].lag, 0.1, 'and all of it at the tempo');
});

test('#9657 a carried thing stays with its carrier: never more than a frame behind the picture, nor two ticks ahead of it', () => {
  // as a still time begins its last steps are still shown; and when parts come late the delay grows at once
  for (const [what, how] of [['music', { heard: (s: number) => s >= 15 && s < 60 }], ['a still time', { still: (s: number) => s >= 15 && s < 30 }],
    ['many short ones', { still: (s: number) => s >= 15 && s < 75 && s % 4 < 2 }], ['late parts', { late: (part: number) => (part % 13 === 0 ? 250 : 0) }]] as const) {
    const R = play(90, how).filter((r) => r.s > 5);
    assert.ok(most(R, 'trail') <= 0.4, `${what}: ${most(R, 'trail').toFixed(2)} ticks behind`);
    // (while a late part is awaited the picture stands, and what is placed goes on)
    if (what !== 'late parts') assert.ok(least(R, 'trail') >= -2.2, `${what}: ${(-least(R, 'trail')).toFixed(2)} ticks ahead`);
  }
});

test('#9657 what is learnt of the connection is the same with and without it', () => {
  for (const late of [() => 0, (part: number) => (part % 13 === 0 ? 250 : 0)]) for (const how of [{ still: (s: number) => s % 30 > 20 }, { heard: (s: number) => s > 4 && s < 100 }]) {
    const a = play(150, { ...how, late }), b = play(150, { ...how, late, back: false });
    for (const [i, r] of a.entries()) {
      assert.equal(r.delay, b[i].delay, `at ${r.s.toFixed(1)} s`);
      assert.ok(r.told <= b[i].told, `at ${r.s.toFixed(1)} s it is told of a chunk that ends ahead of the world`);
    }
  }
});
