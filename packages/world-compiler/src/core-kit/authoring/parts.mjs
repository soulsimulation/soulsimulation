// #11005: things whose kind's entry shows, moves or sizes a part that the library's picture had not named, so the page
// could not draw it: a spill on a table, a book off the shelf, water in a trough. Each keeps its picture; its looks
// table, its fields and the parts the table names come from the entry when the library is built.
import { readFileSync } from 'node:fs';
import { KIT_ROLES, kitArgs, kitPhysics } from '../../../../generators/src/kit.ts';
import { fieldsOf, inMetres } from './dsl.mjs';

/** Library name (`-` for `_`) → the entry its parts come from. */
export const PARTS = {
  // tables and worktops: spills, cups, pages, fruit
  counter: 'furniture/counter', desk: 'furniture/desk', long_table: 'furniture/long_table', market_stall: 'furniture/market_stall', office_desk: 'furniture/office_desk',
  parasol_table: 'furniture/parasol_table', picnic_table: 'furniture/picnic_table', round_table: 'furniture/round_table', shop_counter: 'furniture/shop_counter', table: 'furniture/table', workbench: 'furniture/workbench',
  // books, seats and beds
  bookshelf: 'storage/bookshelf', chair: 'seating/chair', sofa: 'seating/sofa', bed: 'rest/bed',
  // water, garden and yard
  bathtub: 'washing/bathtub', drinking_fountain: 'washing/drinking_fountain', trough: 'washing/trough', washbasin: 'washing/washbasin', bird_table: ['garden/bird_table', 0.1], birdbath: 'garden/birdbath', firewood: 'garden/firewood', sandpit: 'floors/sandpit',
  // what turns, slides or opens over a time
  rug: 'floors/rug', armchair: 'seating/armchair', office_chair: 'seating/office_chair', pew: 'seating/pew',
  dresser: 'storage/dresser', sack: 'storage/sack', toolbox: 'storage/toolbox', wardrobe: 'storage/wardrobe',
  flagpole: 'signage/flagpole', car_lift: 'vehicles/car_lift',
  // balls that lie differently after each shot, and a cue that is gone while a player has it
  pool_table: 'play/pool_table',
};

const NEAR = 0.06, GEOMETRY = ['size', 'r', 'r2', 'h', 'polygon', 'profile', 'path', 'yaw', 'pitch', 'roll', 'arc'], TURNS = ['yaw', 'pitch', 'roll'];
const near = (a, b) => (Array.isArray(a) ? Array.isArray(b) && a.length === b.length && a.every((x, i) => near(x, b[i])) : typeof a === 'number' ? typeof b === 'number' && Math.abs(a - b) <= NEAR : a === b);
/** How far a shape of the picture is from one of the entry's, when it is of the same form, size and colour name; else more than any. */
const off = (a, b, tint) => (a.kind === b.kind && a.tint === tint && GEOMETRY.every((k) => (TURNS.includes(k) ? near(a[k] ?? 0, b[k] ?? 0) : near(a[k], b[k]))) ? Math.hypot(...a.at.map((x, k) => x - b.at[k])) : Infinity);

/** Whether a shape of `def` stands in the way as the kit works it out for one with no name: it still does once it is a part. */
const solid = (s, def) => !s.role && kitPhysics(kitArgs.parse({ ...def.make.args, shapes: [s] })).colliders.length > 0;

/** An upright sheet drawn as an extruded rectangle with square edges is a box: the same to look at and in the way, with fewer triangles. */
function sheet(s) {
  const p = s.kind === 'extrude' && s.round === 0 && s.polygon.length === 4 && !s.pitch && !s.roll && !s.role ? s.polygon : null; if (!p) return s;
  const [hx, hz] = p[2]; if (JSON.stringify(p) !== JSON.stringify([[-hx, -hz], [hx, -hz], [hx, hz], [-hx, hz]])) return s;
  const { polygon: _p, h, ...rest } = s; return { ...rest, kind: 'box', at: [s.at[0], s.at[1] + h / 2, s.at[2]], size: [2 * hx, h, 2 * hz] };
}

/** `def` with the parts its entry's looks table names: a shape the picture has already gets the part's name, one it has not is added.
 *  `within`: how far apart the two may stand, m. */
export function withParts(def, from) {
  const [path, within] = Array.isArray(from) ? from : [from, NEAR];
  const entry = JSON.parse(readFileSync(new URL(`../../../../../content/kinds/${path}.json`, import.meta.url), 'utf8')), { shape } = entry.looks, table = entry.looks.table.filter((r) => !r.sound); // a row that is heard moves no part
  const moves = new Set(table.flatMap((r) => (r.part ? [r.part] : Object.values(r.at ?? {}))));
  const shapes = def.make.args.shapes.map((s) => ({ ...s })), taken = new Set();
  for (const { role, pivot, tint, ...rest } of shape.shapes) {
    if (!moves.has(role)) continue;
    if (!KIT_ROLES.includes(role)) throw new Error(`${path}: ${role} is no part the page can move`);
    const part = Object.fromEntries(Object.entries({ ...rest, ...(pivot ? { pivot } : {}) }).map(([k, x]) => [k, inMetres(x, k)]));
    const far = shapes.map((s, j) => (taken.has(j) ? Infinity : off(s, part, tint))), i = far.indexOf(Math.min(...far));
    if (far[i] <= within) {
      const { when, ...was } = shapes[i]; taken.add(i);
      // a `when` that reads the thing's state is the table's to say now
      shapes[i] = { ...was, ...(when && !when.startsWith('@') ? { when } : {}), collide: was.collide ?? solid(shapes[i], def), role, ...(part.pivot ? { pivot: part.pivot } : {}) };
    }
    else { taken.add(shapes.length); shapes.push({ ...part, collide: false, role, ...(tint ? { color: shape.palette[tint] } : {}) }); }
  }
  for (const p of moves) if (!shapes.some((s) => s.role === p)) throw new Error(`${path}: nothing is its part ${p}`);
  if (shapes.length > 96) throw new Error(`${path}: ${shapes.length} shapes > 96`);
  const out = { ...def, state: { ...fieldsOf(path, entry, table), ...def.state }, make: { ...def.make, args: { ...def.make.args, shapes: shapes.map(sheet), looks_table: table } } };
  Object.defineProperty(out, '__tris', { value: def.__tris, enumerable: false });
  return out;
}
