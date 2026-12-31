// #10179: what the page gives a body the world itself moves, beside where it is: its look, the ground as it is drawn and
// what its shiny parts mirror. A file of its own, so a page whose world has no such body never loads any of it
// (WorldMovedBodies.ts asks for it with the first one).
import type { insidePicture, mirrorPlace } from '../rendering/look/groups/reflections.ts';
import { loadAlone } from '../start/quietly.ts';

/** The spaces with a picture of their own, once that part of the look is here: it is in nobody's first load. */
let spaces: { insidePicture: typeof insidePicture; mirrorPlace: typeof mirrorPlace } | null = null;
void loadAlone(() => import('../rendering/look/groups/reflections.ts')).then((m) => { spaces = m; }, () => { /* the scene's own is mirrored */ });

export { laidGround } from '../creatures/laid-ground.ts';
export { loadLook } from '../creatures/looks.ts';

/** What shiny parts mirror at x, y, z, m: in a space with a picture of its own that picture, else the scene's. */
export function mirrorAt(x: number, y: number, z: number): { map: NonNullable<ReturnType<typeof insidePicture>>; strength: number } | null {
  if (!spaces) return null;
  const { uMirrorMiddle: { value: m }, uMirrorSpan: { value: s } } = spaces.mirrorPlace, map = m.w > 0 ? spaces.insidePicture() : null;
  return map && ((x - m.x) / s.x) ** 2 + ((y - m.y) / s.y) ** 2 + ((z - m.z) / s.z) ** 2 < 1 ? { map, strength: 1 } : null;
}
