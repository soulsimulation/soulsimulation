#!/usr/bin/env node
// Which kinds a Soul cannot find by a second name, by world, the most things first (docs/soul-actions/words.md).
//
//   node tools/entry/names.mjs            (every world of WORLDS, then the kinds of the library no world places)
//
// A kind goes by the entry its world's map names (content/worlds/<world>/map.json), else by its own name as the import
// writes it (`core-old-car@1` is `eden:old_car`). It lacks an `entry` when content/kinds has none of that name, and a
// `second name` when its card's synonyms hold no word its own name does not already hold.
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { isMain } from '../lib/is-main.mjs';

const ROOT = fileURLToPath(new URL('../../', import.meta.url));
export const WORLDS = { eden: ['eden-2026', 'eden'], mars: ['mars-two', 'mars'], 'bombay-beach': ['mars-bombay-beach', 'mars'] };
/** A body is found by its own name, never as a kind of thing. */
const NOT_THINGS = new Set(['eden:humanoid']);

const words = (s) => String(s).toLowerCase().split(/[^a-z0-9]+/).filter(Boolean);
/** The names of `e` that say something its kind's name does not. */
export function secondNames(e) {
  const own = new Set(words(e.kind.replace(/^.*:/, '')).flatMap((w) => [w, w.replace(/s$/, '')]));
  return (e.card?.synonyms ?? []).map((k) => e.text?.[k] ?? k).filter((s) => words(s).some((w) => !own.has(w) && !own.has(w.replace(/s$/, ''))));
}
export const kindOf = (def) => `eden:${def.replace(/@.*/, '').replace(/^(core|eden)[-/]/, '').replace(/-/g, '_')}`;

/** → `[{kind, things, lacks: 'entry' | 'second name'}]` of a template's batches, the most things first. */
export function lacking(batches, rows, entries) {
  const named = new Map(rows.filter((r) => r.entry).map((r) => [r.def.replace(/@.*/, '').replace('/', '-'), r.entry])), count = new Map(), placed = new Map();
  // A name placed again stands for the one before it (Mars's buildings, each removed and placed anew).
  for (const [i, o] of batches.flatMap((b) => b.ops ?? []).entries()) if (o.op === 'place' && typeof o.def === 'string') placed.set(o.name ? `${o.in?.parent ?? 'world'}/${o.name}` : i, o);
  for (const o of placed.values()) {
    const kind = named.get(o.def.replace(/@.*/, '').replace('/', '-')) ?? kindOf(o.def);
    count.set(kind, (count.get(kind) ?? 0) + 1);
  }
  return [...count].filter(([k]) => !NOT_THINGS.has(k)).map(([kind, things]) => ({ kind, things, lacks: !entries.has(kind) ? 'entry' : secondNames(entries.get(kind)).length ? null : 'second name' }))
    .filter((r) => r.lacks).sort((a, b) => b.things - a.things || (a.kind < b.kind ? -1 : 1));
}
export function report(entries = library()) {
  const read = (f) => JSON.parse(readFileSync(join(ROOT, f), 'utf8'));
  const worlds = Object.fromEntries(Object.entries(WORLDS).map(([w, [t, m]]) => [w, lacking(read(`worlds/templates/${t}.json`).batches, read(`content/worlds/${m}/map.json`).rows, entries)]));
  // the rack building's parts and plans (`mars:`) are held byte for byte by its plans and tests: they get words with their next revision
  return { worlds, library: [...entries.values()].filter((e) => !NOT_THINGS.has(e.kind) && !e.kind.startsWith('mars:') && !secondNames(e).length).map((e) => e.kind).sort() };
}
export function library(dir = join(ROOT, 'content/kinds')) {
  return new Map(readdirSync(dir, { recursive: true }).filter((f) => f.endsWith('.json')).map((f) => JSON.parse(readFileSync(join(dir, f), 'utf8'))).filter((e) => e.format === 'souls-entry/1').map((e) => [e.kind, e]));
}

if (isMain(import.meta.url)) {
  const r = report();
  for (const [w, rows] of Object.entries(r.worlds)) console.log(`${w}: ${rows.length} kinds, ${rows.reduce((n, x) => n + x.things, 0)} things\n${rows.map((x) => `  ${x.things} ${x.kind} (no ${x.lacks})`).join('\n')}`);
  console.log(`library: ${r.library.length} kinds without a second name${r.library.map((k) => `\n  ${k}`).join('')}`);
}
