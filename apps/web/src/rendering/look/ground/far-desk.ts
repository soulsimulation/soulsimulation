// #9942: who works out the far land: a worker beside the page, or the page itself, a little a frame, where none starts or it fails.
import { seat } from '../worker-seats.ts';
import { farShape, type FarAsk, type FarOf } from './far-shapes.ts';

/** What a piece of work gives back control with: true, it waits for the worker and has nothing to do this frame. */
export type Turn = true | void;
/** Who worked out the last piece: 'worker' or 'page'. For the probe; a worker that quietly fails shows here. */
export const farBy = { value: '' };
/** Something asked for: `there` once a worker has it ready; `get` waits for it, or works it out here. */
export type Asked<A extends FarAsk> = { readonly there: boolean; get(poor?: () => A): Generator<Turn, FarOf<A>, void> };
/** One worker and what it is still to answer; until there is a seat for it (../worker-seats.ts) the questions wait. */
type Hand = { worker: Worker | null; asks: { id: number; ask: FarAsk }[]; open: number; end: () => void };
export class FarDesk {
  /** Everything now, by the page: nobody may wait. */
  hurry = false;
  private readonly hands = new Map<number, Hand>();
  private closed = typeof Worker === 'undefined';
  private next = 0;
  private readonly answers = new Map<number, unknown>();
  private readonly start: () => Worker;
  constructor(start: () => Worker = () => new Worker(new URL('./far-land.worker.ts', import.meta.url), { type: 'module' })) { this.start = start; }
  /** Asked at once, so a worker has begun long before somebody waits for the answer. Each `rank` has a worker of its own, and the
   *  lowest sits down first. */
  ask<A extends FarAsk>(ask: A, rank = 0): Asked<A> { const desk = this, id = this.send(ask, rank); return { get there() { return desk.answers.has(id); }, get: (poor) => desk.wait(ask, id, poor) }; }
  private send(ask: FarAsk, rank: number): number {
    if (this.hurry || this.closed) return 0; const id = ++this.next; let hand = this.hands.get(rank);
    if (!hand) { hand = { worker: null, asks: [], open: 0, end: () => {} }; this.hands.set(rank, hand); this.hire(hand, rank); }
    hand.open++; hand.asks.push({ id, ask }); this.pass(hand); return id;
  }
  private hire(hand: Hand, rank: number) {
    let up = false; const giveUp = seat((leave) => {
      up = true; try { hand.worker = this.start(); } catch { leave(); this.close(); return; }
      const worker = hand.worker; hand.end = () => { hand.end = () => {}; worker.terminate(); leave(); };
      worker.onmessage = (ev: MessageEvent<{ id: number; out: unknown }>) => { this.answers.set(ev.data.id, ev.data.out); if (!--hand.open) hand.end(); }; worker.onerror = worker.onmessageerror = () => this.close(); this.pass(hand);
    }, rank); if (!up) hand.end = giveUp;
  }
  private pass(hand: Hand) { if (hand.worker) for (const m of hand.asks.splice(0)) try { hand.worker.postMessage(m); } catch { this.close(); } }
  /** `poor`: where the page has to do it, this much smaller piece instead, and at once. */
  private *wait<A extends FarAsk>(ask: A, id: number, poor?: () => A): Generator<Turn, FarOf<A>, void> {
    while (id && !this.closed && !this.hurry && !this.answers.has(id)) yield true;
    const out = this.answers.get(id); this.answers.delete(id); if (out) { farBy.value = 'worker'; return out as FarOf<A>; }
    farBy.value = 'page'; const work = farShape(poor && !this.hurry ? poor() : ask); if (!poor) return yield* work;
    let r = work.next(); while (!r.done) r = work.next(); return r.value;
  }
  /** Done with them, or one failed: from here on the page does what is not there yet. */
  close() { this.closed = true; for (const h of this.hands.values()) h.end(); }
}
