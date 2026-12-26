// #6832: the content kinds' whole entries the page has (the build's looks file, use-v2-souls.ts), by kind name without its revision
// (`<namespace>:<name>`), for readers outside the drawing (camera/world-facts.ts: a thing's looks table, whatever draws it). No
// imports, so any chunk may read it.
let entries: ReadonlyMap<string, Uint8Array> = new Map();
let generation = 0;
/** Set once the looks file is here. In a development build a read of what the file has left out is said on the console (left-out.ts). */
export function setKindEntries(more: ReadonlyMap<string, Uint8Array>): void {
  entries = more; generation++;
  if (import.meta.env?.MODE === 'development') void import('./left-out.ts').then((m) => { m.hearLeftOut(console.error); entries = m.marked(more); generation++; });
}
/** A kind's entry by its plain name, or undefined. */
export const kindEntry = (plain: string): Uint8Array | undefined => entries.get(plain);
/** Goes up each time the entries change. */
export const kindEntriesGeneration = (): number => generation;
