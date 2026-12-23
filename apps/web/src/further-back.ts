// #9657: how much further behind the stream than play-delay.ts says a viewer's page plays, and why. When a still world wakes
// its first motion reaches the page about 0.4 s late, for the page learns of it from the edge's copy of the pointer. A page
// that is further back by then has not drawn past it, and nothing jumps.
//  - In silence it goes back while the world is still: 10 % slower, which nobody sees where nothing moves.
//  - While music made in the world is heard, the picture's time is the music's tempo, and a Soul that plays may be the still
//    world. So it goes back once, slowly, and stays there for as long as the music is heard.
// Kept apart from PlayDelay's own ticks: those follow the viewer's connection, and shrink after a good minute.
import { CATCH_S } from './live-clock.ts';

/** Whether music made in the world (a piano, a radio, a dance floor) is heard on this page now: written by the sound layer
 *  (gen-mesh/sound.ts), where it also turns the page's own music down, and held 2.5 s after the last of it. */
export const musicHeard = { now: false };

const TPS = 20;
/** The furthest in silence while the world is still, and while music is heard, ticks. */
export const STILL_BACK = 12, MUSIC_BACK = 9;
/** How fast it goes there, and home again, ticks a tick. Home is slow enough for what is carried: the target it is placed by
 *  is that much times CATCH_S from the picture, at most two ticks, as with PlayDelay's STEP. */
const SLOWER = 0.1, IN_MUSIC = 0.03, HOME = 0.05;
/** The clock plays SLOWER when its target is this many ticks behind it (live-clock.ts): given at once, for a still time is
 *  often short. Only where nothing moves. */
const LEAD = SLOWER * CATCH_S * TPS;

export class FurtherBack {
  /** How much further back now, ticks: part of what live-target.ts `liveDelay` says. */
  ticks = 0;
  /** The tick the page drew last (live-target.ts); null before the first. The bridge keeps chunks as far as this. */
  tick: number | null = null;
  private want = 0;

  /** Before a frame `dtS` s after the last. `behind`: how many ticks the clock is behind where it would be with none of
   *  this; null when it starts. `still`: the picture goes on by a still world's word. */
  aim(dtS: number, behind: number | null, still: boolean, heard: boolean): void {
    const was = this.want, by = Math.max(0, dtS) * TPS;
    this.want = heard ? MUSIC_BACK : still ? STILL_BACK : 0;
    if (behind === null) { this.ticks = heard ? MUSIC_BACK : 0; return; }
    if (this.want > this.ticks) this.ticks = Math.min(this.want, heard ? this.ticks + IN_MUSIC * by : Math.max(this.ticks, LEAD) + SLOWER * by);
    else if (this.want < this.ticks) {
      // on the way home it starts from where the picture is, which may never have come as far as it was to go
      if (this.want < was) this.ticks = Math.max(this.want, Math.min(this.ticks, behind));
      this.ticks = Math.max(this.want, this.ticks - (heard ? IN_MUSIC : HOME) * by);
    }
  }
}
