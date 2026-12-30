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
/** What an entry's bytes say; undefined without any, empty from malformed ones. */
export function entrySays(bytes: Uint8Array | undefined): Record<string, any> | undefined {
  try { return bytes && (JSON.parse(new TextDecoder().decode(bytes)) ?? {}); } catch { return {}; }
}
export type EntryPoint = { role: string; at: [number, number, number]; /** #12041: what a hand of whoever plays the thing does there */ plays?: string };
/** The points an entry declares, mm in its frame, by name. */
export function pointsIn(entry: Record<string, any> | undefined): Map<string, EntryPoint> {
  const points = new Map<string, EntryPoint>();
  for (const [name, p] of Object.entries((entry?.points ?? {}) as Record<string, { role?: string; at_mm?: unknown; plays?: string } | null>)) {
    if (typeof p?.role === 'string' && Array.isArray(p.at_mm) && p.at_mm.length === 3 && p.at_mm.every(Number.isFinite)) points.set(name, { role: p.role, at: p.at_mm as [number, number, number], ...(typeof p.plays === 'string' && { plays: p.plays }) });
  }
  return points;
}
/** Goes up each time the entries change. */
export const kindEntriesGeneration = (): number => generation;
