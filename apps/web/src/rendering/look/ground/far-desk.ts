// #9942: who works out the far land: a worker, or the page itself, a little a frame, where none starts or it fails.
import { farShape, type FarAsk, type FarOf } from './far-shapes.ts';

/** What a piece of work gives back control with: true, it waits for the worker and has nothing to do this frame. */
export type Turn = true | void;
/** Who worked out the last piece: 'worker' or 'page'. For the probe; a worker that quietly fails shows here. */
export const farBy = { value: '' };
export class FarDesk {
  /** Everything now, by the page: nobody may wait. */
  hurry = false;
  private worker: Worker | null | undefined;
  private next = 0;
  private readonly answers = new Map<number, unknown>();
  private readonly start: () => Worker;
  constructor(start: () => Worker = () => new Worker(new URL('./far-land.worker.ts', import.meta.url), { type: 'module' })) { this.start = start; }
  /** Asked at once, so a worker has begun by the time somebody waits for the answer; and answered in the order asked. */
  ask<A extends FarAsk>(ask: A): Generator<Turn, FarOf<A>, void> { return this.wait(ask, this.send(ask)); }
  private send(ask: FarAsk): number {
    if (!this.hurry && this.worker === undefined) try {
      const w = this.worker = typeof Worker === 'undefined' ? null : this.start();
      if (w) { w.onmessage = (ev: MessageEvent<{ id: number; out: unknown }>) => { this.answers.set(ev.data.id, ev.data.out); }; w.onerror = w.onmessageerror = () => this.close(); }
    } catch { this.worker = null; }
    if (this.hurry || !this.worker) return 0;
    const id = ++this.next; try { this.worker.postMessage({ id, ask }); } catch { this.close(); } return id;
  }
  private *wait<A extends FarAsk>(ask: A, id: number): Generator<Turn, FarOf<A>, void> {
    while (id && this.worker && !this.hurry && !this.answers.has(id)) yield true;
    const out = this.answers.get(id); this.answers.delete(id); if (out) { farBy.value = 'worker'; return out as FarOf<A>; }
    farBy.value = 'page'; return yield* farShape(ask);
  }
  /** Done with it, or it failed: from here on the page does what is still asked. */
  close() { this.worker?.terminate(); this.worker = null; }
}
