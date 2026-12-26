/** How long a followed Soul may be without a place in the picture, while the world still has it, before following ends. The
 *  picture plays about a second behind the world, more on a slow line. */
export const FOLLOW_GAP_MS = 10_000;

/** #9960: following goes by the Soul, not by the body it is drawn with. A Soul that puts on its first own look, or whose body
 *  is made anew, has another entity id: the list of Souls names it at once, while the chunks that still play hold the old
 *  one, so for a moment the Soul is nowhere in the picture. */
export class FollowGap {
  private soul: string | null = null;
  private since = 0;
  /** A frame that shows what is followed. */
  seen(): void { this.soul = null; }
  /** A frame that does not. Whether following is over: at once when it is no Soul or one the world no longer has
   *  (`here` false), else once it has been gone for FOLLOW_GAP_MS. */
  over(soul: string | null, here: boolean, now: number): boolean {
    if (!soul || !here) { this.soul = null; return true; }
    if (this.soul !== soul) { this.soul = soul; this.since = now; }
    return now - this.since >= FOLLOW_GAP_MS;
  }
}
