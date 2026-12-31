#!/usr/bin/env node
// How far the height the world sets a thing down at is from the top that is drawn there (#9806), for every kind that
// says it has a top: a contact point named `top`, a place for things, or a surface or shelf of its own. No world runs:
// it reads the entries (content/kinds), the templates' facts (v2/tools/import-eden/export) and the meshes the page's
// own builders make (v2/tools/import-eden/bake).
//
// The world's height, as the engine takes it (v2/crates/sim):
// - put into a place: the place's point (`slot_spots`). Places that hang, or that name the kinds they take, hold a
//   thing their own way and are left out;
// - set down on the thing: each top its own entry states (`geometry.tops`, #10175); with none stated, the top of its
//   highest box a cup fits on (`setdown::on_top`). An entry with no `geometry.solids_mm` has one box, its `bounds_mm`.
// Compared at the place or the middle of the box, and at the four corners of what may be used, half a cup in. Where
// nothing at all is drawn under a point it gives no number.
//
//   node tools/check/set-down/heights.mjs           every kind that is off by more than 20 mm, the worst first
//   node tools/check/set-down/heights.mjs --media   the stored meshes it reads, for `pnpm assets:pull --only`
import {execFile} from 'node:child_process';
import {existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {promisify} from 'node:util';
import {isMain} from '../../lib/is-main.mjs';
import {reader} from '../../make/mesh-floors/tops.mjs';

const root = resolve(fileURLToPath(new URL('../../..', import.meta.url)));
const read = f => JSON.parse(readFileSync(resolve(root, f), 'utf8'));
/** More than this is off, mm. */
export const OFF = 20;
/** A cup's half sizes (content/kinds, `eden:cup`), mm: what the corners are kept in by, and the least box it fits on. */
const CUP = [45, 42];
/** Kept proofs of old worlds, never the start of a new one. */
const OLD = ['mars-two-upgrade-e6613f11', 'unified-mars-live-proof-20261027'];

const mapOf = t => `content/worlds/${t.startsWith('mars') ? 'mars' : t.startsWith('littlemartians') ? 'little-martians' : 'eden'}/map.json`;
export const templates = () => readdirSync(resolve(root, 'worlds/templates')).filter(f => f.endsWith('.json')).map(f => f.slice(0, -5)).filter(t => !OLD.includes(t));

export function entries() {
  const walk = d => readdirSync(resolve(root, d), {withFileTypes: true}).flatMap(e => e.isDirectory() ? walk(`${d}/${e.name}`) : e.name.endsWith('.json') ? [`${d}/${e.name}`] : []);
  return new Map(walk('content/kinds').sort().map(read).map(e => [e.kind, e]));
}
const openPlaces = e => Object.entries(e?.slots ?? {}).map(([name, s], i) => ({name, n: i + 1, s})).filter(({s}) => s.admits === 'thing' && s.at_mm && !s.hang && !s.kinds);
const saysTop = e => e?.points?.top?.role === 'contact' || openPlaces(e).length > 0;

// --- What is drawn ------------------------------------------------------------------------------------------------------
const IDENTITY = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
const mul = (a, b) => Array.from({length: 16}, (_, i) => { const r = i % 4, c = i - r; return a[r] * b[c] + a[4 + r] * b[c + 1] + a[8 + r] * b[c + 2] + a[12 + r] * b[c + 3]; });
const trs = (t, [x, y, z, w], s) => [(1 - 2 * (y * y + z * z)) * s[0], 2 * (x * y + z * w) * s[0], 2 * (x * z - y * w) * s[0], 0,
  2 * (x * y - z * w) * s[1], (1 - 2 * (x * x + z * z)) * s[1], 2 * (y * z + x * w) * s[1], 0,
  2 * (x * z + y * w) * s[2], 2 * (y * z - x * w) * s[2], (1 - 2 * (x * x + y * y)) * s[2], 0, ...t, 1];
const mirrored = m => m[0] * (m[5] * m[10] - m[6] * m[9]) - m[4] * (m[1] * m[10] - m[2] * m[9]) + m[8] * (m[1] * m[6] - m[2] * m[5]) < 0;

/** Whether a part drawn only `when` something holds is drawn in the kind's default state. */
export const drawnWhen = (when, state) => when.split('&').every(term => {
  const m = /^(!?)@([\w-]+)(?:(>=|<=|!=|=|>|<)(.+))?$/.exec(term.trim());
  if (!m) return true;
  const [, not, field, op, word] = m, v = state[field];
  let yes = !!v;
  if (op) {
    const to = word === 'true' ? true : word === 'false' ? false : isNaN(+word) ? word : +word, is = v ?? (typeof to === 'number' ? 0 : false);
    yes = {'=': is === to, '!=': is !== to, '>=': is >= to, '<=': is <= to, '>': is > to, '<': is < to}[op];
  }
  return not ? !yes : yes;
});
const stateOf = e => Object.fromEntries(Object.entries(e?.state ?? {}).map(([k, f]) => [k, f.type === 'timed' ? f.default?.value : f.default]));

/** A model's faces that are not upright, in mm of its thing: `[faces up, drawn on both sides, a, b, c]`. */
async function faces(file, fit, state) {
  const doc = await (await reader()).read(file), out = [];
  const visit = (node, above) => {
    const name = node.getName(), when = node.getExtras()?.when ?? (name.startsWith('when:') ? name.slice(5) : null);
    if (when && !drawnWhen(when, state)) return;
    const world = mul(above, node.getMatrix()), inst = node.getExtension('EXT_mesh_gpu_instancing');
    const [T, R, S] = ['TRANSLATION', 'ROTATION', 'SCALE'].map(k => inst?.getAttribute(k));
    const at = !inst ? [world] : Array.from({length: (T ?? R ?? S).getCount()}, (_, i) => mul(world, trs(T?.getElement(i, []) ?? [0, 0, 0], R?.getElement(i, []) ?? [0, 0, 0, 1], S?.getElement(i, []) ?? [1, 1, 1])));
    for (const p of node.getMesh()?.listPrimitives() ?? []) {
      const pos = p.getAttribute('POSITION'), index = p.getIndices();
      if (p.getMode() !== 4 || !pos) continue;
      const both = p.getMaterial()?.getDoubleSided() ?? false, n = index?.getCount() ?? pos.getCount();
      for (const m of at) {
        const v = Array.from({length: pos.getCount()}, (_, i) => { const e = pos.getElement(i, []); return [0, 1, 2].map(k => 1000 * (m[k] * e[0] + m[4 + k] * e[1] + m[8 + k] * e[2] + m[12 + k])); });
        const side = mirrored(m) ? -1 : 1;
        for (let i = 0; i + 2 < n; i += 3) {
          const [a, b, c] = [0, 1, 2].map(j => v[index ? index.getScalar(i + j) : i + j]);
          const up = ((b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2])) * side;
          if (Math.abs(up) > 1e-3) out.push([up > 0, both, a, b, c]);
        }
      }
    }
    for (const c of node.listChildren()) visit(c, world);
  };
  const [k, x, y, z] = fit ?? [1, 0, 0, 0];
  for (const s of doc.getRoot().listScenes()) for (const n of s.listChildren()) visit(n, fit ? [k, 0, 0, 0, 0, k, 0, 0, 0, 0, k, 0, x, y, z, 1] : IDENTITY);
  return out;
}

/** How far height `y` is above (+) or below (-) the drawn top at `x`, `z`, mm; null with nothing drawn under it. The top
 *  is what is seen from above: from `y` up through the drawn parts until 100 mm of open space, else the first below. */
export function offAt(drawn, [x, y, z]) {
  const px = x + 0.13, pz = z + 0.17, hits = []; // off the seams between triangles
  for (const [up, both, a, b, c] of drawn) {
    const d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
    const u = ((b[2] - c[2]) * (px - c[0]) + (c[0] - b[0]) * (pz - c[2])) / d, v = ((c[2] - a[2]) * (px - c[0]) + (a[0] - c[0]) * (pz - c[2])) / d;
    if (u >= -1e-6 && v >= -1e-6 && u + v <= 1 + 1e-6) hits.push([u * a[1] + v * b[1] + (1 - u - v) * c[1], up, both]);
  }
  hits.sort((p, q) => p[0] - q[0]);
  let top = null;
  for (;;) {
    const from = top ?? y, up = hits.find(h => h[0] > from + 1.5 && (h[1] || h[2])), down = hits.find(h => h[0] > from + 1.5 && !h[1]);
    if (!up || up[0] - y > 400) break;
    const under = down && down[0] < up[0];
    if ((under ? down[0] : up[0]) - from >= 100 && (under || top !== null)) break;
    top = up[0];
  }
  if (top !== null) return Math.round(y - top) || 0;
  const below = hits.filter(h => h[0] <= y + 1.5 && (h[1] || h[2])).at(-1);
  return below ? Math.max(0, Math.round(y - below[0])) : null;
}

// --- What the world takes -----------------------------------------------------------------------------------------------
const turned = (b, u, v) => { const t = b.yaw / 1000 * Math.PI / 180, c = Math.cos(t), s = Math.sin(t); return [b.cx + u * c + v * s, b.cz - u * s + v * c]; };
const holds = (b, x, z) => { const t = b.yaw / 1000 * Math.PI / 180, c = Math.cos(t), s = Math.sin(t), dx = x - b.cx, dz = z - b.cz; return Math.abs(dx * c - dz * s) <= b.hx && Math.abs(dx * s + dz * c) <= b.hz; };
const corners = b => { const u = Math.max(b.hx - CUP[0], 0), v = Math.max(b.hz - CUP[0], 0); return [[-u, -v], [u, -v], [u, v], [-u, v]].map(p => turned(b, ...p)); };

const onTop = (boxes, b, x, z) => boxes.some(o => o !== b && holds(o, x, z) && o.y0 < b.y1 + 100 && o.y1 > b.y1 + 1);
const boxesOf = solids => (solids ?? []).map(([cx, cz, hx, hz, yaw, y0, y1], i) => ({i, cx, cz, hx, hz, yaw, y0, y1}));

/** The box a cup is set down on: the highest it fits on whose middle is in none of the others. `[cx, cz, hx, hz, yaw,
 *  y0, y1]` rows, mm, as the world holds them (`solids`). */
export function topBox(solids) {
  const boxes = boxesOf(solids);
  return [...boxes].sort((a, b) => b.y1 - a.y1).find(b => b.hx >= CUP[0] && b.hz >= CUP[1] && !onTop(boxes, b, b.cx, b.cz)) ?? null;
}

/** Every height of one thing: `{what, y, mm: [middle, four corners], change}`. */
export function heights(drawn, {solids, places, tops}) {
  const at = (y, points) => points.map(([x, z]) => offAt(drawn, [x, y, z])), out = [];
  for (const p of places) {
    const [x, y, z] = p.at, area = p.fits && {cx: x, cz: z, hx: p.fits[0] / 2, hz: p.fits[2] / 2, yaw: 0};
    out.push({what: `put into ${p.name}`, y, mm: at(y, [[x, z], ...(area ? corners(area) : [])]), change: `the place ${p.name} ([${p.at}])`});
  }
  const square = ({top_mm: y1, size_mm: [w, d], at_mm: [cx, cz] = [0, 0]}) => ({cx, cz, hx: w / 2, hz: d / 2, yaw: 0, y1});
  (tops ?? []).map(square).forEach((b, i) => out.push({what: 'set down on it', y: b.y1, mm: at(b.y1, [[b.cx, b.cz], ...corners(b)]), change: `its geometry.tops row ${i} (tools/check/set-down/tops.mjs measures it)`}));
  const b = tops?.length ? null : topBox(solids);
  if (b) out.push({what: 'set down on it', y: b.y1, mm: at(b.y1, [[b.cx, b.cz], ...corners(b).filter(p => !onTop(boxesOf(solids).filter(o => o.i !== b.i), b, ...p))]), change: `box ${b.i + 1} of ${solids.length} ([${[b.cx, b.cz, b.hx, b.hz, b.yaw, b.y0, b.y1]}])`});
  return out;
}
export const worst = rows => rows.flatMap(r => r.mm.map(v => ({...r, off: v}))).filter(r => r.off !== null).sort((a, b) => Math.abs(b.off) - Math.abs(a.off))[0] ?? null;

// --- The kinds ----------------------------------------------------------------------------------------------------------
const node = (args) => promisify(execFile)(process.execPath, args, {cwd: root, maxBuffer: 1 << 26});
const bake = (template, out) => node(['v2/tools/import-eden/bake/bake.ts', '--template', template, '--out', out]);

/** A template's things as its world starts with them (v2/tools/import-eden/export). */
export async function factsOf(name, dir) {
  const out = join(dir, `${name}.facts.json`);
  await node(['v2/tools/import-eden/export/export.ts', '--template', `worlds/templates/${name}.json`, '--map', mapOf(name), '--out', out]);
  return JSON.parse(readFileSync(out, 'utf8'));
}

/** The kind a def is in a world (v2/tools/import-eden): `core-long-table@1` is `eden:long_table`. */
const nameOf = ref => `eden:${ref.split('@')[0].replace(/^core-/, '').replaceAll('-', '_')}`;

const scaled = (tops, k) => tops?.map(t => ({top_mm: t.top_mm * k, size_mm: t.size_mm.map(v => v * k), at_mm: (t.at_mm ?? [0, 0]).map(v => v * k)}));

/** The things of a template that say they have a top, one of each kind and scale. */
async function standing(name, dir, all) {
  const facts = await factsOf(name, dir), seen = new Set(), things = [];
  for (const t of facts.things) {
    const entry = all.get(t.entry ?? ''), own = (t.slots ?? []).filter(s => s.kind === 'surface' || s.kind === 'shelf');
    if (t.rooms || t.floors || !(saysTop(entry) || own.length)) continue;
    const p = typeof t.params === 'string' ? JSON.parse(t.params) : t.params ?? {}, scale = ['sx', 'sy', 'sz'].map(k => (p[k] ?? 1) * t.scale_ppm / 1e6), key = `${t.ref} ${scale}`;
    if (seen.has(key)) continue;
    seen.add(key);
    // A thing's own place of an entry's number is where a put stands; one its entry takes no thing in is a creator's.
    const open = new Map(openPlaces(entry).map(o => [o.n, o.s]));
    things.push({id: t.id, ref: t.ref, kind: nameOf(t.ref), own: own.map(s => s.at[1]), ppm: t.scale_ppm, entry, scale, solids: t.solids, tops: scaled(all.get(nameOf(t.ref))?.geometry?.tops, t.scale_ppm / 1e6), places: (t.slots ?? []).filter(s => open.has(s.n)).map(s => ({name: s.id, at: s.at, fits: open.get(s.n).fits_mm}))});
  }
  return {name, things};
}

/** The entries `pick` takes as one template, each kind defined and placed once, for the bake to draw. */
async function entryTemplate(all, pick, file) {
  const {WorldModel, applyBatch, coreLibrary} = await import('../../../packages/world-compiler/src/index.ts');
  const {defOf} = await import('../../entry/look.mjs');
  const model = new WorldModel({constants: {ground: 'land', extent: 1000}, seed: 'set-down', assets: () => undefined}), batches = [], refs = new Map(), left = {};
  model.library = coreLibrary();
  for (const [kind, e] of all) {
    const def = pick(e) ? defOf(e) : null;
    if (!def) { if (pick(e)) left[kind] = 'its entry draws nothing'; continue; }
    const n = batches.length;
    def.name = `set-down-${kind.replace(':', '-').replaceAll('_', '-')}`; delete def.state;
    Object.assign(def, {layer: 'decor', overlaps: ['any'], tags: def.tags.filter(t => t === 'sign-text')});
    def.size.box = def.size.box.map(v => Math.max(v, 0.05));
    const ops = [{op: 'define', def}, {op: 'place', def: `${def.name}@1`, name: `k${n}`, p: [n % 40 * 20 - 390, 0, Math.floor(n / 40) * 20 - 390]}];
    const {result} = applyBatch(model, {ops, group: 'g'}, 'genesis', n + 1, {trusted: true});
    if (!result.accepted) throw Error(`${kind} cannot be drawn: ${JSON.stringify(result.failures)}`);
    batches.push({ops, group: 'g'}); refs.set(`${def.name}@1`, kind);
  }
  writeFileSync(file, JSON.stringify({schema: 'template', name: 'set-down', constants: {ground: 'land', extent: 1000}, batches}));
  return {refs, left};
}

/** What is drawn of each entry `pick` takes, by its kind, in its default state (`drawn`), and the ones not drawn, with why. */
export async function drawnEntries(all, pick, dir) {
  const file = join(dir, 'entries.json'), out = join(dir, 'bake-entries'), {refs, left} = await entryTemplate(all, pick, file), drawn = new Map();
  await bake(file, out);
  for (const k of JSON.parse(readFileSync(join(out, 'models.json'), 'utf8')).kinds) {
    const kind = refs.get(k.ref); if (!kind) continue;
    if (k.model) drawn.set(kind, await faces(join(out, 'worlds/models', `${k.model}.glb`), null, stateOf(all.get(kind)))); else left[kind] = k.reason;
  }
  return {drawn, left};
}
const entryBoxes = e => { const g = e.geometry ?? {}, b = g.bounds_mm; return g.solids_mm ?? (b ? [[0, 0, b[0] >> 1, b[2] >> 1, 0, 0, b[1]]] : []); };

/** Every kind that says it has a top, by its name: `rows`, its heights, and `left`, the kinds not measured and why. */
export async function measure() {
  const dir = mkdtempSync(join(tmpdir(), 'set-down-'));
  try {
    const all = entries(), rows = new Map(), left = {}, add = (kind, r) => rows.set(kind, [...rows.get(kind) ?? [], ...r]);
    const model = (t, hash) => join(dir, `bake-${t}`, 'worlds/models', `${hash}.glb`);
    const table = t => JSON.parse(readFileSync(join(dir, `bake-${t}`, 'models.json'), 'utf8'));
    const own = (async () => {
      const {drawn, left: no} = await drawnEntries(all, saysTop, dir);
      Object.assign(left, no);
      for (const [kind, d] of drawn) {
        const e = all.get(kind), places = openPlaces(e).flatMap(({name, s}) => s.places_mm ? s.places_mm.map((at, i) => ({name: `${name} (${i + 1})`, at})) : [{name, at: s.at_mm, fits: s.fits_mm}]);
        add(kind, heights(d, {solids: entryBoxes(e), places, tops: e.geometry?.tops}));
      }
    })();
    await Promise.all([own, ...templates().map(async name => {
      const {things} = await standing(name, dir, all);
      if (!things.length) return;
      await bake(`worlds/templates/${name}.json`, join(dir, `bake-${name}`));
      const b = table(name), kinds = new Map(b.kinds.map(k => [k.ref, k]));
      for (const t of things) {
        const k = kinds.get(t.ref), hash = b.things[t.id];
        if (!hash || !existsSync(model(name, hash))) { left[t.ref] = k?.reason ?? 'no model'; continue; }
        const drawn = (await faces(model(name, hash), k.fit, stateOf(t.entry))).map(([up, both, ...p]) => [up, both, ...p.map(q => q.map((v, i) => v * t.scale[i]))]);
        add(t.ref, heights(drawn, t));
      }
    })]);
    return {rows, left};
  } finally { rmSync(dir, {recursive: true, force: true}); }
}

/** What is drawn of every kind that says it has a top, at its def's own size, for `tops.mjs`: `{kind, ref, ys, drawn}`, `ys`
 *  the heights it says its top is at: its surface, its entry's point `top`, its box. */
export async function drawnTops(dir) {
  const all = entries(), out = [], near = (...ys) => [...new Set(ys.filter(y => y > 0))], highest = e => topBox(entryBoxes(e))?.y1 ?? null, says = e => e?.points?.top?.role === 'contact' ? e.points.top.at_mm[1] : null;
  const own = drawnEntries(all, saysTop, dir).then(({drawn}) => { for (const [kind, d] of drawn) out.push({kind, ref: 'its entry', ys: near(says(all.get(kind)), highest(all.get(kind))), drawn: d}); });
  await Promise.all([own, ...templates().map(async name => {
    const {things} = await standing(name, dir, all);
    if (!things.length) return;
    await bake(`worlds/templates/${name}.json`, join(dir, `bake-${name}`));
    const b = JSON.parse(readFileSync(join(dir, `bake-${name}`, 'models.json'), 'utf8')), kinds = new Map(b.kinds.map(k => [k.ref, k]));
    for (const t of things) {
      const k = kinds.get(t.ref), hash = b.things[t.id], file = join(dir, `bake-${name}`, 'worlds/models', `${hash}.glb`);
      if (!hash || !existsSync(file) || !all.has(t.kind)) continue;
      const by = t.scale.map(v => v * 1e6 / t.ppm), drawn = (await faces(file, k.fit, stateOf(t.entry ?? all.get(t.kind)))).map(([up, both, ...p]) => [up, both, ...p.map(q => q.map((v, i) => v * by[i]))]);
      out.push({kind: t.kind, ref: `${t.ref}${by.every(v => Math.abs(v - 1) < 1e-6) ? '' : ` by ${by}`} in ${name}`, ys: near(...[...t.own].sort((p, q) => q - p), says(all.get(t.kind)), topBox(t.solids)?.y1), drawn});
    }
  })]);
  return out;
}

/** The stored meshes behind the kinds that say they have a top: the lighter file the page draws where there is one. */
export async function media() {
  const dir = mkdtempSync(join(tmpdir(), 'set-down-')), all = entries(), files = new Set();
  const {coreLibrary} = await import('../../../packages/world-compiler/src/index.ts');
  const lib = coreLibrary(), stored = new Map(read('tools/assets/manifest.json').files.map(f => [f.sha256, f.path])), {renditions} = read('worlds/core-assets/renditions.json');
  try {
    for (const {name, things} of await Promise.all(templates().map(t => standing(t, dir, all)))) {
      // a kind is the library's, or one the template defines itself
      const own = new Map(read(`worlds/templates/${name}.json`).batches.flatMap(x => x.ops).filter(o => o.op === 'define').map(({def}) => [`${def.name}@${def.version}`, def]));
      for (const t of things) {
        const sha = (own.get(t.ref) ?? lib.get(t.ref))?.make?.asset;
        const file = sha && (renditions[sha]?.path ?? stored.get(sha));
        if (file) files.add(file);
      }
    }
  } finally { rmSync(dir, {recursive: true, force: true}); }
  return [...files].sort();
}

if (isMain(import.meta.url)) {
  if (process.argv.includes('--media')) console.log((await media()).join(','));
  else {
    const {rows, left} = await measure();
    const list = [...rows].map(([kind, r]) => ({kind, ...worst(r)})).filter(r => Math.abs(r.off ?? 0) > OFF).sort((a, b) => Math.abs(b.off) - Math.abs(a.off));
    for (const r of list) console.log(`${String(r.off).padStart(6)} mm  ${r.kind}  ${r.what} at ${r.y}: ${r.mm.map(v => v ?? '-').join(' ')}`);
    console.log(`${rows.size} kinds say they have a top, ${list.length} are off by more than ${OFF} mm`);
    for (const [k, why] of Object.entries(left)) console.log(`not measured: ${k} (${why})`);
  }
}
