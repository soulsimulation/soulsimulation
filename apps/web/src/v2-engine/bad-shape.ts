// #10091: one kind whose shape cannot be built does not stop the picture. The world keeps any record a creator defines, and
// the page builds a kind's shape when a thing of it is first drawn, stood on or covered with grass: a cylinder of 40 sides
// (the kit takes 32) threw there, and neither the grass nor anything placed after it was drawn, for everybody. So a shape is
// built once when its record is read (creator-kinds.ts `kindDef`); a kind that throws there is drawn as the box of its size,
// and the page says once which and why.
import { kitPhysics } from '@souls/generators';

/** Builds a kit's shapes as the world model will; throws what is wrong with them. The parsed kit is kept by the kit, so
 *  drawing the thing reads it no second time. */
export function built(args: unknown): void {
  if (!kitPhysics(args).box.every(Number.isFinite)) throw Error('its size is no number');
}

/** A kind's record with nothing but its size and its words. */
export function boxOnly(bytes: Uint8Array): Uint8Array {
  const e = JSON.parse(new TextDecoder().decode(bytes));
  return new TextEncoder().encode(JSON.stringify({ format: e.format, kind: e.kind, geometry: { bounds_mm: e.geometry?.bounds_mm }, text: { card: e.text?.card } }));
}

/** What went wrong, in a line: the first thing a check found, with where it is, or the error's own words. */
function why(e: unknown): string {
  const issue = (e as { issues?: { path: PropertyKey[]; message: string }[] } | null)?.issues?.[0];
  return issue ? `${issue.path.map(String).join('.')}: ${issue.message}` : e instanceof Error ? e.message : String(e);
}

const said = new Set<string>();
const unread = new Map<string, unknown>();
/** #12109: a record gave no picture, or (`e` null) one after all. Nothing is said yet: a library kind needs none, one the
 *  page doesn't know has the box of its solids. */
export function noPicture(full: string, e: unknown): void { if (e === null) unread.delete(full); else unread.set(full, e); }
/** Says once for each kind that things of it stand there and nothing is drawn of them, where its record is why. */
export function tellNothing(full: string): void { if (unread.has(full)) tellBox(full, unread.get(full), true); }

/** Says once for each kind that it is drawn as a box, or (`nothing`) not at all, and why. */
export function tellBox(full: string, e: unknown, nothing = false): void {
  const kind = full.replace(/@.*$/, '');
  if (said.has(kind) || said.size > 200) return;
  said.add(kind);
  console.warn(`${kind} is ${nothing ? 'not drawn, its record cannot be read' : 'drawn as a plain box, its shape cannot be built'}: ${why(e).slice(0, 300)}`);
}
