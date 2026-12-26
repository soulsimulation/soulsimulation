// #11071: a library drawing whose parts are its kind entry's own. The page draws a thing of the library by the def of this
// kit, not by its entry (stream-scene.ts `placedDef`), so a mend in content/kinds alone is never seen. build.mjs puts
// these parts in place of the family's own; the family's def keeps its size, places, solids, params and state.
import { readFileSync } from 'node:fs';
import { kitPhysics } from '../../../../generators/src/index.ts';
import { shapeInMetres } from '../../../../../tools/entry/look.mjs';

/** The def and its kind's file. `not`: tints of parts only the entry's state shows (a spill, shavings), which the def has no
 *  state for. A part keeps a role only where the def has that role: the page moves and lights parts by it. */
const WHOLE = {
  'core-balloon': ['rides/balloon'], 'core-bike-rack': ['vehicles/bike_rack'], 'core-bunk': ['rest/bunk'],
  'core-car-lift': ['vehicles/car_lift'], 'core-carousel': ['rides/carousel'], 'core-firewood': ['garden/firewood'],
  'core-floor-lamp': ['lights/floor_lamp', 'knob'], 'core-lamp-post': ['street/lamp_post'],
  'core-motorboat': ['vehicles/motorboat'], 'core-parasol-table': ['furniture/parasol_table', 'spill'], 'core-pew': ['seating/pew'],
  'core-sailboat': ['vehicles/sailboat'],
  'core-see-saw': ['play/see_saw'], 'core-slide': ['play/slide'],
  'core-wheelbarrow': ['garden/wheelbarrow'], 'core-wind-chime': ['music/wind_chime'],
  'core-workbench': ['furniture/workbench', 'shavings'],
};

/** Defs that differ from their entry on purpose (a striped awning, a lit screen): only these parts are the entry's. `at`: the
 *  def's part that takes the entry's part of the same number, in the def's own tint; `add`: the entry's parts it lacks. */
const PARTS = {
  'core-market-stall': { file: 'furniture/market_stall', at: [5] },
  'core-narrowboat': { file: 'vehicles/narrowboat', add: [22] },
  'core-office-desk': { file: 'furniture/office_desk', at: [8] },
  'core-open-bus': { file: 'vehicles/open_bus', add: [29] },
  'core-open-car': { file: 'vehicles/open_car', add: [33, 34] },
  'core-string-lights': { file: 'lights/string_lights', at: [2, 3, 4, 5, 6, 7, 8, 9] },
  'core-windmill': { file: 'places/windmill', add: [8, 10, 12, 14] }, // its own spars stay: the ground under it is levelled by its width
};

/** Leaner parts where the def would go over its limit of triangles (build.mjs, library.test.ts): thin legs, cords and hoops with
 *  fewer sides, thin sheets and posts with square edges. A part whose fields are the first object's gets the second's. */
const LEANER = {
  'core-bike-rack': [[{ kind: 'torus' }, { segments: 6 }], [{ kind: 'cyl' }, { segments: 4 }]],
  'core-firewood': [[{ tint: 'post', h: 0.65 }, { round: 0 }]],
  'core-floor-lamp': [[{ size: [0.4, 0.008, 0.008] }, { size: [0.37, 0.008, 0.008] }], [{ size: [0.008, 0.008, 0.4] }, { size: [0.008, 0.008, 0.37] }]], // inside the shade, not through it
  'core-parasol-table': [[{ tint: 'chair', kind: 'cyl' }, { segments: 3 }], [{ tint: 'chair', kind: 'extrude' }, { round: 0 }], [{ r: 0.02 }, { segments: 4 }], [{ r: 0.3 }, { segments: 6 }]],
  'core-wind-chime': [[{ r: 0.003 }, { segments: 3 }]],
};
const leaner = (name, s) => ({ ...s, ...LEANER[name]?.find(([is]) => Object.entries(is).every(([k, v]) => same(s[k], v)))?.[1] });

const shapeOf = (file) => shapeInMetres(JSON.parse(readFileSync(new URL(`../../../../../content/kinds/${file}.json`, import.meta.url), 'utf8')).looks.shape);

/** What a def blocks comes from its parts (kit.ts `kitPhysics`), and a mended drawing blocks what it blocked, to the millimetre.
 *  A part of the entry takes the place of the def's own (the same kind of part within 15 cm) when both block the same. When
 *  the entry's is longer, the def's stays and the entry's is drawn over it; a part the def lacks is drawn only.
 *  A decor thing blocks nothing (export.ts), so its parts are the entry's as they are. */
const blocks = (s) => JSON.stringify(kitPhysics({ shapes: [s] }).colliders.map((c) => [...c.c, ...c.half, c.y0, c.y1, c.yaw].map((v) => Math.round(v * 1000) + 0)));
const ends = (s) => { const c = kitPhysics({ shapes: [s] }).colliders; return [Math.min(...c.map((x) => x.y0)), Math.max(...c.map((x) => x.y1))]; };
const near = (a, b) => Math.hypot(...a.at.map((v, i) => v - b.at[i]));
/** The entry holds whole millimetres and thousandths of a degree: a part that is the def's own but for that rounding stays as
 *  the def wrote it, so nothing else that is worked out from it moves either (the windmill's levelled ground). */
const same = (a, b) => a === b || (typeof a === 'number' && typeof b === 'number' ? Math.abs(a - b) <= 0.0011
  : Array.isArray(a) && Array.isArray(b) && a.length === b.length && a.every((v, i) => same(v, b[i])));
const PLACE = ['kind', 'tint', 'when', 'at', 'size', 'r', 'h', 'r2', 'yaw', 'pitch', 'roll', 'scale', 'polygon', 'profile', 'path'];
/** dsl.mjs `resolveCbox` writes a flat box as an extruded rectangle, for its softer edge; the entry says a box. One part. */
function asBox(s) {
  const p = s.kind === 'extrude' && s.polygon.length === 4 && !s.yaw && !s.pitch && !s.roll ? s.polygon : null; if (!p) return s;
  const [hx, hz] = p[2]; if (!same(p, [[-hx, -hz], [hx, -hz], [hx, hz], [-hx, hz]])) return s;
  const { polygon: _p, h, ...rest } = s; return { ...rest, kind: 'box', at: [s.at[0], s.at[1] + h / 2, s.at[2]], size: [2 * hx, h, 2 * hz] };
}
function blocksTheSame(parts, was, decor) {
  return parts.flatMap((part) => {
    // an angle that is the def's own but for rounding is written as the def writes it
    const by = was.filter((o) => o.kind === part.kind && near(o, part) <= 0.15).sort((a, b) => near(a, part) - near(b, part))[0];
    const s = { ...part, ...Object.fromEntries(['yaw', 'pitch', 'roll'].filter((k) => by?.[k] !== undefined && same(by[k], part[k])).map((k) => [k, by[k]])) };
    const box = asBox(s), kept = was.find((o) => { const b = asBox(o); return PLACE.every((k) => same(b[k], box[k])); }); if (kept) return [kept];
    if (decor || blocks(s) === '[]') return [s];
    const own = was.filter((o) => o.kind === s.kind && near(o, s) <= 0.15 && blocks(o) !== '[]').sort((a, b) => near(a, s) - near(b, s))[0];
    if (own && blocks(own) === blocks(s)) return [s];
    if (own && ends(s).every((y, i) => Math.abs(y - ends(own)[i]) <= 0.025)) return [own]; // nobody sees 25 mm, and it touches
    return [...(own ? [own] : []), { ...s, collide: false }];
  });
}

/** build.mjs measures a def by this estimate too (dsl.mjs `kitDef` writes it the same way). */
function counted(def) {
  const parts = def.make.args.shapes.map((s) => JSON.stringify(s)), twice = parts.find((s, i) => parts.indexOf(s) !== i);
  if (twice) throw new Error(`${def.name}: a part is there twice, so another was lost: ${twice}`);
  return Object.defineProperty(def, '__tris', { value: kitPhysics(def.make.args).tris, enumerable: false });
}

/** `def` with its entry's parts, or as it is. */
export function asEntry(def) {
  const [file, ...not] = WHOLE[def.name] ?? [], some = PARTS[def.name], args = def.make.args;
  if (some) {
    const from = shapeOf(some.file).shapes, own = args.shapes.map((s, i) => (some.at?.includes(i) ? { ...from[i], tint: s.tint } : s));
    return counted({ ...def, make: { ...def.make, args: { ...args, shapes: blocksTheSame([...own, ...(some.add ?? []).map((i) => from[i])], args.shapes, def.layer === 'decor') } } });
  }
  if (!file) return def;
  const { shapes, palette = {} } = shapeOf(file), roles = new Set(args.shapes.map((s) => s.role));
  const parts = shapes.filter((s) => !not.includes(s.tint)).map((s) => { if (!s.role || roles.has(s.role)) return s; const { role: _r, pivot: _p, ...still } = s; return still; });
  const drawn = blocksTheSame(parts, args.shapes, def.layer === 'decor').map((s) => leaner(def.name, s)), colours = Object.fromEntries(parts.flatMap((s) => (s.tint && !def.palette[s.tint] ? [[s.tint, palette[s.tint]]] : [])));
  return counted({ ...def, make: { ...def.make, args: { ...args, shapes: drawn } }, palette: { ...def.palette, ...colours } });
}
