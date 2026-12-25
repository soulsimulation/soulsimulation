import type { CameraPose } from '../../../mars/viewer/engine/camera/shots.ts';
import type { WorldRenderedVisibility } from './WorldRenderedVisibility.ts';
/** #2195, #10655: whether scenery hides the Souls behind their name cards, two points per body (chest, top of the head).
 *
 *  Twice a second the cards that have waited longest are taken, at most `BATCH`. One picture looks up what is in the scene;
 *  the next ones ask for a card each, and for more while there is time. So no picture stops for all of them. */
export const CARD_CHECKS = { roundMs: 500, batch: 8, /** Of one picture; a card begun is finished. */ ms: 1 } as const;
type Card = { occluded: boolean; checkedAt: number };
type Sight = Pick<WorldRenderedVisibility, 'prepareFresh' | 'drawn' | 'seenBy' | 'reset'>;

export class CardChecks<C extends Card> {
  private batch: C[] = [];
  private roundAt = -Infinity;
  /** The dearest picture so far, all pictures that did something, and what they took, ms. */
  readonly stats = { most: 0, pictures: 0, ms: 0, checks: 0 };
  private readonly sight: Sight;
  constructor(sight: Sight) { this.sight = sight; }
  reset() { this.batch = []; this.roundAt = -Infinity; this.sight.reset(); }
  /** Once a picture. `due`: the cards worth asking for, asked at the start of a round; `at`: where a card's Soul stands
   *  now, null when it is gone. */
  frame(now: number, due: () => C[], roots: () => Parameters<Sight['prepareFresh']>[0], pose: () => CameraPose, at: (card: C) => readonly number[] | null) {
    const from = performance.now();
    try {
      if (now - this.roundAt >= CARD_CHECKS.roundMs) {   // also ends a round that was not done: its last cards are the first now
        this.roundAt = now; this.batch = due().sort((a, b) => a.checkedAt - b.checkedAt).slice(0, CARD_CHECKS.batch); if (!this.batch.length) return;
        this.sight.prepareFresh(roots());
      } else {
        if (!this.batch.length) return;
        const eye = pose(), until = from + CARD_CHECKS.ms;
        this.sight.drawn(() => {
          do {
            const card = this.batch[0], p = at(card);
            if (p) {
              const seen = this.sight.seenBy(until, eye, ['soul'], { soul: { p: [p[0], p[1], p[2]], yaw: 0, points: [[p[0], p[1] + 1.1, p[2]], [p[0], p[1] + 1.8, p[2]]] } }); this.stats.checks++;
              if (seen === null) return;   // a large model's cells are being made: this card again in the next picture
              card.occluded = seen === 0; card.checkedAt = now;
            }
            this.batch.shift();
          } while (this.batch.length && performance.now() < until);
        });
      }
    } catch { this.reset(); this.roundAt = now; return; }
    const took = performance.now() - from; this.stats.pictures++; this.stats.ms += took; this.stats.most = Math.max(this.stats.most, took);
  }
}
