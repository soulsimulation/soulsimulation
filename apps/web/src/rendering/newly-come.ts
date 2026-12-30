// What has just come into the world, for the new look: only that may be left out of the page's picture until its shader program is ready
// (look/first-picture.ts). Whoever puts a thing where nothing stood says so. Whatever nobody marked may stand in for something that was seen
// (a merged batch, a thing built anew, a body after its loading figure), and the page waits for it, or there would be a hole. Kept beside
// the things, not on them: a mark in `userData` would go into every export of a thing.
import type * as THREE from 'three';

/** 0: nobody has asked to draw it yet. Else until when (ms) it and its parts count as new. */
const come = new WeakMap<object, number>(), OLD = -Infinity;
const marked = (o: THREE.Object3D) => { let q: THREE.Object3D | null = o; while (q && !come.has(q)) q = q.parent; return q; };
/** Nothing stood where this is: it is new, and so is what hangs on it, also what is hung on it later. */
export const comesNew = (o: THREE.Object3D) => { come.set(o, 0); };
/** This one, and what hangs on it, takes the place of something that was seen. */
export const takesPlace = (o: THREE.Object3D) => { come.set(o, OLD); };
/** Was it said to take the place of something that was seen? */
export const standsIn = (o: THREE.Object3D) => { const root = marked(o); return !!root && come.get(root) === OLD; };
/** Nobody has asked to draw it, or what it hangs on, since it came. */
export const unseen = (o: THREE.Object3D) => { const root = marked(o); return !!root && come.get(root) === 0; };
/** `to` is there instead of `from`, and just as new. */
export const handOn = (from: THREE.Object3D, to: THREE.Object3D) => { const until = come.get(from); if (until !== undefined) come.set(to, until); };
/** May it still be left out? The first question starts the time of the whole thing: all of it comes within `ms`, or the page waits. */
export function isNew(o: THREE.Object3D, now: number, ms: number): boolean {
  const root = marked(o); if (!root) return false; if (come.get(root) === 0) come.set(root, now + ms); return now < come.get(root)!;
}
/** It was in a picture nobody had to leave it out of: what comes in its place later is not new. */
export const wasDrawn = (o: THREE.Object3D) => { const root = marked(o); if (root && come.get(root) === 0) come.set(root, OLD); };
/** Whoever has a thing that will take the place of something seen asks here before it is put there, by one mesh drawn as it will be, and waits for
 *  the answer: then its programs are there and no picture waits for one (look/coming.ts). No answer to wait for, or nobody to ask: it is put there
 *  now. Who names it early finds its programs made when it has it.
 *  `on`: a model many share, by what it hangs on. */
export const comesSoon: { ready: ((mesh: THREE.Mesh, on?: THREE.Object3D | null) => Promise<void> | null) | null } = { ready: null };
