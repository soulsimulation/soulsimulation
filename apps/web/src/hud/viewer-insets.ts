import type { ViewportInsets } from '../world/WorldViewport.ts';

/** What can lie over an edge of the world: panels, the top bar, the camera's and the time's controls, a conversation. */
export const EDGE_OVERLAYS = '.human-panel, .world-hud, .viewer-camera, .viewer-history, .dialogue-dock, .soul-chat';

/** What is read of an overlay: any HTMLElement is one. */
export interface Overlay { hidden: HTMLElement['hidden']; dataset: { inset?: string }; parentElement: { closest(s: string): unknown } | null; matches(s: string): boolean; closest(s: string): unknown; getBoundingClientRect(): DOMRect }

/** How far the overlays reach into the world's viewport from each edge. `panels`: whether the panels are open.
 *  What lies inside a panel (the conversation on a Soul's card) takes no more of the world than the panel does, so only
 *  the panel counts: taken for a dock at the left edge, it left no world at all beside the panel at the right. */
export function edgeInsets(viewport: Pick<Element, 'getBoundingClientRect'>, overlays: Iterable<Overlay>, panels: boolean, phone: boolean): ViewportInsets {
  const v = viewport.getBoundingClientRect(), next: ViewportInsets = {};
  for (const el of overlays) {
    if (el.hidden || (el.matches('.human-panel') && !panels) || el.dataset.inset === 'none' || (el.matches('.viewer-history') && el.closest('.world-hud'))) continue;
    if (el.parentElement?.closest('.human-panel')) continue;
    const p = el.getBoundingClientRect();
    if (!p.width || !p.height || p.right <= v.left || p.left >= v.right || p.bottom <= v.top || p.top >= v.bottom) continue;
    // DLG2: the dialogue dock is a left column (desktop) or bottom sheet (phone); keep Souls out from under it.
    const edge = el.matches('.human-panel, .dialogue-dock, .soul-chat') ? phone ? 'bottom' : el.matches('.dialogue-dock') ? 'left' : 'right'
      : el.matches('.viewer-history') ? 'bottom'
      : 'top';
    const covered = edge === 'bottom' ? v.bottom - Math.max(v.top, p.top)
      : edge === 'right' ? v.right - Math.max(v.left, p.left)
      : edge === 'left' ? Math.min(v.right, p.right) - v.left
      : Math.min(v.bottom, p.bottom) - v.top;
    next[edge] = Math.max(next[edge] ?? 0, Math.ceil(covered));
  }
  return next;
}
