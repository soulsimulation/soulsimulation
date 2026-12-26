// How sharp the page is drawn with the new look on, on screens of more than 1.5 pixels a point (adaptive-resolution.ts keeps the
// rest): as sharp as 45 pictures a second allow, found in one step and then kept.
//   - What a size will cost is worked out, not tried: a picture takes a fixed part and one that goes with its pixels. The first share
//     is what Eden and Little Martians showed on an M1 Pro; after a change it is what the two sizes really took.
//   - The pace is the mean of a window without its stops: a program that is made says nothing of the size, and on a 60 Hz display the
//     middle picture is 16.7 or 33.3 ms and nothing between, however the two are mixed.
//   - Too slow and quick enough lie apart: under 41 a second it goes down, up only where 46 would hold, a good step at least, and after
//     twenty steady seconds. Between two changes lie ten seconds. A size that proved too much is not tried again for two minutes,
//     then four, eight at most; the same where a view goes down again within two minutes of a step up. Only the first look may have been wrong, on a machine busy with the opening: from it the way back is short.
//   - It gets no softer than SHARP while 38 a second hold there, and comes back up to it where 40 would.
//   - Under one pixel a point it goes only when 30 a second don't hold there, and never to less than half in one step.

const AIM = 1000 / 45, SLOW = 1000 / 41, SPARE = 1000 / 46, HOLDS_30 = 1000 / 30 * 1.1;
const REST_MS = 10_000, STEADY = 10, /** One cheap view in a tour lasts some four seconds. */ STEADY_HASTY = 4, WINDOW_MS = 2000, HELD_MS = 120_000, HELD_MOST = 480_000;
/** Nothing is judged in the first moment after the opening; then one look at a second of pictures, for a machine that is clearly too slow. By the
 *  quicker ones: in these seconds every other picture may hold the first draw with a new program. */
const FIRST_MS = 300, LOOK_MS = 1200, CLEARLY = SLOW * 1.15;
/** The fixed part of a picture over that of one pixel a point: 36 % of a picture at 2. What the page learns stays within twice and half of
 *  it: the page's film shows another view after each step, and two views compared for two sizes once took Eden from 1.63 down to 1. */
const FIXED = 0.36 / 0.64 * 4;
/** The pixel ratio a view keeps that holds 38 pictures a second with it (#10872). */
export const SHARP = 1.44;
const HOLDS_38 = 1000 / 38, /** From above: near enough to try it. */ TRY_SHARP = 1000 / 37, /** From below. */ FOR_SHARP = 1000 / 40;

/** Milliseconds a picture without its stops, and those of the quicker ones; null where too few were drawn to tell. */
export function pace(times: readonly number[], quicker = false): { ms: number; quick: number } | null {
  if (times.length < 3) return null;
  const s = [...times].sort((a, b) => a - b), quick = s[quicker ? s.length >> 2 : s.length >> 1], own = s.filter((t) => t <= quick * (quicker ? 1.6 : 2.5));
  return { ms: own.reduce((a, b) => a + b, 0) / own.length, quick };
}

export class LookSharpness {
  private times: number[] = []; private from = 0; private opened = 0; private slow = 0; private good = 0; private looked = false;
  /** Until then: it went down on the first look alone, and the machine may only have been busy with the opening. */
  private hastyUntil = 0;
  private fixed = FIXED; private changedAt = -Infinity;
  /** The last change: from which size, what a picture took there, and what it has taken since. `first`: the first look made it, by its quicker
   *  pictures, which no whole window can be compared with. `back`: the size to go back to, where that is not `from`. */
  private last: { from: number; ms: number; now: number[]; first?: boolean; back?: number } | null = null;
  /** Before a step too small to tell what it saved: the next one is judged from there. */
  private before: { from: number; ms: number; back?: number } | null = null;
  private raisedAt = -Infinity; private noDownUntil = 0; private noUpUntil = 0; private held = HELD_MS; private kept = HELD_MS;
  private readonly most: number; private readonly least: number;
  constructor(most: number, least: number) { this.most = most; this.least = least; }

  /** Not a picture of the open page: begin anew. */
  closed() { this.times = []; this.from = this.opened = 0; }
  /** What a picture would take at `to`. */
  private at(ms: number, ratio: number, to: number) { return ms * (this.fixed + to * to) / (this.fixed + ratio * ratio); }
  /** The size at which it takes `aim`. */
  private sizeFor(aim: number, ms: number, ratio: number) { return Math.sqrt(Math.max(0, aim * (this.fixed + ratio * ratio) / ms - this.fixed)); }

  /** After each picture; `took`: since the one before it, 0 if that is not known. Another size, or null. */
  next(now: number, took: number, ratio: number): { ratio: number; ms: number } | null {
    this.opened ||= now; if (now - this.opened < FIRST_MS) return null;
    this.from ||= now; if (took > 0) this.times.push(took);
    const long = now - this.from;
    if (!this.looked && long >= LOOK_MS) { this.looked = true; const p = this.times.length < 12 ? null : pace(this.times, true); if (p && p.quick > CLEARLY) { const to = this.down(now, p.ms, ratio); if (to) { this.hastyUntil = now + 3 * REST_MS; this.last!.first = true; } return to; } }
    if (long < WINDOW_MS || this.times.length < 3 && long < REST_MS) return null;
    const p = pace(this.times); this.times = []; this.from = now; if (!p) return null;
    const { ms } = p, { last } = this;
    if (last && last.now.push(ms) === 2) this.learn(ratio, last.now);
    this.slow = ms > (ratio === SHARP ? HOLDS_38 : ratio > 1 ? SLOW : HOLDS_30) ? this.slow + 1 : 0;
    if (now - this.changedAt < REST_MS) { this.good = 0; return null; }
    if (last) {
      this.last = null; const before = last.ms, after = Math.min(...last.now);
      // what the first look saved nobody can tell: the next step is judged, and if that does not help either it goes back to where it began
      if (last.first && ratio < last.from && this.slow >= 2) { const to = this.down(now, ms, ratio); if (to) { this.last!.back = last.from; this.hastyUntil = now + 3 * REST_MS; } return to; }
      // fewer pixels did not help: it is not they that take the time. A small step cannot tell, another view hides what it saved
      const noHelp = !last.first && ratio < last.from && after > before * 0.95 && (ratio >= 1 || last.back !== undefined);
      if (noHelp && this.at(before, last.from, ratio) >= before * 0.87) this.before = this.slow >= 2 ? { from: last.from, ms: before, back: last.back } : null;
      else if (noHelp) { this.noDownUntil = now + this.kept; this.kept = Math.min(HELD_MOST, this.kept * 2); return this.change(now, last.back ?? last.from, ratio, ms, false); }
      if (ratio > last.from && this.slow >= 2) { this.waitBelow(now); return this.change(now, last.from, ratio, ms, false); }
    }
    if (this.slow >= 2) {
      if (now < this.noDownUntil) return null;
      if (now - this.raisedAt < HELD_MS) { this.raisedAt = -Infinity; this.waitBelow(now); }   // dear and easy views in turn, longer than the steady time: not up and down with each
      return this.down(now, ms, ratio);
    }
    const hasty = now < this.hastyUntil, up = Math.min(this.most, Math.max(ratio * (hasty ? 2 : Math.SQRT2), ratio >= 1 ? SHARP : 0), Math.max(this.sizeFor(SPARE, ms, ratio), this.at(ms, ratio, SHARP) <= FOR_SHARP ? SHARP : 0, Math.min(1, this.sizeFor(1000 / 31, ms, ratio)))), worth = up >= Math.min(this.most, ratio * 1.12) && up > ratio * 1.01;
    if (now < this.noUpUntil || !worth) { this.good = 0; return null; }
    return ++this.good < (hasty ? STEADY_HASTY : STEADY) ? null : this.change(now, up, ratio, ms);
  }
  private waitBelow(now: number) { this.noUpUntil = now + this.held; this.held = Math.min(HELD_MOST, this.held * 2); }
  private down(now: number, ms: number, ratio: number) {
    let to = this.sizeFor(AIM, ms, ratio);
    if (to < SHARP && ratio > SHARP && this.at(ms, ratio, SHARP) <= TRY_SHARP) return this.change(now, SHARP, ratio, ms);
    if (to < 1) { const one = Math.min(1, ratio); to = this.at(ms, ratio, one) <= HOLDS_30 ? one : Math.max(this.least, this.sizeFor(1000 / 31, ms, ratio)); }
    return to >= ratio * 0.99 ? null : this.change(now, Math.max(this.least, ratio / 2, Math.min(to, ratio * 0.92)), ratio, ms);
  }
  /** Two sizes and what they took say how much goes with the pixels. */
  private learn(ratio: number, now: readonly number[]) {
    const { from, ms } = this.last!, after = Math.min(...now), a = ratio < from ? after : ms, b = ratio < from ? ms : after, small = Math.min(ratio, from) ** 2, large = Math.max(ratio, from) ** 2;
    if (a > 17.5 && b > a * 1.05) this.fixed = Math.min(FIXED * 2, Math.max(FIXED / 2, (a * large - b * small) / (b - a))); // at the display's own pace the smaller one hides what it could do
  }
  private change(now: number, to: number, ratio: number, ms: number, watch = true) {
    to = to > this.most * 0.97 ? this.most : Math.round(to * 100) / 100; if (Math.abs(to - ratio) < 0.01) return null;
    if (to > ratio) { this.raisedAt = now; this.before = null; }
    this.hastyUntil = 0; this.last = watch ? { ...this.before ?? { from: ratio, ms }, now: [] } : null; this.before = null; this.changedAt = now; this.slow = this.good = 0; this.times = []; this.from = now;
    return { ratio: to, ms };
  }
}
