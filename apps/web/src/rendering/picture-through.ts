// #10212: whether the graphics card is THROUGH with a picture, every screen pass of it, and not merely given it. A driver does much of its work for
// a program at the first draw with it, so the first whole picture of a world can take the card two seconds. The page meets that wait at its next
// question to the card: behind the cover if the cover knows about it, in plain view if not. A fence is the one question that never waits.

/** Where the signal never comes, a page opens after this all the same, and asks no second time. */
export const THROUGH_MS = 5_000;

type Gl = Pick<WebGL2RenderingContext, 'fenceSync' | 'getSyncParameter' | 'deleteSync' | 'flush' | 'isContextLost' | 'SYNC_GPU_COMMANDS_COMPLETE' | 'SYNC_STATUS' | 'UNSIGNALED'>;

export class PictureThrough {
  private readonly gl: Gl;
  private fence: WebGLSync | null = null; private carries = -1; private since = 0;
  /** With how many models of the first view it is through; -1 before the first picture. */
  seen = -1;
  constructor(gl: Gl) { this.gl = gl; }
  /** A whole picture with so many models of the first view was just handed over. */
  drawn(models: number, now: number) {
    if (this.fence || models <= this.seen) return;
    this.fence = this.gl.fenceSync(this.gl.SYNC_GPU_COMMANDS_COMPLETE, 0); if (!this.fence) { this.seen = Infinity; return; }
    this.gl.flush(); this.carries = models; this.since = now;
  }
  /** Whether that picture is still on its way. Meanwhile nothing more is drawn: nobody would see it, and it would only stand in line behind it. */
  waits(now: number): boolean {
    if (!this.fence) return false;
    const late = now - this.since >= THROUGH_MS || this.gl.isContextLost();
    if (!late && this.gl.getSyncParameter(this.fence, this.gl.SYNC_STATUS) === this.gl.UNSIGNALED) return true;
    this.gl.deleteSync(this.fence); this.fence = null; this.seen = late ? Infinity : this.carries; return false;
  }
}
