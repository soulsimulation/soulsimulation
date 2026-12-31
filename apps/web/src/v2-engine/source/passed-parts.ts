// A page that opens on a world where little happens, or falls far behind, plays the parts it missed without showing them:
// the page is given the copy they make, whole (worker.ts `catchUp`). The copy holds every node as it is now. What a part
// tells beside its nodes it does not hold: that a Soul went to sleep, a move that is still going on, what was said. This
// keeps the last of each of the parts passed over, and the copy is posted with it.
import { WOUND } from '../doing.ts';
import type { Happened } from './sound-record.ts';
import type { MoveRec, PartRec, RunEndRec, SaidRec } from './source.ts';

export type Passed = Pick<PartRec, 'said' | 'happened' | 'moves' | 'runEnds'>;
const MADE = 300;
/** Sentences kept, the newest: as many as the page lists (bridge.ts `view.speech`). */
const SAID = 300;

export class PassedParts {
  private words = new Map<string, Happened>();
  private moves = new Map<string, MoveRec>();
  private ends: RunEndRec[] = [];
  /** What creators placed in them, by node, the newest `MADE`. */
  private made = new Map<string, Happened>();
  private said: SaidRec[] = [];
  /** #10996: the last part whose lines the page was given, and the last whose lines are here: a part's picture may be shown before
   *  its words have come, and a copy taken anew plays the parts again from the first. So each line goes on once, and none is lost. */
  private given = -1;
  private here = -1;

  /** `p`: what a part tells. A body's newest wind-down word stands, and its newest move of each name (its record again, at
   *  its contact or its end, in place of the one before): one it is still in, the climb whose holds it is on. */
  add(p: Omit<Passed, 'said'>): void {
    for (const h of p.happened ?? []) {
      if (h.name !== undefined && WOUND.has(h.name)) this.words.set(h.node, h);
      if (h.made !== undefined) { this.made.set(h.made, h); if (this.made.size > MADE) this.made.delete(this.made.keys().next().value!); }
    }
    for (const m of p.moves ?? []) { const k = `${m.body}|${m.name}`; if (!(this.moves.get(k)!?.start > m.start)) this.moves.set(k, m); }
    this.ends.push(...(p.runEnds ?? []));
  }

  /** What was said in part `n`, once its words have come. */
  lines(n: number, said: readonly SaidRec[]): void {
    if (n <= this.given) return;
    this.here = n;
    this.said.push(...said);
    if (this.said.length > SAID) this.said = this.said.slice(-SAID);
  }

  /** What is kept, and no more of it from here on. `n`: the part that is posted with it, with its own lines. */
  take(n = this.here): Passed {
    const happened = [...this.words.values(), ...this.made.values()].sort((a, b) => a.at - b.at), moves = [...this.moves.values()].sort((a, b) => a.start - b.start);
    const runEnds = this.ends.filter((e) => moves.some((m) => m.body === e.body && m.start <= e.at && (e.run === undefined || m.run === e.run)));
    const said = this.said;
    this.given = Math.max(this.given, n);
    this.drop();
    return { ...(happened.length ? { happened } : {}), ...(moves.length ? { moves } : {}), ...(runEnds.length ? { runEnds } : {}), ...(said.length ? { said } : {}) };
  }

  /** The parts passed over are played again from the first. */
  drop(): void { this.words.clear(); this.made.clear(); this.moves.clear(); this.ends = []; this.said = []; this.here = this.given; }
  /** The next generation's parts are counted from 0; what was said in the last one's and not given yet is given with them. */
  next(): void { const said = this.said; this.drop(); this.said = said; this.given = this.here = -1; }
}
