// What the new look may leave out of the page's picture until its shader program is ready, and what not (look/first-picture.ts). Kept beside
// the things, not on them: a mark in `userData` would go into every export of a thing.

/** Drawn in place of something that was seen: without it there would be a hole, so it is never left out. */
export const standsIn = new WeakSet<object>();
/** Holds only what has just come, whatever material it wears: it may wait. */
export const comesNew = new WeakSet<object>();
/** What is marked on `from` holds for `to` too, which takes its place. */
export function handOn(from: object, to: object) { if (standsIn.has(from)) standsIn.add(to); if (comesNew.has(from)) comesNew.add(to); }
