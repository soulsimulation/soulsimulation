// #8120: shapes the graphics card alone holds. Once a shape is drawn its numbers lie twice in memory: in the page, and on the card, which
// draws from its own copy. Safari on a phone counts both, and ends a page that holds too much. On a phone in a world with very many things
// (`cardAlone`) the page gives its copy up as soon as the card has taken it, for numbers that can be made again from little, the same to the
// byte: a house's normals and colours, the one shape a house casts its shadow with. Whoever asks for them afterwards (a ray, a copy, a card that
// was lost and takes everything anew) is given them: they are made in that moment, and go again when the card has them.
import type * as THREE from 'three';

type Numbers = THREE.TypedArray;
type Holder = { array: Numbers; onUpload(f: () => void): unknown };
let on = false;
const gone = new WeakSet<object>();
/** What was given up and not asked for again since, and how often something was made again (tests and probes). */
export const cardAloneStats = { holders: 0, bytes: 0, again: 0 };
/** From now on shapes that are made give their numbers up; those that stand keep them. */
export function cardAlone(yes: boolean): void { on = yes; }

/** `holder`'s numbers go once the card has them; `again` makes them anew, the same. */
export function giveUp(holder: Holder, again: () => Numbers): void {
  if (!on) return;
  holder.onUpload(() => {
    const had = Object.getOwnPropertyDescriptor(holder, 'array'); if (!had || had.get) return;
    const bytes = (had.value as Numbers).byteLength; if (!bytes) return;
    cardAloneStats.holders++; cardAloneStats.bytes += bytes; gone.add(holder);
    const back = (value: Numbers) => { cardAloneStats.holders--; cardAloneStats.bytes -= bytes; gone.delete(holder); Object.defineProperty(holder, 'array', { value, writable: true, enumerable: true, configurable: true }); };
    Object.defineProperty(holder, 'array', { enumerable: true, configurable: true, set: back, get() { cardAloneStats.again++; const a = again(); back(a); return a; } });
  });
}

/** `o.raycast`, but normals the card alone holds stay there: a ray that hit a house had them all made again, for a hit's smoothed `normal`, which
 *  nobody asks for. Such a hit has none; its `face.normal` comes from the corners as ever. */
export function rayOver(o: THREE.Object3D, ray: THREE.Raycaster, hits: THREE.Intersection[]): void {
  const at = cardAloneStats.holders ? (o as THREE.Mesh).geometry?.attributes as Record<string, unknown> | undefined : undefined, normal = at?.normal;
  if (!normal || !gone.has(normal)) { o.raycast(ray, hits); return; }
  at!.normal = undefined; try { o.raycast(ray, hits); } finally { at!.normal = normal; }
}
