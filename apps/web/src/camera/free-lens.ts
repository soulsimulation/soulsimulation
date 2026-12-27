// #11104: the lens of the viewer's own camera. Broadcast films with many lenses, and whoever took the camera from it kept
// the last shot's, so Free opened strangely close or wide by chance. Here it goes back to the page's own.
import type { WorldCameraMode } from '../WorldBroadcast.ts';

export const PAGE_LENS = 45;
/** How long the way back takes, seconds: it begins and ends gently, so it does not read as a jump. */
const BACK = 0.8;

/** Asked once a frame: the lens to draw with now. `mode`: whose the camera is, the viewer's own when 'manual'; `dt`: seconds
 *  since the last frame; `inHand`: the viewer drags or zooms now: the lens stays as it is, so that nothing swims under the hand,
 *  and goes back once it lets go; `still`: no movement is wanted (reduced motion): the lens is the page's at once. While the
 *  camera is not the viewer's the lens is left alone, except that Follow never starts with one from halfway. */
export function freeLens(): (lens: number, mode: WorldCameraMode, dt: number, inHand?: boolean, still?: boolean) => number {
  let from: number | null = null, t = 0, last = NaN;
  return (lens, mode, dt, inHand = false, still = false) => {
    if (mode !== 'manual') { const left = mode === 'follow' && lens === last; from = null; last = NaN; return left ? PAGE_LENS : lens; }
    if (inHand) { from = null; return last = lens; }
    if (still || lens === PAGE_LENS) { from = null; return last = PAGE_LENS; }
    if (from === null || lens !== last) { from = lens; t = 0; }
    t += Math.max(0, dt);
    const u = Math.min(1, t / BACK);
    return last = u === 1 ? PAGE_LENS : from + (PAGE_LENS - from) * u * u * (3 - 2 * u);
  };
}
