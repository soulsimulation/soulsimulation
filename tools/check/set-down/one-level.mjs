#!/usr/bin/env node
// Writes the drawn top into the entries of furniture that has one level (#9806). An entry with no `geometry.solids_mm`
// is one box of its `bounds_mm`, as high as the highest thing drawn on it: a cup set on a desk stood at the height of its
// lamp. Here the entry gets one box of its own: the same sides, and the top where the mesh has it.
//
// It takes only what needs no judgement, and says why it leaves a kind out (`leftOut`, `oneLevel`, `unboxed`).
//
//   node tools/check/set-down/one-level.mjs                        every kind it could write, and the height
//   node tools/check/set-down/one-level.mjs --write eden:desk,…    writes these; one it leaves out is refused with why
import {mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {isMain} from '../../lib/is-main.mjs';
import {OFF, drawnEntries, entries, factsOf, heights, offAt, templates, worst} from './heights.mjs';

const root = resolve(fileURLToPath(new URL('../../..', import.meta.url)));
/** Lower than this a body walks over a box (`BODY_LOW`, v2/crates/sim/src/ground/mod.rs), mm. */
const BODY_LOW = 220;
/** How much of the plan has to be drawn, and how much of that at one level. */
const MOST = 0.9;
const GRID = 30;

/** Why an entry is not for this script, by what it says; null when it is. */
export function leftOut(e) {
  const g = e.geometry ?? {};
  if (!g.bounds_mm) return 'it has no size';
  if (e.owner !== 'thing' || Math.max(...g.bounds_mm) > 5000) return 'it is no furniture: a place, or over 5 m';
  if (g.solids_mm) return 'it has boxes of its own';
  if (g.floors || g.stairs || g.ladders || g.parts) return 'it is walked on, or has moving parts';
  if (Object.values(e.slots ?? {}).some(s => s.admits === 'body')) return 'a body sits or lies on it';
  // A load with boxes of its own is no plain box at rest any more (v2/crates/sim/src/activity/carry/released.rs).
  if (Object.values(e.points ?? {}).filter(p => p.role === 'grip').length > 1) return 'a crew carries it';
  return null;
}

/** The one level `drawn` has, as the box to write: `{row, y, share}`; or `{no}`, why there is none. */
export function oneLevel(drawn, [w, h, d]) {
  const tops = [], above = h + 1000;
  for (let i = 0; i < GRID; i++) for (let j = 0; j < GRID; j++) {
    const off = offAt(drawn, [w * ((i + 0.5) / GRID - 0.5), above, d * ((j + 0.5) / GRID - 0.5)]);
    if (off !== null) tops.push(above - off);
  }
  if (tops.length < MOST * GRID ** 2) return {no: `only ${Math.round(100 * tops.length / GRID ** 2)}% of its plan is drawn`};
  const count = y => tops.filter(t => t === y).length, y = tops.reduce((a, b) => count(b) > count(a) ? b : a);
  const share = tops.filter(t => Math.abs(t - y) <= OFF).length / tops.length;
  if (share < MOST) return {no: `several levels: ${Math.round(100 * share)}% at ${y} mm`};
  if (y < BODY_LOW) return {no: `its top, ${y} mm, is low enough to walk over`};
  if (h - y <= OFF) return {no: `its box already ends within ${OFF} mm of its top`};
  const row = [0, 0, Math.floor(w / 2), Math.floor(d / 2), 0, 0, y], off = worst(heights(drawn, {solids: [row], places: []}));
  if (off && Math.abs(off.off) > OFF) return {no: `${off.off} mm off at its middle or a corner`};
  return {row, y, share};
}

/** The kinds that stand in a template with no boxes stored, and in which: a world gives such a thing its entry's boxes,
 *  once the entry has some, at its next start (`Engine::resting`), and nobody looks who stands there. */
async function unboxed(dir) {
  const out = new Map();
  for (const {name, facts} of await Promise.all(templates().map(async name => ({name, facts: await factsOf(name, dir)})))) {
    // a kind's name as the entries have it (`kind_name`, v2/crates/import-eden/src/lib.rs)
    const kind = new Map(facts.kinds.map(k => [k.ref, k.name.replace(/^core:/, 'eden:').replace(/^eden:eden_(?=.)/, 'eden:')]));
    for (const t of facts.things) if (!t.solids) out.set(kind.get(t.ref), name);
  }
  return out;
}

/** The entry's text with `row` as its one box, after its size and set as its size is. */
export function written(text, row) {
  const out = text.replace(/"bounds_mm":\s*\[[^\]]*\]/, size => {
    const pad = /\n( *)"bounds_mm"/.exec(text)?.[1];
    if (pad === undefined) return `${size}, "solids_mm": [[${row.join(', ')}]]`;
    if (!size.includes('\n')) return `${size},\n${pad}"solids_mm": [[${row.join(', ')}]]`;
    const step = pad.length / 2, lines = JSON.stringify([row], null, step).split('\n');
    return `${size},\n${pad}"solids_mm": ${lines.join(`\n${pad}`)}`;
  });
  if (JSON.stringify(JSON.parse(out).geometry?.solids_mm) !== JSON.stringify([row])) throw Error('its size is not written where it is looked for');
  return out;
}

async function main() {
  const at = process.argv.indexOf('--write'), want = at < 0 ? null : process.argv[at + 1].split(',');
  const dir = mkdtempSync(join(tmpdir(), 'one-level-'));
  try {
    const all = entries(), files = new Map(readdirSync(resolve(root, 'content/kinds'), {recursive: true}).filter(f => f.endsWith('.json')).map(f => { const p = resolve(root, 'content/kinds', f); return [JSON.parse(readFileSync(p, 'utf8')).kind, p]; }));
    const no = new Map([...all].map(([k, e]) => [k, leftOut(e)]).filter(([, why]) => why)), can = new Map();
    const [{drawn, left}, bare] = await Promise.all([drawnEntries(all, e => !no.has(e.kind), dir), unboxed(dir)]);
    for (const [k, why] of Object.entries(left)) no.set(k, why);
    for (const [k, d] of drawn) {
      const r = bare.has(k) ? {no: `one stands with no boxes in ${bare.get(k)}`} : oneLevel(d, all.get(k).geometry.bounds_mm);
      if (r.no) no.set(k, r.no); else can.set(k, r);
    }
    const bad = (want ?? []).filter(k => !can.has(k));
    if (bad.length) { for (const k of bad) console.error(`${k}: ${all.has(k) ? no.get(k) : 'no such kind'}`); process.exitCode = 1; return; }
    for (const [k, r] of can) {
      if (want && !want.includes(k)) continue;
      if (want) writeFileSync(files.get(k), written(readFileSync(files.get(k), 'utf8'), r.row));
      console.log(`${k}: ${all.get(k).geometry.bounds_mm[1]} -> ${r.y} mm (${Math.round(100 * r.share)}% of it at that level)${want ? ', written' : ''}`);
    }
  } finally { rmSync(dir, {recursive: true, force: true}); }
}
if (isMain(import.meta.url)) await main();
