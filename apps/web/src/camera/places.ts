// #10979: where a world's settlements are. What was built is told apart into places by the open ground between them, and
// a picture of the world (the one the page opens on, Broadcast's overviews) shows the heart of one of them, never the
// middle of them all, which in a world with two settlements is bare ground. A world with one settlement is no list of
// places: whoever asks keeps the framing it had. Plain numbers in and out, no import but light-on.ts's one line: the page's first part carries it.
import { lightOn } from '../gen-mesh/light-on.ts';

/** Something that stands: its middle on the ground, whether it gives light. */
export type Spot = { x: number; z: number; lit?: boolean };
export type Box = [number, number, number, number];
/** One settlement: its things, the box a picture of it frames ([x0, z0, x1, z1]: all of it, or in a wide one its heart, the
 *  part where most stands; `full` things and `lit` lights in the heart) and `cell`, the PLACE_GAP cell of the heart's
 *  middle, a name that stays while what happens there changes. `near`: the cells of it and round it. */
export type Settlement = { cell: string; things: number[]; full: number; lit: number; box: Box; near: ReadonlySet<number> };
export type Place = Settlement & { souls: number };

/** A thing with this many others within TOGETHER m is part of a settlement; one with fewer joins nothing (a pole every
 *  50 m along a road, a lone hut). A close fence or a wall between two settlements still makes one of them. */
const OTHERS = 2, TOGETHER = 45;
/** Things in cells of this size (m) that touch, corners too, are one place: open ground wider than two cells always parts
 *  two places, narrower than one never does. */
export const PLACE_GAP = 60;
/** Fewer things than this are no place, nor is a wide strip with fewer in its heart (a stop on a road, the lamps along it). */
export const PLACE_LEAST = 6;
/** The side of the cells the heart is looked for in (m): it is the three by three of them that holds most. */
export const HEART_CELL = 20;
/** What a light counts for over another thing, looking for the heart. */
const LIGHT = 1;
/** A settlement no wider than this (m) is shown whole: its heart alone would be a corner of a village round a green. */
export const WHOLE = 160;

// (a cell as one number: a world's cells are looked up often, and a text for each costs ten times as much)
const ROW = 65_536, MID = 32_768, ROUND = [-ROW - 1, -ROW, -ROW + 1, -1, 0, 1, ROW - 1, ROW, ROW + 1];
export const cellOf = (x: number, z: number, size: number) => (Math.floor(x / size) + MID) * ROW + Math.floor(z / size) + MID;
function byCell(spots: readonly { x: number; z: number }[], size: number, which?: readonly number[]): Map<number, number[]> {
  const out = new Map<number, number[]>(), n = which?.length ?? spots.length;
  for (let j = 0; j < n; j++) { const i = which ? which[j] : j, s = spots[i]; if (!Number.isFinite(s.x) || !Number.isFinite(s.z)) continue; const k = cellOf(s.x, s.z, size), l = out.get(k); if (l) l.push(i); else out.set(k, [i]); }
  return out;
}
function boxOf(spots: readonly Spot[], which: readonly number[]): Box {
  const box: Box = [Infinity, Infinity, -Infinity, -Infinity];
  for (const i of which) { const s = spots[i]; box[0] = Math.min(box[0], s.x); box[1] = Math.min(box[1], s.z); box[2] = Math.max(box[2], s.x); box[3] = Math.max(box[3], s.z); }
  return box;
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
    if (high - low >= STANDS) { const { x, z } = m.worldPose(e); out.push({ x, z, lit: lightOn(e.state) && ('light' in d.components || 'lights' in d.components) }); }
  } catch { /* no footprint to work out: it doesn't count */ }
  return out;
}

/** The things of `which` in their heart: the fullest HEART_CELL three by three. */
function heartOf(spots: readonly Spot[], which: readonly number[]): number[] {
  const cells = byCell(spots, HEART_CELL, which), w = new Map<number, number>();
  for (const [k, l] of cells) w.set(k, l.reduce((a, i) => a + (spots[i].lit ? 1 + LIGHT : 1), 0));
  let best = 0, most = 0;
  for (const k of [...cells.keys()].sort((a, b) => a - b)) { const n = ROUND.reduce((a, d) => a + (w.get(k + d) ?? 0), 0); if (n > most) { most = n; best = k; } }
  return ROUND.flatMap(d => cells.get(best + d) ?? []);
}

/** The things that stand with others (OTHERS). */
function together(spots: readonly Spot[]): number[] {
  const cells = byCell(spots, TOGETHER), out: number[] = [];
  for (const [k, l] of cells) {
    const about = ROUND.map(d => cells.get(k + d)).filter(a => a !== undefined);
    for (const i of l) {
      let n = -1; // (itself)
      search: for (const a of about) for (const o of a) if ((spots[o].x - spots[i].x) ** 2 + (spots[o].z - spots[i].z) ** 2 <= TOGETHER * TOGETHER && ++n >= OTHERS) break search;
      if (n >= OTHERS) out.push(i);
    }
  }
  return out;
}

/** The world's settlements, of `least` things or more: what depends on what is built alone, worked out once for each state of it (broadcast-views.ts). */
export function settle(spots: readonly Spot[], least = PLACE_LEAST): Settlement[] {
  const cells = byCell(spots, PLACE_GAP, together(spots)), seen = new Set<number>(), out: Settlement[] = [];
  for (const first of cells.keys()) {
    if (seen.has(first)) continue;
    const mine = [first], things: number[] = [], near = new Set<number>(); seen.add(first);
    for (let i = 0; i < mine.length; i++) { for (const t of cells.get(mine[i])!) things.push(t); for (const d of ROUND) { const k = mine[i] + d; near.add(k); if (cells.has(k) && !seen.has(k)) { seen.add(k); mine.push(k); } } }
    const heart = heartOf(spots, things), box = boxOf(spots, heart), all = boxOf(spots, things), whole = Math.max(all[2] - all[0], all[3] - all[1]) <= WHOLE;
    if ((whole ? things : heart).length < least) continue;
    const x = (box[0] + box[2]) / 2, z = (box[1] + box[3]) / 2;
    out.push({ cell: `${Math.floor(x / PLACE_GAP)},${Math.floor(z / PLACE_GAP)}`, things, near, full: heart.length, lit: heart.filter(i => spots[i].lit).length, box: whole ? all : box });
  }
  return out;
}

/** The settlements with the Souls in and about each: the one with the most Souls first, then the most light in its heart,
 *  then the most things there. */
export function peopled(places: readonly Settlement[], souls: readonly { x: number; z: number }[]): Place[] {
  const people = byCell(souls, PLACE_GAP);
  return places.map(p => { let n = 0; for (const [k, l] of people) if (p.near.has(k)) n += l.length; return { ...p, souls: n }; })
    .sort((a, b) => b.souls - a.souls || b.lit - a.lit || b.full - a.full || a.cell.localeCompare(b.cell));
}
export const placesOf = (spots: readonly Spot[], souls: readonly { x: number; z: number }[] = []): Place[] => peopled(settle(spots), souls);

/** Whether nothing stands within `reach` m of a point. */
export const bareAt = (spots: readonly { x: number; z: number }[], x: number, z: number, reach: number): boolean => !spots.some(s => (s.x - x) ** 2 + (s.z - z) ** 2 <= reach * reach);

/** Ground with nothing standing this near (m) to the middle of a picture is bare. */
export const BARE = 40;
/** Whether most of a box is open ground: fewer than half of its PLACE_GAP cells hold something or touch one that does. */
function mostlyOpen(all: Box, spots: readonly Spot[]): boolean {
  const x0 = Math.floor(all[0] / PLACE_GAP), z0 = Math.floor(all[1] / PLACE_GAP), x1 = Math.floor(all[2] / PLACE_GAP), z1 = Math.floor(all[3] / PLACE_GAP), held = new Set<number>();
  for (const k of byCell(spots, PLACE_GAP).keys()) for (const d of ROUND) { const x = Math.floor((k + d) / ROW) - MID, z = (k + d) % ROW - MID; if (x >= x0 && x <= x1 && z >= z0 && z <= z1) held.add(k + d); }
  return held.size < (x1 - x0 + 1) * (z1 - z0 + 1) / 2;
}
/** The box a picture of the whole world frames: `all`, what was built, in a world with one settlement; the first of its
 *  places in a world with several, or where one stands so far from a stray thing that most of `all`, and its middle, is
 *  open ground. */
export function placeBox(all: Box, spots: readonly Spot[], margin = 10, places: readonly Settlement[] = placesOf(spots)): Box {
  if (!places.length || places.length < 2 && !(bareAt(spots, (all[0] + all[2]) / 2, (all[1] + all[3]) / 2, BARE) && mostlyOpen(all, spots))) return all;
  const b = places[0].box;
  return [b[0] - margin, b[1] - margin, b[2] + margin, b[3] + margin];
}
