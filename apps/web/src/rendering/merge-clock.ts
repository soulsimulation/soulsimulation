/** When the page's still things are merged into fewer pieces: a quiet moment after they changed. A state (`revision`) counts as merged only
 *  once its merge has succeeded. The merge runs over several frames and is given up whole when a thing changes meanwhile; it is then tried
 *  again after five seconds, and after twice as long each time it fails again: the world is seldom at rest sooner, and each try holds the page. */
export class MergeClock {
  private merged = -1; private tried = -1; private seen = -1;
  private changedAt = 0; private stillAt = 0; private again = 0; private failed = 0; private attempt = 0; private running = false;
  /** Is it time to merge this state? Asked every frame. `covered`: nobody sees the page yet, and what is merged now is not drawn piece by piece
   *  first: it waits for half a second of changes at most. */
  due(state: number, now: number, covered = false): boolean {
    if (state === this.merged) return false;
    if (state === this.tried) return !this.running && now >= this.again;
    if (state !== this.seen) { if (this.seen === this.tried) this.changedAt = now; this.seen = state; this.stillAt = now; }
    return now - this.stillAt > 300 || now - this.changedAt > (covered ? 500 : 3000);
  }
  /** Its merge begins. Call what this returns when that has ended; a merge that a newer one has overtaken says nothing any more. */
  start(state: number): (held: boolean, now: number) => void {
    if (state !== this.tried) this.failed = 0;
    this.tried = this.seen = state; this.running = true; const attempt = ++this.attempt;
    return (held, now) => {
      if (attempt !== this.attempt) return;
      this.running = false; if (held) this.merged = state; else this.again = now + 5000 * 2 ** this.failed++;
    };
  }
  /** The merged pieces are gone: whatever state it is, it is to be merged again, once it rests. */
  forget() { this.merged = this.tried = this.seen = -1; this.running = false; this.attempt++; }
}
