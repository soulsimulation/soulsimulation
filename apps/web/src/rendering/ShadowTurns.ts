/** Night: a pass now and then, for whoever came meanwhile. */
export const NIGHT_EVERY = 120;
/** In which pictures the sun's shadows are drawn anew.
 *
 *  While the sun gives light: in every `every`-th. While the light that throws them gives nothing, nobody reads its maps
 *  (SUN_GIVES in WorldLook.ts), so only every NIGHT_EVERY-th picture draws them: what is new gets its shadow programs linked
 *  and its buffers sent then, and not all at once at dawn. The first picture with light in it has shadows of its own, however
 *  long ago the last were drawn: three draws them before it draws the picture.
 *
 *  The light is never taken out of the scene and never stops being a shadow light: that would link every material anew. */
export class ShadowTurns {
  private lit = false;
  private at = 0;
  /** Before each draw, when the sun's strength for it is set. */
  next(map: { autoUpdate: boolean; needsUpdate: boolean }, sun: { readonly intensity: number }, every: number) {
    const lit = sun.intensity > 0;
    if (lit !== this.lit) { this.lit = lit; this.at = lit ? 0 : 1; }
    map.autoUpdate = lit && every <= 1;
    // left to stand until it is drawn: the page may hold its first pictures back
    if (!map.autoUpdate && this.at++ % (lit ? every : NIGHT_EVERY) === 0) map.needsUpdate = true;
  }
}
