// What a key and a flick are, for the page's first file and for the pieces loaded after it: it imports nothing, so a piece that
// needs it does not draw the cameras or the director along (#10946).

/** A swipe travels more than SWIPE_MIN_PX sideways, at least SWIPE_RATIO times its vertical travel, within SWIPE_MAX_MS. */
export const SWIPE_MIN_PX = 60, SWIPE_RATIO = 2, SWIPE_MAX_MS = 400;
/** A ring older than this (since its last swipe) is made again on the next swipe. */
export const RING_FRESH_MS = 20_000;

/** +1 next (a flick to the left), -1 previous (to the right), 0 not a swipe. */
export function swipeStep(dx: number, dy: number, ms: number): 1 | -1 | 0 {
  if (!(ms >= 0 && ms <= SWIPE_MAX_MS) || Math.abs(dx) <= SWIPE_MIN_PX || Math.abs(dx) < SWIPE_RATIO * Math.abs(dy)) return 0;
  return dx < 0 ? 1 : -1;
}

/** Something is being typed. */
export function editableEvent(event: KeyboardEvent): boolean {
  if(event.isComposing || event.keyCode===229) return true;
  return event.composedPath().some(target => {
    const element=target as HTMLElement;
    return /^(INPUT|TEXTAREA|SELECT)$/.test(element.tagName??'') || element.isContentEditable || element.getAttribute?.('role')==='textbox';
  });
}
