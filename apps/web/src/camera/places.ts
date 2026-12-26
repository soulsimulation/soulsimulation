// #10979: where a world's settlements are. What was built is told apart into places by the open ground between them, and
// a picture of the world (the one the page opens on, Broadcast's overviews) shows the heart of one of them, never the
// middle of them all, which in a world with two settlements is bare ground. A world with one settlement is no list of
// places: whoever asks keeps the framing it had. Plain numbers in and out, no import: the page's first part carries it.

/** Something that stands: its middle on the ground, whether it gives light. */
export type Spot = { x: number; z: number; lit?: boolean };
export type Box = [number, number, number, number];
/** One settlement: its things, the Souls in it, and its heart, the part where most stands (`box`, [x0, z0, x1, z1];
 *  `full` things and `lit` lights in it; `cell`, the PLACE_GAP cell of its middle, a name that stays while what happens
 *  there changes). */
export type Place = { cell: string; things: number[]; full: number; lit: number; souls: number; box: Box };

/** Things in cells of this size (m) that touch, corners too, are one place: open ground wider than two cells always parts
 *  two places, narrower than one never does. */
export const PLACE_GAP = 60;
/** Fewer things than this in its heart are no place (a stop on a road, the lamps along it). */
export const PLACE_LEAST = 6;
/** The side of the cells the heart is looked for in (m): it is the three by three of them that holds most. */
export const HEART_CELL = 20;
/** What a light counts for over another thing, looking for the heart. */
const LIGHT = 1;

const key = (x: number, z: number, size: number) => `${Math.floor(x / size)},${Math.floor(z / size)}`;
const round = (k: string): string[] => { const [x, z] = k.split(',').map(Number), out: string[] = []; for (let i = -1; i <= 1; i++) for (let j = -1; j <= 1; j++) out.push(`${x + i},${z + j}`); return out; };
function byCell(spots: readonly { x: number; z: number }[], which: readonly number[], size: number): Map<string, number[]> {
  const out = new Map<string, number[]>();
  for (const i of which) { const s = spots[i]; if (!Number.isFinite(s.x) || !Number.isFinite(s.z)) continue; const k = key(s.x, s.z, size), l = out.get(k); if (l) l.push(i); else out.set(k, [i]); }
  return out;
}

/** Lower than this (m) a thing is a rug or a path: nothing a picture can be of. */
const STANDS = 1.5;
type Def = { components: object }; type Thing = { def: string; in: { parent: string }; state?: Record<string, unknown> };
/** What stands on the ground of a page's world model: things as high as STANDS, and whether they give light. */
export function standing<E extends Thing, D extends Def>(m: { entities: ReadonlyMap<string, E>; resolvedDef(ref: string): D | undefined; worldPose(e: E): { x: number; z: number }; footprint(e: E): readonly { y0: number; y1: number }[] }): Spot[] {
  const out: Spot[] = [];
  for (const e of m.entities.values()) if (e.in.parent === 'world') try {
    const d = m.resolvedDef(e.def); if (!d || 'landform' in d.components) continue;
    let low = Infinity, high = -Infinity; for (const b of m.footprint(e)) { low = Math.min(low, b.y0); high = Math.max(high, b.y1); }
    if (high - low >= STANDS) { const { x, z } = m.worldPose(e); out.push({ x, z, lit: e.state?.on !== false && e.state?.lit !== false && ('light' in d.components || 'lights' in d.components) }); }
  } catch { /* no footprint to work out: it doesn't count */ }
  return out;
}

/** The heart of `which` of the spots: the box round what stands in the fullest HEART_CELL three by three. */
export function heartOf(spots: readonly Spot[], which: readonly number[] = spots.map((_, i) => i)): Box | null {
  const cells = byCell(spots, which, HEART_CELL), w = new Map<string, number>();
  for (const [k, l] of cells) w.set(k, l.reduce((a, i) => a + (spots[i].lit ? 1 + LIGHT : 1), 0));
  let best: string | null = null, most = 0;
  for (const k of [...cells.keys()].sort()) { const n = round(k).reduce((a, r) => a + (w.get(r) ?? 0), 0); if (n > most) { most = n; best = k; } }
  if (best === null) return null;
  const box: Box = [Infinity, Infinity, -Infinity, -Infinity];
  for (const k of round(best)) for (const i of cells.get(k) ?? []) { const s = spots[i]; box[0] = Math.min(box[0], s.x); box[1] = Math.min(box[1], s.z); box[2] = Math.max(box[2], s.x); box[3] = Math.max(box[3], s.z); }
  return box;
}

/** The world's places, the one with the most Souls first, then the most light in its heart, then the most things there. */
export function placesOf(spots: readonly Spot[], souls: readonly { x: number; z: number }[] = []): Place[] {
  const cells = byCell(spots, spots.map((_, i) => i), PLACE_GAP), people = byCell(souls, souls.map((_, i) => i), PLACE_GAP), seen = new Set<string>(), out: Place[] = [];
  for (const first of [...cells.keys()].sort()) {
    if (seen.has(first)) continue;
    const mine = [first], things: number[] = [], near = new Set<string>(); seen.add(first);
    for (let i = 0; i < mine.length; i++) { things.push(...cells.get(mine[i])!); for (const k of round(mine[i])) { near.add(k); if (cells.has(k) && !seen.has(k)) { seen.add(k); mine.push(k); } } }
    const box = heartOf(spots, things); if (!box) continue;
    const heart = things.filter(i => spots[i].x >= box[0] && spots[i].x <= box[2] && spots[i].z >= box[1] && spots[i].z <= box[3]);
    if (heart.length < PLACE_LEAST) continue;
    out.push({ cell: key((box[0] + box[2]) / 2, (box[1] + box[3]) / 2, PLACE_GAP), things, box, full: heart.length, lit: heart.filter(i => spots[i].lit).length, souls: [...near].reduce((a, k) => a + (people.get(k)?.length ?? 0), 0) });
  }
  return out.sort((a, b) => b.souls - a.souls || b.lit - a.lit || b.full - a.full || a.cell.localeCompare(b.cell));
}

/** Whether nothing stands within `reach` m of a point. */
export const bareAt = (spots: readonly { x: number; z: number }[], x: number, z: number, reach: number): boolean => !spots.some(s => Math.hypot(s.x - x, s.z - z) <= reach);

/** Ground with nothing standing this near (m) to the middle of a picture is bare. */
export const BARE = 40;
/** The box a picture of the whole world frames: `all`, what was built, in a world with one settlement whose middle holds
 *  something; else the heart of the first of its places. */
export function placeBox(all: Box, spots: readonly Spot[], margin = 10): Box {
  const places = placesOf(spots), one = places.length < 2;
  if (!places.length || one && !bareAt(spots, (all[0] + all[2]) / 2, (all[1] + all[3]) / 2, BARE)) return all;
  const b = places[0].box;
  return [b[0] - margin, b[1] - margin, b[2] + margin, b[3] + margin];
}
