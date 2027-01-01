// #10212: hands kinds of plants to workers (grow.worker.ts), one kind each, and gives back their geometry.
import { seat } from '../worker-seats.ts';
import type { GrownKind, Packed } from './plan.ts';

/** A worker for each kind, as seats are free. A job that cannot be done gives null: the page then does it itself. */
export class GrowAway {
  private readonly ends = new Set<() => void>();
  private readonly make: () => Worker;
  /** Begun before anybody asked, by kind and shapes. */
  private readonly begun = new Map<string, Promise<Packed[][] | null>>();
  private gone = false;
  constructor(make: () => Worker = () => new Worker(new URL('./grow.worker.ts', import.meta.url), { type: 'module' })) { this.make = make; }
  static get able() { return typeof Worker !== 'undefined'; }
  /** Begins what `grow` will be asked for later. */
  begin(args: unknown, rule: GrownKind, levels: readonly number[]) { const job = JSON.stringify([rule, args, levels]); if (!this.begun.has(job)) this.begun.set(job, this.send(args, rule, levels)); }
  grow(args: unknown, rule: GrownKind, levels: readonly number[]): Promise<Packed[][] | null> {
    const job = JSON.stringify([rule, args, levels]), had = this.begun.get(job); this.begun.delete(job); return had ?? this.send(args, rule, levels);
  }
  /** What was begun and nobody took is let go. */
  forget() { this.begun.clear(); }
  private send(args: unknown, rule: GrownKind, levels: readonly number[]): Promise<Packed[][] | null> {
    ((globalThis as { __grow?: unknown[] }).__grow ??= []).push([Math.round(performance.now()), 'asked', rule.of]);
    return new Promise((done) => {
      let end = () => {}; const over = (plants: Packed[][] | null) => { this.ends.delete(stop); end(); done(plants); }, stop = () => { giveUp(); end(); }; this.ends.add(stop);
      const giveUp = seat((leave) => {
        ((globalThis as { __grow?: unknown[] }).__grow ??= []).push([Math.round(performance.now()), 'seat', rule.of]);
        if (this.gone) { leave(); return; } let worker: Worker; try { worker = this.make(); } catch { leave(); over(null); return; }
        end = () => { worker.terminate(); leave(); };
        worker.onmessage = (ev: MessageEvent<{ plants: Packed[][] | null; at?: number[] }>) => { ((globalThis as { __grow?: unknown[] }).__grow ??= []).push([Math.round(performance.now()), 'here', rule.of, ...(ev.data.at ?? []).map((t) => Math.round(t - performance.timeOrigin))]); over(ev.data.plants); }; worker.onerror = worker.onmessageerror = () => over(null);
        try { worker.postMessage({ args, rule, levels }); } catch { over(null); }
      });
    });
  }
  /** Nobody waits for it any more. */
  dispose() { this.gone = true; this.begun.clear(); const all = [...this.ends]; this.ends.clear(); for (const stop of all) stop(); }
}
