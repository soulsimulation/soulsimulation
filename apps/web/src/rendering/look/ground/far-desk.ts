// #9942: who works out the far land: a worker beside the page, or the page itself, a little a frame, where none starts or it fails.
import { farShape, type FarAsk, type FarOf } from './far-shapes.ts';

/** What a piece of work gives back control with: true, it waits for the worker and has nothing to do this frame. */
export type Turn = true | void;
/** Who worked out the last piece: 'worker' or 'page'. For the probe; a worker that quietly fails shows here. */
export const farBy = { value: '' };
/** Something asked for: `there` once a worker has it ready; `get` waits for it, or works it out here. */
export type Asked<A extends FarAsk> = { readonly there: boolean; get(poor?: () => A): Generator<Turn, FarOf<A>, void> };
type Hand = { worker: Worker; left: number };
/** Workers at once. */
const HANDS = 1;
export class FarDesk {
  /** Everything now, by the page: nobody may wait. */
  hurry = false;
  private hands: Hand[] | null = null;
  private next = 0;
  private readonly answers = new Map<number, unknown>();
  private readonly start: () => Worker;
  constructor(start: () => Worker = () => new Worker(new URL('./far-land.worker.ts', import.meta.url), { type: 'module' })) { this.start = start; }
  /** Asked at once, so a worker has begun long before somebody waits for the answer. `work`: how much it is, beside the others. */
  ask<A extends FarAsk>(ask: A, work = 1): Asked<A> { const desk = this, id = this.send(ask, work); return { get there() { return desk.answers.has(id); }, get: (poor) => desk.wait(ask, id, poor) }; }
  private send(ask: FarAsk, work: number): number {
    if (this.hurry) return 0;
    if (!this.hands) { this.hands = []; if (typeof Worker !== 'undefined') try { while (this.hands.length < HANDS) this.hands.push(this.hire()); } catch { /* with those there are, or none */ } }
    const hand = this.hands.reduce<Hand | null>((a, b) => a && a.left <= b.left ? a : b, null); if (!hand) return 0;
    const id = ++this.next; hand.left += work; try { hand.worker.postMessage({ id, ask }); } catch { this.close(); } return id;
  }
  private hire(): Hand {
    const worker = this.start(); worker.onmessage = (ev: MessageEvent<{ id: number; out: unknown }>) => { this.answers.set(ev.data.id, ev.data.out); }; worker.onerror = worker.onmessageerror = () => this.close(); return { worker, left: 0 };
  }
  /** `poor`: where the page has to do it, this much smaller piece instead, and at once. */
  private *wait<A extends FarAsk>(ask: A, id: number, poor?: () => A): Generator<Turn, FarOf<A>, void> {
    while (id && this.hands?.length && !this.hurry && !this.answers.has(id)) yield true;
    const out = this.answers.get(id); this.answers.delete(id); if (out && !this.hurry) { farBy.value = 'worker'; return out as FarOf<A>; }
    farBy.value = 'page'; const work = farShape(poor && !this.hurry ? poor() : ask); if (!poor) return yield* work;
    let r = work.next(); while (!r.done) r = work.next(); return r.value;
  }
  /** Done with them, or one failed: from here on the page does what is not there yet. */
  close() { for (const h of this.hands ?? []) h.worker.terminate(); this.hands = []; }
}
