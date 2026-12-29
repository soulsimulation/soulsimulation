// #11696: whether a page draws an entry's own shapes, by the page's own rules: the drawing kit's (packages/generators/src/kit.ts)
// and its list (packages/form-rules/shapes.json, which the Soul client carries). A page draws a kind whole or not at all: one shape
// the kit refuses, and the thing stands there as a plain box of its size. Such a kind passed until now.
import {readFileSync} from 'node:fs';
import {kitArgs} from '../../packages/generators/src/kit.ts';
import {shapeInMetres} from './look.mjs';

const PAGE = JSON.parse(readFileSync(new URL('../../packages/form-rules/shapes.json', import.meta.url), 'utf8'));
const isObj = v => v !== null && typeof v === 'object' && !Array.isArray(v), has = v => (Array.isArray(v) ? v.length > 0 : v !== undefined);
/** The library's namespaces are drawn by the kit's contract 1, and so is a record that asks for it (`v: 1`); every other kind by
 *  contract 2 (apps/web/src/v2-engine/creator-kinds.ts `LIBRARY`, full-kit.ts `drawnFull`). */
const LIBRARY = new Set(['eden', 'mars']);
/** What contract 2 refuses and the page leaves out by itself: the shape is the same without it (full-kit.ts `IDLE`). */
const IDLE = /has no effect on|needs an animation role|conflicts with another pivot|is not a kit field|would be clamped/;
/** A field that says a shape's form, on a shape that does not read it: drawn otherwise than written. A number a shape has no use
 *  for (a box's `r`) changes nothing and is left. */
const INSTEAD = {
  arc: 'part of a round is a cyl, cone, sphere, ring, torus, lathe or arch with arc', holes: 'an extrude has holes: its polygon is the outline',
  top: 'a loft has a top: polygon below, top above, h between', profile: 'a lathe or a sweep has a profile', polygon: 'an extrude or a loft has a polygon',
  path: 'a sweep has a path', from: 'give at, h and the turns, or a sweep with a path', to: 'give at, h and the turns, or a sweep with a path',
};
const named = kind => `${/^[aeiou]/.test(kind) ? 'an' : 'a'} ${kind}`;
/** Why a field is not for this shape, and what to write. The kit's own pointed arch is an arch with a polygon, so a page draws one;
 *  the list a creator writes by has none. */
const unread = (kind, k) => kind === 'arch' && k === 'polygon' ? ['an arch has its size, not a polygon, in the list of shapes', 'write an extrude with that outline']
  : [`a page draws ${named(kind)} without its ${k}`, INSTEAD[k] ?? `${named(kind)} reads ${PAGE.kinds[kind].join(', ')}`];
/** What only contract 2 draws: contract 1 refuses the first two, and leaves the others out without a word. */
const newer = s => s.kind === 'loft' || has(s.holes) || (s.kind === 'sweep' && has(s.profile)) || (has(s.arc) && !['ring', 'torus'].includes(s.kind)) || has(s.faces) || (s.pattern ?? 'none') !== 'none';

/** The findings of `looks.shape` and of `geometry.parts` (when it is a list of shapes): `{path, reason, fix}`. */
export function shapeFindings(entry) {
  const out = [], add = (path, reason, fix) => { if (!out.some(o => o.path === path && o.reason === reason)) out.push({path, reason, fix}); }, library = LIBRARY.has(String(entry.kind).split(':')[0]);
  for (const [where, list, own] of [['looks.shape.shapes', entry.looks?.shape?.shapes, entry.looks?.shape], ['geometry.parts', entry.geometry?.parts, entry.geometry]]) {
    if (!Array.isArray(list) || !list.length) continue;
    const before = out.length, part = where === 'geometry.parts', v = library || own.v === 1 ? 1 : 2;
    const shapes = list.map((s, i) => {
      const at = `${where}.${i}`;
      if (!isObj(s)) return void add(at, 'not a shape', 'write {"kind", "at", ...}');
      if (!PAGE.kinds[s.kind]) return void add(`${at}.kind`, `a page draws no "${s.kind}"`, `use one of ${Object.keys(PAGE.kinds).join(', ')}`);
      const line = part && s.from && s.to; // a part from one point to another is turned along them by the page
      for (const k of Object.keys(s)) if (k !== 'kind' && !(line && (k === 'from' || k === 'to')) && (!PAGE.fields[k] || (INSTEAD[k] && !PAGE.kinds[s.kind].includes(k)))) add(`${at}.${k}`, ...unread(s.kind, k));
      if (v === 1 && newer(s)) add(at, `${library ? 'the library\'s kinds are' : 'a kind with v: 1 is'} drawn the older way, which has no lofts, holes, swept outlines, parts of a round, faces or patterns`, library ? 'use shapes without them, or a kind of another namespace' : 'leave v out');
      // a role is asked about where roles are (check.mjs)
      const {role: _r, pivot: _p, from: _f, to: _t, ...rest} = s;
      return line ? {at: [0, 0, 0], ...rest} : rest;
    });
    if (out.length > before) continue;
    // the kit's own rules, over the whole kind: outlines that cross, 40 sides, how many shapes and triangles
    const args = shapeInMetres({...(own.round !== undefined && !part ? {round: own.round} : {}), shapes});
    const [wrong, older] = [v, 1].map(c => { const r = kitArgs.safeParse({v: c, shapes: args.shapes, ...(args.round !== undefined ? {round: args.round} : {})}); return r.success ? [] : r.error.issues.filter(e => !(c === 2 && IDLE.test(e.message))); });
    // what contract 2 refuses is drawn the older way, when that has all of it
    if (wrong.length && (older.length || shapes.some(newer))) for (const e of wrong) add([where, ...e.path.slice(1)].join('.'), e.message.split('; fix: ')[0], e.message.split('; fix: ')[1] ?? 'mend it, or the whole kind is drawn as a plain box of its size');
  }
  return out;
}
