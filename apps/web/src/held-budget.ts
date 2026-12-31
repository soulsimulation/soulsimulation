// #12105: how far a phone draws a world with very many things: as far as the shapes it holds stay within a budget. What is larger in the picture
// comes first (StreamRing's `reach` takes every thing's own distance by the same share), so a hall far off stays and the chairs beside it go.
// Pure: no three.js, no DOM (held-budget.test.ts).
/** Over the budget the reach goes in by this much a step; out again more slowly, once a part of the budget is free: one step out then cannot fill it. */
const IN = 0.92, OUT = 1.04, FREE = 0.88, LEAST = 0.02;
/** After it had to go in, it goes out again only after this long (ms), or once the camera is this far from there (m): Souls who come and go would have it breathe. */
const WAIT_MS = 30_000, ELSEWHERE_M = 40;
export class HeldBudget {
  /** The share of its own distance from which each thing is drawn. */
  reach = 1;
  private wentIn: { at: number; x: number; z: number } | null = null;
  readonly bytes: number;
  constructor(bytes: number) { this.bytes = bytes; }
  /** `held`: bytes held now; `settled`: what the last step asked for has come and gone; `now`: ms. The reach from here on. */
  step(held: number, settled: boolean, x: number, z: number, now: number): number {
    const w = this.wentIn; if (w && (now - w.at > WAIT_MS || Math.hypot(x - w.x, z - w.z) > ELSEWHERE_M)) this.wentIn = null;
    if (!settled) return this.reach;
    if (held > this.bytes) { this.reach = Math.max(LEAST, this.reach * IN); this.wentIn = { at: now, x, z }; }
    else if (!this.wentIn && held < this.bytes * FREE) this.reach = Math.min(1, this.reach * OUT);
    return this.reach;
  }
}
