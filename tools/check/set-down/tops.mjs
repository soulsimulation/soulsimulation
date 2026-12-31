#!/usr/bin/env node
// The tops things are set down on, measured from what is drawn (#10175): an entry's `geometry.tops`, `{top_mm, size_mm:
// [x, z], at_mm: [x, z]}` in whole mm of the thing's own frame (docs/soul-actions/entry-format.md, section 7).
//
// A top is a rectangle, square to the thing, all of which is drawn at one height with room for a cup over it. What
// stands on the thing (a lamp, a board on its back edge) is left out of it; of a round top it is a square. The entry as it
// is drawn alone and every def of its own kind are measured, in every template; a def that only borrows the entry has
// another shape, and its boxes. Where they differ, the entry's top is what all of them have, and where their heights
// differ it states none.
//
//   node tools/check/set-down/tops.mjs            every kind that says it has a top: what is measured, and what its entry says
//   node tools/check/set-down/tops.mjs <kind>...  the same for these, `eden:<name>`, each def apart
import {mkdtempSync, rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {isMain} from '../../lib/is-main.mjs';
import {drawnTops, entries} from './heights.mjs';

/** The grid a top is measured on, mm; how far off its height a point may be drawn; the room it has over it. */
const CELL = 10, FLAT = 6, ROOM = 150;
/** How far a top is kept in from the last point drawn, mm: half a cell, so none of it hangs over. */
const EDGE = CELL / 2;
/** The least top there is, mm each way: a cup with a little room (`setdown::tests::sized`, a mug is 130 by 90). */
export const LEAST = 140;

const area = ([x0, z0, x1, z1]) => (x1 - x0) * (z1 - z0);

/** For each point of the grid, what is drawn there: `[height, faces up, on both sides]`, lowest first. */
function columns(drawn) {
  const cols = new Map();
  for (const [up, both, a, b, c] of drawn) {
    const d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
    const lo = k => Math.ceil(Math.min(a[k], b[k], c[k]) / CELL - 0.5), hi = k => Math.floor(Math.max(a[k], b[k], c[k]) / CELL - 0.5);
    for (let i = lo(0); i <= hi(0); i++) for (let j = lo(2); j <= hi(2); j++) {
      const px = (i + 0.5) * CELL + 0.13, pz = (j + 0.5) * CELL + 0.17;
      const u = ((b[2] - c[2]) * (px - c[0]) + (c[0] - b[0]) * (pz - c[2])) / d, v = ((c[2] - a[2]) * (px - c[0]) + (a[0] - c[0]) * (pz - c[2])) / d;
      if (u < -1e-6 || v < -1e-6 || u + v > 1 + 1e-6) continue;
      const key = `${i},${j}`;
      if (!cols.has(key)) cols.set(key, []);
      cols.get(key).push([u * a[1] + v * b[1] + (1 - u - v) * c[1], up || both, both]);
    }
  }
  for (const hits of cols.values()) hits.sort((p, q) => p[0] - q[0]);
  return cols;
}
/** Whether nothing stands on `level` in a column: what comes next above is far enough up, and is not the top of a block
 *  that is entered from below (its own underside lies on `level`). */
function clear(hits, level) {
  const next = hits.find(([h]) => h > level + FLAT);
  return !next || (next[0] >= level + ROOM && !(next[1] && !next[2]));
}

/** The largest rectangle of the cells `open` ("i,j"), in cells `[i0, j0, i1, j1]`, its far sides past the last cell. */
export function largest(open) {
  const at = [...open].map(k => k.split(',').map(Number));
  if (!at.length) return null;
  const [is, js] = [0, 1].map(k => at.map(p => p[k])), i0 = Math.min(...is), i1 = Math.max(...is), j0 = Math.min(...js), j1 = Math.max(...js), high = new Array(i1 - i0 + 2).fill(0);
  let best = null;
  for (let j = j0; j <= j1; j++) {
    const stack = [];
    for (let i = i0; i <= i1 + 1; i++) {
      high[i - i0] = i <= i1 && open.has(`${i},${j}`) ? high[i - i0] + 1 : 0;
      let from = i;
      while (stack.length && stack.at(-1)[1] >= high[i - i0]) {
        const [s, h] = stack.pop(), r = [s, j + 1 - h, i, j + 1];
        if (h && (!best || area(r) > area(best))) best = r;
        from = s;
      }
      stack.push([from, high[i - i0]]);
    }
  }
  return best;
}

/** The largest top drawn at about `y` mm (within `slack`), `[x0, z0, x1, z1]` and its height; null with none for a cup. */
export function topAt(drawn, y, slack = 60) {
  const cols = columns(drawn), levels = new Map();
  for (const hits of cols.values()) for (const [h, up] of hits) if (up && Math.abs(h - y) <= slack) levels.set(Math.round(h), (levels.get(Math.round(h)) ?? 0) + 1);
  let best = null;
  for (const [level] of [...levels].sort((p, q) => q[1] - p[1]).slice(0, 8)) {
    const open = new Set();
    for (const [key, hits] of cols) if (hits.some(([h, up]) => up && Math.abs(h - level) <= FLAT) && clear(hits, level)) open.add(key);
    const r = largest(open)?.map(n => n * CELL);
    if (r) { r[0] += EDGE; r[1] += EDGE; r[2] -= EDGE; r[3] -= EDGE; }
    if (r && r[2] - r[0] >= LEAST && r[3] - r[1] >= LEAST && (!best || area(r) > area(best.rect) * 1.02)) best = {top: level, rect: r};
  }
  return best;
}

/** What every one of `tops` has: their common rectangle at their common height, or null where there is none. */
export function common(tops) {
  if (!tops.length || tops.some(t => !t)) return null;
  const hs = tops.map(t => t.top), r = [0, 1, 2, 3].map(k => (k < 2 ? Math.max : Math.min)(...tops.map(t => t.rect[k])));
  return Math.max(...hs) - Math.min(...hs) > FLAT || r[2] - r[0] < LEAST || r[3] - r[1] < LEAST ? null : {top: Math.min(...hs), rect: r};
}

/** As an entry says it. */
export const row = ({top, rect: [x0, z0, x1, z1]}) => ({top_mm: top, size_mm: [x1 - x0, z1 - z0], ...(x0 + x1 || z0 + z1 ? {at_mm: [(x0 + x1) / 2, (z0 + z1) / 2]} : {})});

/** For each entry that says it has a top, `[{ref, y, top}]`: each def of it, the heights looked near, what is there. */
export async function measureTops() {
  const dir = mkdtempSync(join(tmpdir(), 'set-down-tops-')), of = new Map();
  try {
    for (const {kind, ref, ys, drawn} of await drawnTops(dir)) of.set(kind, [...of.get(kind) ?? [], {ref, y: ys.join(' or '), top: ys.reduce((top, y) => top ?? topAt(drawn, y), null)}]);
    return of;
  } finally { rmSync(dir, {recursive: true, force: true}); }
}

if (isMain(import.meta.url)) {
  const only = process.argv.slice(2), all = entries(), of = await measureTops();
  for (const [kind, defs] of [...of].sort()) {
    if (only.length && !only.includes(kind)) continue;
    const c = common(defs.map(d => d.top));
    console.log(`${kind}  ${c ? JSON.stringify(row(c)) : '-'}  says ${JSON.stringify(all.get(kind)?.geometry?.tops ?? null)}`);
    for (const d of defs) console.log(`    ${d.ref} near ${d.y}: ${d.top ? JSON.stringify(row(d.top)) : 'none'}`);
  }
}
