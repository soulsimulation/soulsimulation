// #10212: hands kinds of plants to workers (grow.worker.ts), one kind each, and gives back their geometry.
import { seat } from '../worker-seats.ts';
import type { GrownKind, Packed } from './plan.ts';

/** A worker for each kind, as seats are free. A job that cannot be done gives null: the page then does it itself. */
export class GrowAway {
  private readonly ends = new Set<() => void>();
  private readonly make: () => Worker;
  /** Begun before anybody asked, by kind and shapes. */
  private readonly begun = new Map<string, Promise<Packed[][] | null>>();
  /** What came of it already, by the same name. */
  private readonly came = new Map<string, Packed[][]>();
  private gone = false;
  constructor(make: () => Worker = () => new Worker(new URL('./grow.worker.ts', import.meta.url), { type: 'module' })) { this.make = make; }
  static get able() { return typeof Worker !== 'undefined'; }
  /** Begins what `grow` will be asked for later. */
  begin(args: unknown, rule: GrownKind, levels: readonly number[]) { const job = JSON.stringify([rule, args, levels]); if (this.begun.has(job)) return; const sent = this.send(args, rule, levels, (plants) => { if (plants && this.begun.get(job) === sent) this.came.set(job, plants); }); this.begun.set(job, sent); }
  /** What was begun and is there: for whoever cannot wait even for a promise. Null: ask `grow`. */
  there(args: unknown, rule: GrownKind, levels: readonly number[]): Packed[][] | null { const job = JSON.stringify([rule, args, levels]), plants = this.came.get(job) ?? null; if (plants) this.drop(job); return plants; }
  private drop(job: string) { this.begun.delete(job); this.came.delete(job); }
  grow(args: unknown, rule: GrownKind, levels: readonly number[]): Promise<Packed[][] | null> {
    const job = JSON.stringify([rule, args, levels]), had = this.begun.get(job); this.drop(job); return had ?? this.send(args, rule, levels);
  }
  /** What was begun and nobody took is let go. */
  forget() { this.begun.clear(); this.came.clear(); }
  private send(args: unknown, rule: GrownKind, levels: readonly number[], told: (plants: Packed[][] | null) => void = () => {}): Promise<Packed[][] | null> {
    return new Promise((done) => {
      let end = () => {}; const over = (plants: Packed[][] | null) => { this.ends.delete(stop); end(); told(plants); done(plants); }, stop = () => { giveUp(); end(); }; this.ends.add(stop);
      const giveUp = seat((leave) => {
        if (this.gone) { leave(); return; } let worker: Worker; try { worker = this.make(); } catch { leave(); over(null); return; }
        end = () => { worker.terminate(); leave(); };
        worker.onmessage = (ev: MessageEvent<{ plants: Packed[][] | null }>) => over(ev.data.plants); worker.onerror = worker.onmessageerror = () => over(null);
        try { worker.postMessage({ args, rule, levels }); } catch { over(null); }
      });
    });
  }
  /** Nobody waits for it any more. */
  dispose() { this.gone = true; this.forget(); const all = [...this.ends]; this.ends.clear(); for (const stop of all) stop(); }
}
