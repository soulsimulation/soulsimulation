// #9129: the pictures a slide may name. A slide's line `picture: <id>` names a row of content/library/pictures.json;
// each row is a file of this repository the page's build already serves. The address is the build's, looked up here by
// the row's file: nothing a Soul types is ever loaded, and an id that is no row draws no picture (`slide.picture-unknown`).
import library from '../../../../../content/library/pictures.json' with { type: 'json' };
import { mediaKind } from '../art-media.ts';

/** The served address of each file a row may name. A row whose file is not here draws no picture (slide-pictures.test.ts
 *  holds the two lists together). */
const SERVED: Record<string, string> = {
  'apps/web/src/media/gallery-study.svg': new URL('../../media/gallery-study.svg', import.meta.url).href,
  'apps/web/pwa/icon-mark.png': new URL('../../../pwa/icon-mark.png', import.meta.url).href,
  'apps/web/pwa/icon-social.png': new URL('../../../pwa/icon-social.png', import.meta.url).href,
};
const ROWS = new Map((library as { pictures: { id: string; title: string; file: string }[] }).pictures.map((r) => [r.id, r]));
const row = (id: string) => ROWS.get(id.startsWith('picture:') ? id : `picture:${id}`);

/** The ids a slide may name, as the list has them. */
export const pictureIds = (): string[] => [...ROWS.keys()];
/** The served address of the picture a slide names (`picture:colour_study`, or `colour_study`), by the art frames'
 *  reader (art-media.ts): an image it accepts, or null: no such row, or not a picture the site serves. */
export function pictureUrl(id: string): string | null {
  const url = pictureAddress(id);
  // the build inlines a small picture in the page itself (`data:image/…`): the build's own bytes, which the frames'
  // reader refuses from a Soul and is not asked about here
  return url && (mediaKind(url) === 'image' || url.startsWith('data:image/')) ? url : null;
}
/** The build's address of a row's file, before the reader's check (null: no such row, or a file not served). */
export const pictureAddress = (id: string): string | null => SERVED[row(id)?.file ?? ''] ?? null;
