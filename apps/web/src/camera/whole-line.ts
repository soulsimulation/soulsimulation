// A cut away from who is on screen waits for the end of the line they are saying. Only for the lines being said when the cut is first
// wanted: what is said after them does not hold it, so people who talk in turns hold it no longer than one line. Plain data, no clock.
export class WholeLine {
  private lines: Map<string, number> | null = null;
  /** `shown`: who is on screen now; `next`: who is in the picture wanted instead; `saying`: who speaks, since when. Asked every time the cut is wanted. */
  waits(shown: readonly string[], next: readonly string[], saying: ReadonlyMap<string, number>): boolean {
    this.lines ??= new Map(shown.filter((id) => saying.has(id)).map((id) => [id, saying.get(id)!]));
    for (const [id, at] of this.lines) if (!next.includes(id) && Math.abs((saying.get(id) ?? Infinity) - at) < .5) return true;
    return false;
  }
  /** No cut is wanted, or it was made. */
  done(): void { this.lines = null; }
}
