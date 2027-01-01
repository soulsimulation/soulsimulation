// A cut that Broadcast chooses waits for the end of a short moment: somebody on screen has just left off what they did and is still letting
// go, coming down, getting up. It reads only what the bodies are drawn doing and names no act. What breaks a picture (nobody to be seen,
// something before the lens) does not ask here. Plain data, no clock.

/** Seconds from the end of an act in which its moment still goes on, and the longest one cut waits for such moments, one after another. */
export const MOMENT = { lasts: 1.2, most: 1.5 };
/** Standing and going about; and talk, whose end is its line's (whole-line.ts). */
const PLAIN = /^(idle|stand|walk|jog|run|turn|stroll)/, TALK = /convers|talk|listen/;

export class JustEnded {
  private readonly doing = new Map<string, string>(); private readonly over = new Map<string, number>();
  private since: number | null = null;
  /** What `id` is drawn doing now. */
  see(id: string, activity: unknown, now: number): void {
    const does = typeof activity === 'string' ? activity : '', did = this.doing.get(id); if (does === did) return;
    this.doing.set(id, does);
    if (!does || PLAIN.test(does)) { if (did && !PLAIN.test(did) && !TALK.test(did)) this.over.set(id, now); } else this.over.delete(id);
  }
  /** Whether a cut away from `shown` waits. Asked as long as one may come. */
  waits(shown: readonly string[], now: number): boolean {
    if (!shown.some((id) => now - (this.over.get(id) ?? -Infinity) < MOMENT.lasts)) { this.since = null; return false; }
    return now - (this.since ??= now) < MOMENT.most;
  }
}
