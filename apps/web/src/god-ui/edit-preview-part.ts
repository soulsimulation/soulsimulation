// Whether this page shows Build's boxes, and their code, which comes only where they are shown (edit-preview.ts). While it
// is on its way, and where it does not come, Build is as it was before there were boxes.
import type { Intersection, Object3D } from 'three';
import { loadAlone } from '../quietly.ts';

/** Whether every creator's page shows the boxes: off until they are approved. The address decides for one page (`?boxes=1`, `?boxes=0`). */
export const PREVIEW_BOXES = false;
export const previewBoxes = (search = typeof location === 'undefined' ? '' : location.search): boolean => {
  const said = new URLSearchParams(search).get('boxes');
  return said === null ? PREVIEW_BOXES : said === '1';
};

export type Preview = typeof import('./edit-preview.ts');
/** The boxes' code; null on a page that does not show them, and when it does not come. */
export const loadPreview = async (on = previewBoxes(), load = (): Promise<Preview> => import('./edit-preview.ts')): Promise<Preview | null> =>
  on ? loadAlone(load).catch(() => null) : null;

/** Who draws many things of one look as copies of it (EntityInstancer.ts). */
export type Copies = { copyAt(mesh: Object3D, place: number): { id: string } | null };
/** The entities a ray's hit is on, the innermost first: the copy it met (a book, a mug), or what the object hit hangs in. */
export function drawnFor(hit: Intersection, copies?: Copies): string[] {
  const copy = hit.instanceId === undefined ? null : copies?.copyAt(hit.object, hit.instanceId), out = copy ? [copy.id] : [];
  for (let o: Object3D | null = hit.object; o; o = o.parent) if (typeof o.userData.entity === 'string') out.push(o.userData.entity);
  return out;
}
