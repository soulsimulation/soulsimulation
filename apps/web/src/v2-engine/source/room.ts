// #11962: the replica's memory (WASM) starts at 1 MB and grows a little at a time while a world's first file is read into it: to 143 MB in a large
// world. Most of the time a step costs nothing. Safari's engine keeps only so many memories that can grow in place (8 at once on a Mac, all
// workers of a page together); any other is copied whole at each step. Reading Eden's first file and taking its picture out took 12 to 23 s so,
// where it takes 0.3 s else, and at most 552 MB were held at once instead of 294 (measured in that engine on a Mac). So the reader's worker
// takes the room in one step before it reads: the same in both cases.

/** What the replica's module gives back when it has started, the parts used. */
type Exports = { __wbindgen_malloc(bytes: number, align: number): number; __wbindgen_free(at: number, bytes: number, align: number): void };

/** The room a world takes in the replica, from its first file: that file's size and how many records it holds. It covers the second file too,
 *  read while the first world is still held: three worlds of 0.8 to 11 thousand records then lie at 92 to 96 % of it, and at half of it before
 *  (Eden 58 of 123 MB). What isn't used is length, not memory: nothing is written there. A world is read out a few hundred records at a time
 *  (changed.ts), so it never stands there a second time as one picture. */
export const roomFor = (fileBytes: number, records: number) => Math.round(fileBytes * 6.5 + records * 5_600);

/** Has the replica's memory grow by `bytes` in one step (its allocator takes the room and gives it back to itself, untouched). Refused, or a
 *  replica that cannot be asked: nothing, and the memory grows step by step as it needs. */
export function takeRoom(started: unknown, bytes: number): void {
  const x = started as Partial<Exports> | null | undefined;
  if (typeof x?.__wbindgen_malloc !== 'function' || typeof x.__wbindgen_free !== 'function') return;
  try { x.__wbindgen_free(x.__wbindgen_malloc(bytes, 1), bytes, 1); } catch { /* no such room: as before */ }
}
