// What a larger template has that the world it grew from has not, and how it goes into a world that already runs.
//
// `compile` reads two exports a creator's client wrote (`god export`, `souls-world/1`): the world of the template that
// the running world came from, and that of the larger one. It keeps what is new: ground tiles, things, places, and the
// few old things that must change with it (a backdrop beyond the edge). `landOf`, `thingsOf` and `backOf` make the
// edits for one running world from its own export:
//
// - Its ground stays as it is, every tile and byte. New tiles take the running world's own height along the old edge
//   and ease from there to the plan's, so there is no step where somebody shaped the land. They fill the whole square
//   around old and new, as `land extend` does.
// - Nothing old is placed again. Things are matched by what they are and where they stand, never by id: two worlds of one
//   seed number their nodes alike, so the same id names other things.
// - An area of the old template that is larger in the new one stays; the part outside it is added.
// - A new thing gets an origin of its own (field 1), made of the extension's name and the template's: the page tells
//   imported things apart by it, and so `backOf` knows later what the extension brought.
// - `guard` is the last word before anything is sent: an operation that touches a thing which was there, and is not on
//   the extension's list of changes, throws.
import { createHash } from 'node:crypto';
import { deflateRawSync, inflateRawSync } from 'node:zlib';

export const FORMAT = 'souls-extension/1';
/** The importer's fields (`v2/tools/import-eden/src/lib.rs`), and a thing's words: aliases and what it is. */
export const F = { ORIGIN: 1, DEF: 2, NAME: 4, OUTLINE: 11, SOLIDS: 12, SLOTS: 13, LINE: 16, LINE_WIDTH: 17, WATER: 18, PARAMS: 19, PLACE_OF: 20, SCALE: 23, TILE_SIZE: 24, TILES: 25, BORROWS: 27, COURSE: 80, ALIASES: 101, LOOKS: 102, PALETTE: 103, WHAT: 106, CALLS: 114, TINT: 145 };
/** The class of a cell beyond the world's extent (packages/ground `MEDIUM.outside`). */
export const OUTSIDE = 4;
/** The most bytes of tiles one edit carries: about 96 tiles. A creator's edit may have 8 MiB, but the world commits an edit
 *  in one step, and so many tiles take it two or three times as long as an ordinary land edit; 8 MiB take it past its 50 ms. */
export const LAND_BYTES = 2 << 20;
/** Fields the world writes itself, as a bus sets out: where it is on its way, and when it calls at its stops. */
const WORLDS_OWN = [F.COURSE, F.CALLS];
/** What a thing gets of its kind when the world places it, where it was sent with none. */
const WORLD_GIVES = [F.SOLIDS];
/** What a creator makes a thing of, whether it was sent with it or given later: a change of any other field is its use (a door opened, a lamp lit). */
const MADE = [F.DEF, F.NAME, F.OUTLINE, F.SOLIDS, F.LINE, F.LINE_WIDTH, F.WATER, F.PARAMS, F.PLACE_OF, F.SCALE, F.BORROWS, F.ALIASES, F.WHAT, F.TINT];
/** The most operations an edit carries (`replica::edit::OPS_MOST`). */
export const OPS_MOST = 256;
/** How far a height difference at the old edge eases out: 6 m for each metre of it, at least 24 m, so a Soul walks it. */
const EASE_PER_M = 6, EASE_LEAST_M = 24;

const no = (code, detail) => Object.assign(new Error(detail), { code });
export const plain = (kind) => String(kind).replace(/@.*/s, '');
export const textOf = (v) => (typeof v?.hex === 'string' ? Buffer.from(v.hex, 'hex').toString() : typeof v === 'string' ? v : null);
const hexOf = (b) => ({ hex: Buffer.from(b.buffer ?? b, b.byteOffset ?? 0, b.byteLength ?? b.length).toString('hex') });
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const namesNode = (v) => JSON.stringify(v ?? null).includes('"id":');
const childrenOf = (nodes) => { const m = new Map(); for (const n of nodes) { if (!m.has(n.parent)) m.set(n.parent, []); m.get(n.parent).push(n); } return m; };
const rootOf = (w) => w.nodes.find((n) => n.parent === null) ?? (() => { throw no('extend.world', 'the export has no root'); })();
export const groundOf = (w) => w.nodes.find((n) => n.fields?.[F.TILES] !== undefined) ?? (() => { throw no('extend.world', 'the export has no open ground with tiles'); })();

// --- the ground ---------------------------------------------------------------------------------------------------

/** The tiles of an export's ground: `{ side (mm), n (cells a side), at: Map 'tx,tz' -> { tx, tz, h, c }, box [x0, z0, x1, z1] }`, `box` in tiles, the end not included. */
export function tilesOf(ground) {
  const at = new Map();
  for (const [tx, tz, heights, classes] of ground.fields[F.TILES]) {
    const b = Buffer.from(heights.hex, 'hex');
    at.set(`${tx},${tz}`, { tx, tz, h: new Int32Array(b.buffer.slice(b.byteOffset, b.byteOffset + b.length)), c: new Uint8Array(Buffer.from(classes.hex, 'hex')) });
  }
  return landIn(Number(ground.fields[F.TILE_SIZE]), at);
}
function landIn(side, at) {
  const all = [...at.values()], n = Math.round(Math.sqrt(all[0].c.length));
  if (all.some((t) => t.c.length !== n * n || t.h.length !== (n + 1) ** 2)) throw no('extend.ground', 'the ground\'s tiles are not all of one size');
  const xs = all.map((t) => t.tx), zs = all.map((t) => t.tz);
  return { side, n, at, box: [Math.min(...xs), Math.min(...zs), Math.max(...xs) + 1, Math.max(...zs) + 1] };
}
const clamp = (v, lo, hi) => (v < lo ? lo : v > hi ? hi : v);
/** The height at sample (i, j) of the whole ground, mm; past its edge the edge's. */
const heightOf = ({ at, n, box }, i, j) => {
  i = clamp(i, box[0] * n, box[2] * n); j = clamp(j, box[1] * n, box[3] * n);
  const tx = Math.min(Math.floor(i / n), box[2] - 1), tz = Math.min(Math.floor(j / n), box[3] - 1), t = at.get(`${tx},${tz}`);
  return t ? t.h[(j - tz * n) * (n + 1) + (i - tx * n)] : 0;
};
const classOf = ({ at, n }, i, j) => { const tx = Math.floor(i / n), tz = Math.floor(j / n), t = at.get(`${tx},${tz}`); return t ? t.c[(j - tz * n) * n + (i - tx * n)] : OUTSIDE; };
/** The cells `[i0, j0, i1, j1]` (the end not included) that are not beyond the extent. */
function extentOf(land) {
  const r = [Infinity, Infinity, -Infinity, -Infinity], { n } = land;
  for (const t of land.at.values()) for (let k = 0; k < t.c.length; k++) if (t.c[k] !== OUTSIDE) { const i = t.tx * n + (k % n), j = t.tz * n + Math.floor(k / n); if (i < r[0]) r[0] = i; if (j < r[1]) r[1] = j; if (i >= r[2]) r[2] = i + 1; if (j >= r[3]) r[3] = j + 1; }
  return r;
}

/** The height at sample (i, j) of a tile that is there, undefined where there is none: two tiles share the samples of their edge. */
const sampleOf = ({ at, n }, i, j) => {
  for (const tz of j % n ? [Math.floor(j / n)] : [j / n, j / n - 1]) for (const tx of i % n ? [Math.floor(i / n)] : [i / n, i / n - 1]) { const t = at.get(`${tx},${tz}`); if (t) return t.h[(j - tz * n) * (n + 1) + (i - tx * n)]; }
};
/** How the running ground goes on into the plan's: `height(i, j)` of every sample in mm, and the plan's own (`planned`). It eases out from the edge of
 *  `core`, the box of tiles that was there before any of the new land; new land that is there already is as it is. */
function joined(live, plan, core) {
  const { n } = live, cell = live.side / n / 1000, b = core.map((v) => v * n);
  const planned = (i, j) => heightOf(plan, i, j);
  const height = (i, j) => {
    const there = sampleOf(live, i, j); if (there !== undefined) return there;
    const qi = clamp(i, b[0], b[2]), qj = clamp(j, b[1], b[3]), here = heightOf(live, qi, qj);
    const off = here - planned(qi, qj);
    if (!off) return planned(i, j);
    const far = Math.hypot(i - qi, j - qj) * cell / Math.max(EASE_LEAST_M, (Math.abs(off) / 1000) * EASE_PER_M);
    return far >= 1 ? planned(i, j) : planned(i, j) + Math.round(off * (1 - far * far * (3 - 2 * far)));
  };
  return { planned, height };
}
const floorDiv = (a, b) => (a >= 0n ? a / b : -((-a + b - 1n) / b));
/** The height at (x, z) µm as the engine reads it (`ground::scene::Terrain::height_at`): bilinear, whole µm, rounded half up. */
function under(height, cellUm, x, z) {
  const s = BigInt(cellUm), X = BigInt(Math.round(x)), Z = BigInt(Math.round(z)), i = floorDiv(X, s), j = floorDiv(Z, s), u = X - i * s, v = Z - j * s;
  const h = (a, b) => BigInt(height(Number(i) + a, Number(j) + b)) * 1000n, d = s * s;
  const sum = h(0, 0) * (s - u) * (s - v) + h(1, 0) * u * (s - v) + h(0, 1) * (s - u) * v + h(1, 1) * u * v;
  return Number(floorDiv(sum + d / 2n, d));
}

/** How far the new things reach, `[x0, z0, x1, z1]` mm: a template may draw a lake or a road on past its ground, but an edit
 *  is refused a thing that is not on it (`edit.off-ground`), so the land goes on under them. */
function reachOf(ext) {
  const r = [Infinity, Infinity, -Infinity, -Infinity];
  for (const n of ext.nodes) {
    const w = Math.ceil(Number(n.fields[F.LINE_WIDTH] ?? 0) / 2), at = n.parent === 'ground' && n.pose ? [Number(n.pose.at[0]) / 1000, Number(n.pose.at[2]) / 1000] : null;
    for (const [x, z] of [...[n.fields[F.OUTLINE], n.fields[F.LINE]].filter(Array.isArray).flat(), ...(at && !n.fields[F.OUTLINE] && !n.fields[F.LINE] ? [at] : [])]) { r[0] = Math.min(r[0], x - w); r[1] = Math.min(r[1], z - w); r[2] = Math.max(r[2], x + w); r[3] = Math.max(r[3], z + w); }
  }
  return r;
}

/** The new tiles for the running world, and the lift of a thing at (x, z) µm from the plan's ground to the real one. The world says how large its ground
 *  is: whatever of the larger template it has not is new, also land that the smaller template had. `core`: its ground before a part of the new land came. */
export function landOf(ext, live, core = null) {
  const now = tilesOf(groundOf(live)), plan = planLand(ext);
  if (now.side !== plan.side || now.n !== plan.n) throw no('extend.ground', `the world's tiles are ${now.side} mm with ${now.n} cells a side, the extension's ${plan.side} and ${plan.n}`);
  const [x0, z0, x1, z1] = wholeGround(now, core), n = now.n;
  const reach = reachOf(ext).map((v, k) => (Number.isFinite(v) ? Math[k < 2 ? 'floor' : 'ceil'](v / now.side) : [x0, z0, x1, z1][k]));
  const box = now.box.map((v, k) => Math[k < 2 ? 'min' : 'max'](v, plan.box[k], reach[k]));
  const mine = extentOf(now), e = mine[0] < mine[2] ? [0, 1, 2, 3].map((k) => (k < 2 ? Math.min : Math.max)(mine[k], ext.extent[k])) : ext.extent;
  const { planned, height } = joined(now, plan, [x0, z0, x1, z1]), rows = [];
  for (let tz = box[1]; tz < box[3]; tz++) for (let tx = box[0]; tx < box[2]; tx++) {
    if (now.at.has(`${tx},${tz}`)) continue;
    const h = new Int32Array((n + 1) ** 2), c = new Uint8Array(n * n);
    for (let j = 0; j <= n; j++) for (let i = 0; i <= n; i++) h[j * (n + 1) + i] = height(tx * n + i, tz * n + j);
    for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) {
      const ci = tx * n + i, cj = tz * n + j, inside = ci >= e[0] && ci < e[2] && cj >= e[1] && cj < e[3];
      c[j * n + i] = inside ? classOf(plan, clamp(ci, ext.extent[0], ext.extent[2] - 1), clamp(cj, ext.extent[1], ext.extent[3] - 1)) : OUTSIDE;
    }
    rows.push([tx, tz, hexOf(h), hexOf(c)]);
  }
  // outward from the old ground, so each edit's tiles touch ground that is there (`edit.ground-apart`)
  const away = ([x, z]) => Math.max(x0 - x, 0, x - x1 + 1) + Math.max(z0 - z, 0, z - z1 + 1);
  rows.sort((a, b) => away(a) - away(b) || a[1] - b[1] || a[0] - b[0]);
  const cellUm = (now.side * 1000) / n;
  return { rows, box, tileM: now.side / 1000, was: [x0, z0, x1, z1], lift: (x, z) => under(height, cellUm, x, z) - under(planned, cellUm, x, z), height: (x, z) => under(height, cellUm, x, z) };
}
/** `core`, or the box of all of `now`'s tiles, when every tile in it is there; throws when one is not. */
function wholeGround(now, core) {
  const box = core ?? now.box, [x0, z0, x1, z1] = box; let there = 0;
  for (let z = z0; z < z1; z++) for (let x = x0; x < x1; x++) if (now.at.has(`${x},${z}`)) there++;
  if (there !== (x1 - x0) * (z1 - z0) || (!core && now.at.size !== there)) throw no('extend.ground', 'the world\'s ground is not one whole square of tiles');
  return box;
}
export const pack = (b) => deflateRawSync(Buffer.from(b.buffer, b.byteOffset, b.byteLength)).toString('base64');
const planLand = (ext) => landIn(ext.tile.side, new Map(ext.tiles.map(([tx, tz, h, c]) => {
  const b = inflateRawSync(Buffer.from(h, 'base64'));
  return [`${tx},${tz}`, { tx, tz, h: new Int32Array(b.buffer.slice(b.byteOffset, b.byteOffset + b.length)), c: new Uint8Array(inflateRawSync(Buffer.from(c, 'base64'))) }];
})));

// --- what is new ----------------------------------------------------------------------------------------------------

/** Where a node stands, without the ids of what it stands in and on: two worlds may number theirs alike or not. */
const standsAt = (n) => n.pose && { ...n.pose, frame: 0, support: { ...n.pose.support, node: 0 } };
/** What a node is, apart from its id, its origin and what names other nodes. */
const lookOf = (n) => (n.fields?.[F.TILES] !== undefined ? 'ground' : JSON.stringify([plain(n.kind), standsAt(n),
  Object.entries(n.fields).filter(([k, v]) => Number(k) !== F.ORIGIN && !namesNode(v))]));
/** The two worlds' nodes that are the same: `{ pairs: Map old id -> new node, gone: old nodes, added: new nodes }`, the tops of what differs. */
export function matched(from, to) {
  const a = childrenOf(from.nodes), b = childrenOf(to.nodes), pairs = new Map(), gone = [], added = [];
  const walk = (x, y) => {
    pairs.set(x.id, y);
    const by = new Map();
    for (const c of b.get(y.id) ?? []) { const k = lookOf(c); if (!by.has(k)) by.set(k, []); by.get(k).push(c); }
    for (const c of a.get(x.id) ?? []) { const l = by.get(lookOf(c)); if (l?.length) walk(c, l.shift()); else gone.push(c); }
    for (const l of by.values()) added.push(...l);
  };
  walk(rootOf(from), rootOf(to));
  return { pairs, gone, added };
}

/** The box of an outline that is one, `[x0, z0, x1, z1]`, else null. */
const boxOf = (o) => {
  if (!Array.isArray(o) || o.length !== 4) return null;
  const xs = [...new Set(o.map((p) => p[0]))], zs = [...new Set(o.map((p) => p[1]))];
  return xs.length === 2 && zs.length === 2 ? [Math.min(...xs), Math.min(...zs), Math.max(...xs), Math.max(...zs)] : null;
};
const outlineOf = ([x0, z0, x1, z1]) => [[x0, z0], [x1, z0], [x1, z1], [x0, z1]];
/** `now` without `was`, as at most four boxes. */
export function outside(now, was) {
  const c = [Math.max(now[0], was[0]), Math.max(now[1], was[1]), Math.min(now[2], was[2]), Math.min(now[3], was[3])];
  if (c[0] >= c[2] || c[1] >= c[3]) return [now];
  return [[now[0], now[1], c[0], now[3]], [c[2], now[1], now[2], now[3]], [c[0], now[1], c[2], c[1]], [c[0], c[3], c[2], now[3]]].filter((r) => r[0] < r[2] && r[1] < r[3]);
}
/** The origin a thing of extension `name` gets for the template's `origin` (`e_1234abcd`, and what follows it). */
export const originFor = (name, origin) => { const [, id, rest] = /^([eh]_[a-z0-9]+)(.*)$/s.exec(origin) ?? [null, origin, '']; return `e_${createHash('sha256').update(`${name}\n${id}`).digest('hex').slice(0, 8)}${rest}`; };

/**
 * The extension `name` from the export of the template's world `from` to that of the larger `to`. An old thing with no
 * match is one of three: an area grown larger (it stays, the part outside is added), a thing that keeps its kind and
 * place and changes its params (listed in `changed`), or it stands in the way of a truthful extension and is refused.
 * `about`: the template's words for its things (`v2/tools/import-eden/export/about.ts`), which a facts file has not.
 * `without`: things to leave out, each `<kind of what holds it>/<kind>`: a template may hold a chair within its table's
 * parasol, and an edit may not place one there (`edit.overlaps-thing`).
 * `colours`: also give the ground the larger world's colours. A ground has one palette, so what was there changes its look too.
 */
export function compile({ name, from, to, about = [], library = new Map(), without = [], colours = false }) {
  if (!/^[a-z][a-z0-9-]{1,40}$/.test(name ?? '')) throw no('extend.name', 'an extension\'s name is lower case letters, digits and dashes');
  const { gone, added } = matched(from, to), g0 = groundOf(from), g1 = groundOf(to), kids = childrenOf(to.nodes);
  const drop = new Set(), changed = [], extra = [], left = [];
  const areaOf = (n) => plain(n.kind) === 'eden:place' && textOf(n.fields[F.PLACE_OF]) === 'eden:area';
  for (const o of gone) {
    const twins = added.filter((n) => !drop.has(n) && plain(n.kind) === plain(o.kind) && same(n.fields[F.NAME] ?? null, o.fields[F.NAME] ?? null));
    const was = boxOf(o.fields[F.OUTLINE]), t = twins[0], now = t && boxOf(t.fields[F.OUTLINE]);
    if (twins.length === 1 && was && now) {
      drop.add(t); if (areaOf(o)) continue; // the place a thing's area made goes by the thing: one name, one place
      outside(now, was).forEach((r, k) => extra.push({ ...t, id: `${t.id}+${k}`, fields: { ...t.fields, [F.OUTLINE]: outlineOf(r), [F.ORIGIN]: { hex: Buffer.from(`${textOf(t.fields[F.ORIGIN])}x${k}`).toString('hex') } } }));
      continue;
    }
    if (areaOf(o)) { // the place of an area: it goes as its thing went
      if (gone.some((g) => g !== o && same(g.fields[F.NAME] ?? null, o.fields[F.NAME] ?? null))) { for (const x of twins) drop.add(x); continue; }
    } else if (twins.length === 1 && same(standsAt(t), standsAt(o)) && o.fields[F.DEF] && same(t.fields[F.DEF], o.fields[F.DEF])) {
      const differ = [...new Set([...Object.keys(o.fields), ...Object.keys(t.fields)])].map(Number).filter((k) => k !== F.ORIGIN && !same(o.fields[k], t.fields[k]));
      if (same(differ, [F.PARAMS])) { drop.add(t); changed.push({ kind: plain(o.kind), def: textOf(o.fields[F.DEF]), field: F.PARAMS, from: o.fields[F.PARAMS], to: t.fields[F.PARAMS] }); continue; }
    }
    left.push(`${plain(o.kind)} ${textOf(o.fields[F.ORIGIN]) ?? o.id}`);
  }
  if (left.length) throw no('extend.old-differs', `the larger world has other things where the old one has: ${left.join(', ')}`);
  const ids = new Map([[rootOf(to).id, 'root'], [g1.id, 'ground']]), nodes = [], leftOut = new Map(without.map((w) => [w, 0]));
  const take = (n) => { nodes.push(n); for (const c of kids.get(n.id) ?? []) { const w = `${plain(n.kind)}/${plain(c.kind)}`; if (leftOut.has(w)) leftOut.set(w, leftOut.get(w) + 1); else take(c); } };
  for (const n of [...extra, ...added.filter((x) => !drop.has(x))]) { if (n.parent !== g1.id) throw no('extend.old-differs', `a new ${plain(n.kind)} stands in an old thing`); take(n); }
  for (const n of nodes) for (const id of [n.id, ...(n.links ?? []).map((l) => l.id)]) ids.set(id, `x-${ids.size}`);
  const lost = new Set(), mapped = (v) => {
    if (Array.isArray(v)) return v.map(mapped);
    if (v && typeof v === 'object') { if (typeof v.id === 'string') { if (!ids.has(v.id)) lost.add(v.id); return { id: ids.get(v.id) ?? v.id }; } if (Array.isArray(v.map)) return v.map.length === 1 && v.map[0][0] === 21 ? v : { map: v.map.map(([k, x]) => [k, mapped(x)]) }; }
    return v;
  };
  const out = nodes.map((n) => {
    const origin = textOf(n.fields[F.ORIGIN]);
    return { id: ids.get(n.id), kind: plain(n.kind), parent: ids.get(n.parent), ...(n.pose ? { pose: { ...n.pose, frame: ids.get(n.pose.frame) ?? null, support: { ...n.pose.support, ...(n.pose.support.node ? { node: ids.get(n.pose.support.node) } : {}) } } } : {}),
      fields: Object.fromEntries(Object.entries(n.fields).filter(([k]) => !WORLDS_OWN.includes(Number(k))).map(([k, v]) => [k, Number(k) === F.ORIGIN && origin ? { hex: Buffer.from(originFor(name, origin)).toString('hex') } : mapped(v)])),
      ...(n.links ? { links: n.links.map((l) => ({ ...l, id: ids.get(l.id), ends: l.ends.map((x) => ids.get(x) ?? (lost.add(x), x)) })) } : {}) };
  });
  if (lost.size) throw no('extend.old-differs', `new things name ${lost.size} old one(s) or things that are not there: ${[...lost].slice(0, 5).join(', ')}`);
  const words = Object.fromEntries(Object.entries(to.words ?? {}).filter(([k]) => JSON.stringify(out).includes(k)));
  const say = (n, field, text) => { const id = `w-${Object.keys(words).length}`; words[id] = text; n.fields[field] = { map: [[21, { id }]] }; };
  for (const a of about) {
    const key = createHash('sha256').update(String(a.node).split('/').at(-1)).digest('hex'), mine = out.filter((n) => n.fields[F.DEF] && n.fields[F.NAME]?.hex === key);
    if (mine.length !== 1) continue;
    if (a.title) say(mine[0], F.NAME, a.title);
    if (a.aliases?.length) say(mine[0], F.ALIASES, a.aliases.join('\n'));
    if (a.what) say(mine[0], F.WHAT, a.what);
  }
  const land = tilesOf(g1), old = tilesOf(g0);
  for (const [k, t] of old.at) { const u = land.at.get(k); if (u && !same([...t.h], [...u.h])) throw no('extend.old-differs', `the larger world shapes the old ground at tile ${k}`); }
  // the ground itself: its colours change only when told to, for the old ground has them too; and what a template draws by a definition of its own (`define`) comes along
  const other = [...new Set([...Object.keys(g0.fields), ...Object.keys(g1.fields)])].map(Number).filter((k) => ![F.ORIGIN, F.TILES, F.LOOKS, F.PALETTE].includes(k) && !same(g0.fields[k] ?? null, g1.fields[k] ?? null));
  if (other.length) throw no('extend.old-differs', `the larger world's ground differs from the old one's in field ${other.join(', ')}`);
  if (g1.fields[F.PALETTE] !== undefined && !same(g0.fields[F.PALETTE] ?? null, g1.fields[F.PALETTE])) { if (colours) changed.push({ kind: plain(g0.kind), def: null, field: F.PALETTE, from: g0.fields[F.PALETTE] ?? null, to: g1.fields[F.PALETTE] }); else leftOut.set(`${plain(g0.kind)}/palette`, 1); }
  const had = new Set((g0.fields[F.LOOKS] ?? []).map(([ref]) => textOf(ref))), drawn = new Set(out.map((n) => textOf(n.fields[F.DEF])));
  // also one that the old template had, where a new thing is drawn by it: the running world may be from before it
  const looks = (g1.fields[F.LOOKS] ?? []).filter(([ref]) => !had.has(textOf(ref)) || drawn.has(textOf(ref)));
  return { format: FORMAT, name, tile: { side: land.side, n: land.n }, extent: extentOf(land), tiles: [...land.at.values()].map((t) => [t.tx, t.tz, pack(t.h), pack(t.c)]), old_tiles: [...old.at.keys()].filter((k) => land.at.has(k)).length, old_box: old.box, changed, looks, nodes: out, left_out: Object.fromEntries(leftOut), words, kinds: needs(out), revisions: revisionsOf(nodes),
    goes: nodes.filter((n) => n.fields[F.COURSE] !== undefined && textOf(n.fields[F.ORIGIN])).map((n) => originFor(name, textOf(n.fields[F.ORIGIN]))),
    beside: [...new Set(crossing(out.filter((n) => n.parent === 'ground'), from.nodes.filter((n) => n.parent === g0.id), library).map(([, o]) => seenAs(o)))] };
}

/** Which revision of its kind each new thing has: plain name -> the name with its hash. */
function revisionsOf(nodes) {
  const out = {};
  for (const n of nodes) if (n.kind.includes('@')) { if (out[plain(n.kind)] && out[plain(n.kind)] !== n.kind) throw no('extend.two-revisions', `new things of two revisions of ${plain(n.kind)}`); out[plain(n.kind)] = n.kind; }
  return out;
}
/** What each kind of the new things holds in them: its highest slot, and what stands in it with none. */
function needs(nodes) {
  const by = new Map(nodes.map((n) => [n.id, n])), kinds = {};
  for (const n of nodes) { const k = (kinds[n.kind] ??= { slots: 0, children: [] }); for (const [s] of n.fields[F.SLOTS] ?? []) k.slots = Math.max(k.slots, Number(s)); }
  for (const n of nodes) { const k = kinds[by.get(n.parent)?.kind], own = plain(n.kind) === 'eden:floor' ? 'eden:floor' : 'thing'; if (!k) continue; if (n.pose?.slot !== undefined) k.slots = Math.max(k.slots, Number(n.pose.slot)); else if (!k.children.includes(own)) k.children.push(own); }
  return kinds;
}
/** A running world takes things of the kinds it pins, and holds in them what those admit. A template's kind that no library
 *  entry gives is pinned only where it was at the world's birth, and a building or a road only holds the floors it has
 *  where one was. `pinned`: the world's kinds, plain name -> what each admits as children; `library`: plain name -> entry.
 *  Answers `names` (`eden:road` -> `<name>:road`) and `defines`, the records for the creator's `define`: for each such kind
 *  one of the extension's own that holds what its things need, with the library entry's words and size where there is one.
 *  The page draws a thing by the look it carries (field 2), so it looks as in the template. Refused: a library kind the
 *  world has not (`extend.kind-missing`: it comes with a release). */
export function kindsFor(ext, pinned, library) {
  const names = new Map(), defines = [], missing = [], ns = ownOf(ext);
  for (const [kind, { slots, children }] of Object.entries(ext.kinds)) {
    // a world may pin two revisions of a kind (`eden:window` as a house has it, and the library's): the plain name says neither
    const all = [...pinned].filter(([k]) => plain(k) === kind), mine = all.length > 1 ? all.find(([k]) => k.includes('@') && ext.revisions?.[kind]?.startsWith(k)) : all[0];
    if (all.length > 1) { if (!mine) { missing.push(kind); continue; } names.set(kind, mine[0]); }
    const has = mine?.[1], entry = library.get(kind);
    if (has && children.every((c) => has.includes(c) || (c === 'thing' && has.includes('thing')))) continue;
    if (!has && entry) { missing.push(kind); continue; }
    const own = `${ns}:${kind.split(':').at(-1)}`; names.set(kind, own);
    if ([...pinned].some(([k, admits]) => plain(k) === own && children.every((c) => admits.includes(c)))) continue; // from an earlier time, still there
    defines.push({ format: 'souls-entry/1', kind: own, owner: 'thing', state: {},
      ...Object.fromEntries(['ground', 'looks', 'text', 'card'].filter((k) => entry?.[k]).map((k) => [k, entry[k]])), ...(entry?.geometry?.bounds_mm ? { geometry: { bounds_mm: entry.geometry.bounds_mm } } : {}),
      ...(slots ? { slots: Object.fromEntries(Array.from({ length: slots }, (_, k) => [`s${String(k + 1).padStart(3, '0')}`, { admits: 'thing' }])) } : {}),
      children: Object.fromEntries(['thing', ...children.filter((c) => c !== 'thing')].map((c) => [c.split(':').at(-1), { kind: c, most: 256 }])) });
  }
  if (missing.length) throw no('extend.kind-missing', `this world has not the kinds ${missing.join(', ')}: they come with a release`);
  return { names, defines };
}

// --- into a running world -------------------------------------------------------------------------------------------

const byOrigin = (world) => { const m = new Map(); for (const n of world.nodes) { const o = textOf(n.fields?.[F.ORIGIN]); if (o) { if (!m.has(o)) m.set(o, []); m.get(o).push(n); } } return m; };
/** The running world's nodes that this extension brought. */
export const broughtBy = (ext, live) => { const o = byOrigin(live); return ext.nodes.flatMap((n) => o.get(textOf(n.fields[F.ORIGIN])) ?? []); };
/** The names that the things an edit places go by (their origins). */
export const placedBy = (ops) => ops.filter((o) => o.op === 'place').map((o) => textOf(o.fields?.[F.ORIGIN])).filter(Boolean);
/**
 * `live` as this extension sees it. A creator's copy of a thing keeps its origin, so an origin alone does not say whose a thing is: here only the extension's
 * own have theirs, and a copy is somebody's thing like any other. Its own are the ones that the answers to its edits named (`rec`). Of an edit whose answer
 * never came, and where nothing is written down, it is the first that was made, for a copy comes after; never one that was there before.
 */
export function ownSeen(ext, live, rec = null) {
  const made = new Set(), sure = new Set(), unsure = new Set(), before = new Set([...(rec?.had ?? []), ...(rec?.copies ?? [])]), at = byOrigin(live), copies = new Set(), age = (n) => Number(n.id.slice(n.id.lastIndexOf('-') + 1));
  for (const e of rec?.edits ?? []) { for (const id of e.made) made.add(id); for (const o of e.placed ?? []) (e.state === 'sent' ? unsure : sure).add(o); }
  for (const n of ext.nodes) {
    const origin = textOf(n.fields[F.ORIGIN]), all = at.get(origin) ?? []; if (!all.length) continue;
    let own = all.filter((m) => made.has(m.id)); if (!own.length && (unsure.has(origin) || !sure.has(origin))) own = all.filter((m) => !before.has(m.id)).toSorted((a, b) => age(a) - age(b)).slice(0, 1);
    for (const m of all) if (!own.includes(m)) copies.add(m.id);
  }
  if (!copies.size) return live;
  return { ...live, copies: [...copies], nodes: live.nodes.map((n) => { if (!copies.has(n.id)) return n; const { [F.ORIGIN]: _, ...fields } = n.fields; return { ...n, fields }; }) };
}

/** The most houses and roads whose rooms or doors one edit brings: the world reads each again, 64 together at most, and all within the time an edit may take. */
const BUILDINGS_MOST = 6;
/** The most other things (a fence, a pole, a lake) one edit stands on the ground: each changes the ground round it. */
export const THINGS_MOST = 16;
/**
 * The edits that place what `things` holds (the client's import of `thingsOf`'s file), each a list of operations with
 * names of its own (`@1:7`) for what it places, for `bound`. First the houses and roads as shells; then the floors, one
 * house's an edit, for two new ones in one edit the world builds all its walking ground again, which takes a large world
 * longer than an edit may wait; then what is on the floors, level by level, since a thing rests on one the world has
 * given an id. A door goes with the room or the fence it is written on: on one that an earlier edit placed it is the
 * first value of a field, and the world has no undo for that (`undo.no-inverse`). What goes on a course (`goes`, by the
 * names the extension gave) is in the last edit, all of it: a bus finds its street and its stops, and a train that got
 * its last wagon an edit later would have left without it.
 */
export function editsOf(things, goes = []) {
  const all = [], topOf = new Map(), depth = new Map(), floored = new Set(), going = new Set(goes), goers = new Set();
  for (let b = 0, ops; (ops = things.next()); b++) {
    const own = (name) => `@${b}:${name}`;
    things.took(Object.fromEntries(ops.filter((o) => o.op !== 'set').map((o) => [o.name, own(o.name)])));
    for (const o of ops) {
      if (o.op === 'set') { all.push({ ...o, node: own(o.node) }); continue; }
      // a size of its own is set on the new thing in the same edit: within a place the world takes the field's number for words (`intent.words-not-bytes`)
      const { [F.SCALE]: size, ...fields } = o.fields ?? {};
      all.push({ ...o, name: own(o.name), ...(o.fields ? { fields } : {}) }); if (size !== undefined) all.push({ op: 'set', node: own(o.name), field: F.SCALE, value: size });
    }
  }
  if (things.left() || things.counts?.dropped) throw no('extend.unplaced', `${things.left()} things name one that is not there, ${things.counts?.dropped ?? 0} fields cannot be sent`);
  for (const o of all) if (o.op === 'place') { topOf.set(o.name, topOf.get(o.in) ?? o.name); depth.set(o.name, (depth.get(o.in) ?? -1) + 1); if (plain(o.kind) === 'eden:floor') floored.add(topOf.get(o.name)); if (going.has(textOf(o.fields?.[F.ORIGIN]))) goers.add(topOf.get(o.name)); }
  const of = (o) => (o.op === 'place' ? o.name : o.op === 'set' ? o.node : o.ends[o.owner]);
  /** Whole groups of `ops` by what `key` gives, at most OPS_MOST operations and `most` groups an edit. */
  const packed = (ops, key, most = Infinity) => {
    const edits = []; let groups = Infinity;
    for (const some of Map.groupBy(ops, key).values()) for (let k = 0; k < some.length; k += OPS_MOST) {
      const part = some.slice(k, k + OPS_MOST);
      if (groups >= most || edits.at(-1).length + part.length > OPS_MOST) { edits.push([]); groups = 0; }
      edits.at(-1).push(...part); groups++;
    }
    return edits;
  };
  const level = (o) => (o.op === 'link' ? Math.max(...[...o.ends, o.door].map((x) => depth.get(x) ?? 0)) : depth.get(of(o))), top = (o) => topOf.get(of(o)), edits = [];
  for (const housed of [true, false]) {
    const levels = Map.groupBy(all.filter((o) => floored.has(top(o)) === housed && !goers.has(top(o))), level);
    for (const l of [...levels.keys()].sort((x, y) => x - y)) edits.push(...packed(levels.get(l), l ? top : of, l ? (housed && l === 1 ? 1 : BUILDINGS_MOST) : housed ? Infinity : THINGS_MOST));
  }
  if (goers.size) edits.push(all.filter((o) => goers.has(top(o))));
  for (const ops of edits) { const here = new Set(ops.map((o) => o.name)); for (const o of ops) if (o.op === 'link' && !here.has(o.ends[o.owner])) throw no('extend.no-undo', `a door of ${o.ends[o.owner]} would come after it, and no undo would reach it`); }
  return edits;
}
/** `ops` of `editsOf` as the world takes them: what this edit places by number, what an earlier one placed by its id (`ids`). */
export function bound(ops, ids) {
  const names = new Map(ops.filter((o) => o.name).map((o, i) => [o.name, i + 1])), ref = (r) => names.get(r) ?? ids.get(r) ?? r;
  return { names, ops: ops.map((o) => ({ ...o, ...(o.name ? { name: names.get(o.name) } : {}), ...(o.in ? { in: ref(o.in) } : {}), ...(o.node ? { node: ref(o.node) } : {}), ...(o.door ? { door: ref(o.door) } : {}), ...(o.ends ? { ends: o.ends.map(ref) } : {}), ...(o.support?.node ? { support: { ...o.support, node: ref(o.support.node) } } : {}) })) };
}

/** What the extension brought, against what it is to bring: `{ brought, as_planned, differ }`; a field that the world gave of its own is no difference. */
export function arrived(ext, live, { lift, names }) {
  const at = byOrigin(live), { file } = thingsOf(ext, live, lift, names), org = (n) => textOf(n.fields[F.ORIGIN]), by = new Map(file.nodes.map((n) => [n.id, n])), now = new Map(live.nodes.map((n) => [n.id, n])), differ = [];
  let brought = 0;
  for (const n of file.nodes.slice(2)) {
    const all = at.get(org(n)) ?? [], m = all[0], what = [];
    if (all.length !== 1) { differ.push({ kind: n.kind, origin: org(n), what: all.length ? `there ${all.length} times` : 'not there' }); continue; }
    brought++;
    if (n.kind.includes('@') ? !m.kind.startsWith(n.kind) : plain(m.kind) !== n.kind) what.push(`kind ${m.kind}`);
    if (n.parent !== 'ground' && org(now.get(m.parent)) !== org(by.get(n.parent))) what.push('parent');
    if (n.pose && !(same(n.pose.at.map(Number), m.pose.at.map(Number)) && same(n.pose.orientation.map(Number), m.pose.orientation.map(Number)))) what.push('pose');
    for (const f of Object.keys(n.fields)) if (!JSON.stringify(n.fields[f]).includes('"id"') && !same(n.fields[f], m.fields[f])) what.push(`field ${f}`);
    if (what.length) differ.push({ id: m.id, kind: n.kind, what: what.join(', ') });
  }
  return { brought, as_planned: brought - differ.filter((d) => d.id).length, to_bring: ext.nodes.length, differ };
}

/** What goes on a course of its own in the larger world (a bus, a train), and whether it does here: `{ to_go, go, stand: [{ id, kind, why }] }`. */
export function underWay(ext, live) {
  const at = byOrigin(live), all = (ext.goes ?? []).flatMap((o) => at.get(o) ?? []), stand = all.filter((n) => n.fields[F.COURSE] === undefined);
  return { to_go: ext.goes?.length ?? 0, go: all.length - stand.length, stand: stand.map((n) => ({ id: n.id, kind: plain(n.kind), why: textOf(n.fields[F.CALLS]?.map?.find(([k]) => k === 6)?.[1]) ?? 'the world has laid no course for it' })) };
}

/** Throws unless `live` came from the smaller template: its ground is of the same tiles round the same middle, larger or smaller, and one of the old
 *  things that change (its backdrop) is there, as it was or as somebody made it since. */
export function cameFrom(ext, live) {
  const { side, n, box: [x0, z0, x1, z1] } = tilesOf(groundOf(live)), [a0, b0, a1, b1] = ext.old_box ?? (() => { throw no('extend.file', 'this file was made before it said what the old ground was: make it again'); })();
  const other = (what) => no('extend.other-template', `the world ${live.world ?? ''} did not come from the smaller template: ${what}`), mid = [Math.floor((a0 + a1) / 2), Math.floor((b0 + b1) / 2)];
  if (side !== ext.tile.side || n !== ext.tile.n) throw other(`its tiles are ${side} mm with ${n} cells a side, the template's ${ext.tile.side} and ${ext.tile.n}`);
  if (mid[0] < x0 || mid[0] >= x1 || mid[1] < z0 || mid[1] >= z1) throw other('its ground lies elsewhere');
  if (ext.changed.length && !ext.changed.some((c) => live.nodes.some((n) => plain(n.kind) === c.kind && same(textOf(n.fields[F.DEF]) ?? null, c.def)))) throw other(`it has none of ${[...new Set(ext.changed.map((c) => c.kind))].join(', ')}`);
}
/** The old things that change: `[{ id, kind, field, from, to }]`; what somebody changed by hand is `kept`, one that is there already `done`. */
export function changesOf(ext, live) {
  const changes = [], kept = [];
  for (const c of ext.changed) {
    const all = live.nodes.filter((n) => plain(n.kind) === c.kind && same(textOf(n.fields[F.DEF]) ?? null, c.def)), n = all.find((x) => same(x.fields[c.field] ?? null, c.from));
    if (n) changes.push({ id: n.id, kind: c.kind, field: c.field, from: c.from, to: c.to });
    else for (const x of all) if (!same(x.fields[c.field], c.to)) kept.push({ id: x.id, kind: c.kind });
  }
  return { changes, kept };
}

/** The definitions that new things are drawn by and `live` has none of that name for: rows for its ground, where the page looks them up. */
export const looksFor = (ext, live) => { const there = new Set((groundOf(live).fields[F.LOOKS] ?? []).map(([ref]) => textOf(ref))); return (ext.looks ?? []).filter(([ref]) => !there.has(textOf(ref))); };

/** Whether anything of the extension is in `live`, whose ground was `core` and had the definitions `looks` before it came: a thing, a piece of land, a kind, a definition or its backdrop. */
export const anyOf = (ext, live, { core, looks }) => broughtBy(ext, live).length > 0 || !same(core, tilesOf(groundOf(live)).box) || live.nodes.some((n) => plain(n.kind) === 'souls:kind' && (textOf(n.fields[1]) ?? '').startsWith(`${ownOf(ext)}:`))
  || (groundOf(live).fields[F.LOOKS] ?? []).some(([ref]) => !looks.includes(textOf(ref)) && ext.looks.some(([own]) => textOf(own) === textOf(ref))) || ext.changed.some((c) => live.nodes.some((n) => plain(n.kind) === c.kind && same(textOf(n.fields[F.DEF]) ?? null, c.def) && same(n.fields[c.field] ?? null, c.to)));

/** What the extension's own kinds are named by: `<this>:road`. */
const ownOf = (ext) => ext.name.replaceAll('-', '');

/** Whether the edit `ops` is in `live`, as an answer that never came leaves it open: `{ number: id }` of what it places when all of it is there, 'none'
 *  when nothing is, null when a part is, which no edit leaves (somebody has changed it since). */
export function landed(ops, live) {
  const at = new Map(live.nodes.map((n) => [JSON.stringify(textOf(n.fields?.[F.ORIGIN])), n.id])), by = new Map(live.nodes.map((n) => [n.id, n])), names = {}, is = [];
  const kinds = new Set(live.nodes.filter((n) => plain(n.kind) === 'souls:kind').map((n) => plain(textOf(n.fields[1])))), rows = new Map();
  const has = (o) => { const k = `${o.node} ${o.field}`; if (!rows.has(k)) rows.set(k, new Set((by.get(o.node)?.fields[o.field] ?? []).map((r) => JSON.stringify(rowKey(o.field, r))))); return rows.get(k); };
  for (const o of ops) {
    if (o.op === 'place') { const id = textOf(o.fields?.[F.ORIGIN]) === null ? undefined : at.get(JSON.stringify(textOf(o.fields[F.ORIGIN]))); if (id) names[o.name] = id; is.push(!!id); }
    else if (o.op === 'rows') { const there = has(o); is.push(...o.rows.map((r) => there.has(JSON.stringify(rowKey(o.field, r))))); }
    else if (o.op === 'define') is.push(kinds.has(JSON.parse(o.entry).kind));
    else if (o.op === 'set' && typeof o.node !== 'number') is.push(same(by.get(o.node)?.fields[o.field] ?? null, o.value));
  }
  return is.length && is.every(Boolean) ? names : is.some(Boolean) ? null : 'none';
}
const rowKey = (field, r) => (field === F.TILES ? r.slice(0, 2).map(Number) : textOf(r[0]));

/** How a thing lies, as one mark: its place and turn, its line, its outline. */
const lies = (n) => createHash('sha256').update(JSON.stringify([n.pose?.at, n.pose?.orientation, n.fields[F.LINE], n.fields[F.OUTLINE]].map((v) => (Array.isArray(v) ? v.map((x) => (Array.isArray(x) ? x.map(Number) : Number(x))) : null)))).digest('hex');
/** The things of `live` that reach past the edge of its ground before any land comes, such as an area drawn wider than the ground, each with how it lies. */
export const overTheEdge = (live, core, library) => { const by = new Map(live.nodes.map((n) => [n.id, n])); return Object.fromEntries(onNewLand(live, core, library, new Set(by.keys())).map(({ id }) => [id, lies(by.get(id))])); };
/** `{ has(tile), under }`: the square out to the furthest corner of the areas of `rec.over` that lie as they did, and those areas. */
export function edgeOf(live, rec, library) {
  const as = live.nodes.filter((n) => rec.over && Object.hasOwn(rec.over, n.id) && rec.over[n.id] === lies(n)), ids = new Set(as.map((n) => n.id));
  const on = onNewLand({ ...live, nodes: [groundOf(live), ...as] }, rec.core, library, ids), at = on.flatMap((n) => n.tiles.map((t) => t.split(',').map(Number)));
  const box = at.reduce(([a, b, c, d], [x, z]) => [Math.min(a, x), Math.min(b, z), Math.max(c, x + 1), Math.max(d, z + 1)], rec.core);
  return { under: on.map(({ tiles: _, ...n }) => n), has: (t) => { const [x, z] = t.split(',').map(Number); return on.length > 0 && x >= box[0] && z >= box[1] && x < box[2] && z < box[3]; } };
}
/** The things on the ground of `live` that stand on land it has beyond `core`: `[{ id, kind, name, tiles }]`, `tiles` those beyond it that they stand on. One of
 *  `had`, that was there before the land came, may reach over the old edge as it did; it counts when its own place is beyond it. One of `over` ([`overTheEdge`])
 *  lay beyond it already: it counts only once somebody has moved or reshaped it. */
export function onNewLand(live, core, library, had = new Set(), over = {}) {
  const ground = groundOf(live), side = Number(ground.fields[F.TILE_SIZE]) / 1000, out = [];
  for (const n of live.nodes) {
    if (n.parent !== ground.id || (n.pose === undefined && !n.fields[F.LINE] && !n.fields[F.OUTLINE]) || (Object.hasOwn(over, n.id) && over[n.id] === lies(n))) continue;
    const tiles = new Set(), on = (x, z) => { const [a, b] = [x, z].map((v) => Math.floor(v / side)); if (a < core[0] || a >= core[2] || b < core[1] || b >= core[3]) tiles.add(`${a},${b}`); };
    const line = n.fields[F.LINE], outline = n.fields[F.OUTLINE], reaches = !had.has(n.id);
    for (const p of Array.isArray(line) ? line : []) on(Number(p[0]) / 1000, Number(p[1]) / 1000);
    if (Array.isArray(outline)) { // a corner on a tile's edge touches the next tile, as in the engine, and is not on it
      const mid = [0, 1].map((k) => { const all = outline.map((p) => Number(p[k])); return (Math.min(...all) + Math.max(...all)) / 2; });
      for (const p of outline) on(...[0, 1].map((k) => (Number(p[k]) + Math.sign(mid[k] - Number(p[k])) / 1000) / 1000));
    }
    if (n.pose && !line && !outline) on(Number(n.pose.at[0]) / 1e6, Number(n.pose.at[2]) / 1e6);
    if (reaches) for (const [x, z, hx, hz, yaw] of covers(n, library)) { // its boxes, walked through in steps shorter than a tile
      const [i, j] = [hx, hz].map((h) => Math.max(1, Math.ceil((4 * h) / side)));
      for (let a = -i; a <= i; a++) for (let b = -j; b <= j; b++) { const u = (a / i) * hx, v = (b / j) * hz; on(x + u * Math.cos(yaw) + v * Math.sin(yaw), z + v * Math.cos(yaw) - u * Math.sin(yaw)); }
    }
    if (reaches && Array.isArray(outline)) { // the tiles in the middle of an area
      const o = outline.map((p) => p.map(Number)), box = [0, 1].flatMap((k) => [Math.min(...o.map((p) => p[k])), Math.max(...o.map((p) => p[k]))].map((v) => Math.floor(v / 1000 / side)));
      for (let a = box[0]; a <= box[1]; a++) for (let b = box[2]; b <= box[3]; b++) if (within(o, (a + 0.5) * side * 1000, (b + 0.5) * side * 1000)) on((a + 0.5) * side, (b + 0.5) * side);
    }
    if (tiles.size) out.push({ id: n.id, kind: plain(n.kind), ...nameOf(live, n), tiles: [...tiles] });
  }
  return out;
}
const short = (v) => createHash('sha256').update(JSON.stringify(v)).digest('hex').slice(0, 12);
/** What tells whether somebody has changed a thing: `[where it is, what it is made of, the rest]`, each in a few letters. `of` is the extension's own node. The rest is
 *  what only the world can tell once the thing is there: its words, which it names by an id, and what its kind gave it. Where a thing on a course is changes by itself. */
function sealOf(ext, of, { parent, pose, fields }) {
  const named = (k) => namesNode(of.fields[k]) || (of.fields[k] === undefined && WORLD_GIVES.includes(k)), keys = [...new Set([...Object.keys(of.fields).map(Number), ...MADE])].filter((k) => !WORLDS_OWN.includes(k)).sort((a, b) => a - b), read = (some) => short(some.map((k) => fields[k] ?? null));
  return [short([parent, (ext.goes ?? []).includes(textOf(of.fields[F.ORIGIN])) || !pose ? null : [pose.at.map(Number), pose.orientation.map(Number)]]), read(keys.filter((k) => !named(k))), read(keys.filter(named))];
}
/** How each thing that the extension brought stands in `live`, by its id. */
export function sealsOf(ext, live) {
  const at = byOrigin(live), out = {};
  for (const n of ext.nodes) for (const m of at.get(textOf(n.fields[F.ORIGIN])) ?? []) out[m.id] = sealOf(ext, n, m);
  return out;
}
/** The same for what the edit `ops` placed, by the ids `names` of its answer, as it was sent: whoever changes one while the rest still goes in has changed it. `file` is `thingsOf`'s. */
export function sealsSent(ext, file, ops, names) {
  const at = byOrigin(file), of = byOrigin(ext), out = {};
  for (const o of ops) {
    const origin = o.op === 'place' ? textOf(o.fields?.[F.ORIGIN]) : null, [n] = at.get(origin) ?? []; if (!n || !names[o.name]) continue;
    out[names[o.name]] = sealOf(ext, of.get(origin)[0], { ...n, parent: names[o.in] ?? o.in }).slice(0, 2);
  }
  return out;
}
/**
 * What of the extension stands in `live` and why it stays: `{ free, stays }`. `free`: the things that nobody has changed since (`seals`, as they
 * were sent, and as `sealsOf` gave them when it was whole; null where that is not known) and that nothing of anybody else's is in, on or joined to. `stays`: the others, `[{ id, kind, name,
 * why, with }]`, `with` what else is in or on it.
 */
export function heldIn(ext, live, seals = null) {
  const mine = broughtBy(ext, live), own = new Set(mine.map((n) => n.id)), by = new Map(live.nodes.map((n) => [n.id, n])), now = seals && sealsOf(ext, live), why = new Map();
  const say = (n) => ({ id: n.id, kind: plain(n.kind), ...nameOf(live, n) });
  for (const n of mine) { const a = seals?.[n.id], b = now?.[n.id]; if (a && b && a.some((x, k) => x !== b[k])) why.set(n.id, { why: a[0] !== b[0] ? 'somebody moved it' : 'somebody changed it' }); }
  const holds = (id, what) => { for (let at = id; own.has(at); at = by.get(at).parent) { const w = why.get(at) ?? { why: 'something else is in or on it' }; w.with ??= []; if (!w.with.some((x) => x.id === what.id)) w.with.push(say(what)); why.set(at, w); } };
  for (const n of live.nodes) {
    if (own.has(n.id)) { if (why.get(n.id)?.why.startsWith('somebody') && own.has(n.parent)) holds(n.parent, n); }
    else for (const at of new Set([n.parent, n.pose?.support?.node])) if (own.has(at)) holds(at, n);
    for (const l of n.links ?? []) if (l.ends.some((e) => own.has(e)) && l.ends.some((e) => !own.has(e) && by.get(e) !== undefined && e !== groundOf(live).id)) for (const e of l.ends) if (own.has(e)) holds(e, by.get(l.ends.find((x) => !own.has(x))));
  }
  return { free: mine.filter((n) => !why.has(n.id)), stays: mine.filter((n) => why.has(n.id)).map((n) => ({ ...say(n), ...why.get(n.id) })) };
}
/** `{ name }` that a thing of the export goes by, when it has one. */
export const nameOf = (live, n) => { const w = live.names?.[n.id] ?? live.words?.[n.fields?.[F.NAME]?.map?.[0]?.[1]?.id]; return typeof w === 'string' ? { name: w } : {}; };

/** The new things as a file the client's import takes (`creator/genesis.mjs` importOf), for `live`; `lift` from `landOf`.
 *  What has its geometry in the world's own frame (a road, an area) stands at the origin and is not lifted. */
export function thingsOf(ext, live, lift, names = new Map()) {
  const root = rootOf(live), ground = groundOf(live);
  const raised = (n) => {
    if (n.parent !== 'ground' || !n.pose || n.fields[F.LINE] !== undefined || n.fields[F.OUTLINE] !== undefined) return n;
    const [x, y, z] = n.pose.at.map(Number), by = lift(x, z);
    return by ? { ...n, pose: { ...n.pose, at: [x, y + by, z] } } : n;
  };
  const top = (id, n, parent) => ({ id, kind: n.kind, parent, fields: {} });
  // A thing of a kind of the extension's own borrows the library's entry by name, so a bus finds the road it goes along and a house its rooms. It stands as its
  // kind's bounds unless it says itself that nothing of it is solid: a pier or a road is written at the world's middle, and would stand there as an unseen box.
  const kinded = (n) => { const own = names.get(n.kind); return !own ? n : { ...n, kind: own, ...(own.includes('@') ? {} : { fields: { ...n.fields, [F.BORROWS]: n.fields[F.BORROWS] ?? n.kind, [F.SOLIDS]: n.fields[F.SOLIDS] ?? [] } }) }; };
  const file = { format: 'souls-world/1', nodes: [top('root', root, null), top('ground', ground, 'root'), ...ext.nodes.map(raised).map(kinded)], words: ext.words };
  // a target with nothing in it but the ground: so nothing of the running world can be taken for a new thing
  const target = { nodes: [{ ...top(root.id, root, null) }, { ...top(ground.id, ground, root.id) }] };
  return { file, target };
}

// --- what stands in the way -----------------------------------------------------------------------------------------

const seenAs = (n) => createHash('sha256').update(lookOf(n)).digest('hex').slice(0, 16);
/** What a node covers on the ground, as turned boxes `[x, z, half x, half z, yaw]` in metres: its solids (field 12), else its
 *  kind's bounds (`library`: plain kind -> entry), or the pieces of its line at its width. */
function covers(n, library) {
  const line = n.fields[F.LINE], width = Number(n.fields[F.LINE_WIDTH] ?? 0) / 1000;
  if (Array.isArray(line)) return width ? line.slice(1).map((b, k) => { const a = line[k], dx = (b[0] - a[0]) / 1000, dz = (b[1] - a[1]) / 1000; return [(a[0] + b[0]) / 2000, (a[1] + b[1]) / 2000, width / 2, Math.hypot(dx, dz) / 2, Math.atan2(dx, dz)]; }) : [];
  if (!n.pose || n.fields[F.OUTLINE] !== undefined) return [];
  const [x, , z] = n.pose.at.map((v) => Number(v) / 1e6), [w, , y] = n.pose.orientation.map(Number), yaw = 2 * Math.atan2(y, w), s = Number(n.fields[F.SCALE] ?? 1e6) / 1e6, b = library.get(plain(n.kind))?.geometry?.bounds_mm;
  const own = n.fields[F.SOLIDS]?.map((q) => q.map((v) => Number(v) / 1000)) ?? (b ? [[0, 0, b[0] / 2000, b[2] / 2000, 0]] : []);
  return own.map(([cx, cz, hx, hz, a]) => [x + s * (cx * Math.cos(yaw) + cz * Math.sin(yaw)), z + s * (cz * Math.cos(yaw) - cx * Math.sin(yaw)), s * hx, s * hz, yaw + (a * Math.PI) / 180]);
}
const meet = (a, b) => {
  const axes = (r) => [[Math.cos(r[4]), -Math.sin(r[4])], [Math.sin(r[4]), Math.cos(r[4])]], d = [b[0] - a[0], b[1] - a[1]], all = [...axes(a), ...axes(b)];
  const reach = (r, ax) => { const [u, v] = axes(r); return r[2] * Math.abs(u[0] * ax[0] + u[1] * ax[1]) + r[3] * Math.abs(v[0] * ax[0] + v[1] * ax[1]); };
  return all.every((ax) => Math.abs(d[0] * ax[0] + d[1] * ax[1]) < reach(a, ax) + reach(b, ax));
};
const within = (o, x, z) => o.reduce((c, [ax, az], k) => { const [bx, bz] = o[(k + 1) % o.length]; return (az > z) !== (bz > z) && x < ((bx - ax) * (z - az)) / (bz - az) + ax ? !c : c; }, false);
/** The pairs `[new, old]` of tops of the ground whose footprints meet, a water's by its outline. */
function crossing(news, olds, library) {
  const out = [], old = olds.map((n) => [n, n.fields[F.LINE] ? [] : covers(n, library)]).filter(([, c]) => c.length);
  for (const n of news) {
    const mine = covers(n, library), water = n.fields[F.WATER] !== undefined && n.fields[F.DEF] ? n.fields[F.OUTLINE] : null;
    if (!mine.length && !water) continue;
    for (const [o, c] of old) if (c.some((b) => mine.some((a) => meet(a, b)) || (water && within(water, b[0] * 1000, b[1] * 1000)))) out.push([n, o]);
  }
  return out;
}
/** What somebody put in the running world where the extension would build: `[{ id, kind, at, by }]`. What stands so in the template too is left out. */
export function inTheWay(ext, live, library) {
  const known = new Set(ext.beside), g = groundOf(live), mine = new Set(ext.nodes.map((n) => textOf(n.fields[F.ORIGIN])));
  return crossing(ext.nodes.filter((n) => n.parent === 'ground'), live.nodes.filter((n) => n.parent === g.id && !mine.has(textOf(n.fields[F.ORIGIN]) ?? '')), library).filter(([, o]) => !known.has(seenAs(o)))
    .map(([n, o]) => ({ id: o.id, kind: plain(o.kind), at: [0, 2].map((k) => Math.round(Number(o.pose.at[k]) / 1e5) / 10), by: ext.words[n.fields[F.NAME]?.map?.[0]?.[1]?.id] ?? n.kind }));
}

/** Throws unless `ops` leave alone all that was there: they may add tiles the ground has not, and looks (`looks` null: it has none at all, so they
 *  may set them), set what is listed in `changes`, place things on the ground or in things of this run (`made`), and link those. */
export function guard(ops, { ground, tiles, looks = new Set(), changes, made }) {
  const names = new Set(ops.filter((o) => o.op === 'place').map((o) => o.name)), mine = (id) => names.has(id) || made.has(id);
  const stop = (o, what) => { throw no('extend.touches', `${o.op} would touch ${what}, which was there and is not on the list: nothing of this edit is sent`); };
  for (const o of ops) {
    if (o.op === 'rows' && o.node === ground && o.field === F.TILES) { const old = o.rows.find(([x, z]) => tiles.has(`${x},${z}`)); if (old) stop(o, `the ground's tile ${old[0]},${old[1]}`); }
    else if (o.op === 'rows' && o.node === ground && o.field === F.LOOKS) { const old = o.rows.find(([ref]) => looks?.has(textOf(ref))); if (old) stop(o, `what the world draws ${textOf(old[0])} by`); }
    else if (o.op === 'set' && o.node === ground && o.field === F.LOOKS && looks === null) continue;
    else if (o.op === 'set') { if (!mine(o.node) && !changes.some((c) => c.id === o.node && c.field === o.field && (same(c.to, o.value) || same(c.from, o.value)))) stop(o, `${o.node} (field ${o.field})`); }
    else if (o.op === 'define') continue; // a kind of the extension's own: nothing in the world is of it yet
    else if (o.op === 'place') { if (o.in !== ground && !mine(o.in)) stop(o, o.in); }
    else if (o.op === 'link') { if (!mine(o.ends[o.owner]) || o.ends.some((e) => e !== ground && !mine(e)) || (o.door && !mine(o.door))) stop(o, o.ends.join(' or ')); }
    else stop(o, o.node ?? 'something');
  }
  return ops;
}

/** What a value is as the world keeps it: its one byte form (`v2/docs/encoding.md`), for the whole numbers, names, bytes and lists that rows are made of. */
function encoded(v) {
  const head = (kind, n) => { const k = kind << 5; if (n < 24) return Buffer.from([k | n]); const [mark, size] = n < 0x100 ? [24, 1] : n < 0x10000 ? [25, 2] : [26, 4], b = Buffer.alloc(1 + size); b[0] = k | mark; b.writeUIntBE(n, 1, size); return b; };
  if (Array.isArray(v)) return Buffer.concat([head(4, v.length), ...v.map(encoded)]);
  if (typeof v?.hex === 'string') { const b = Buffer.from(v.hex, 'hex'); return Buffer.concat([head(2, b.length), b]); }
  if (typeof v === 'string') { const b = Buffer.from(v, 'latin1'); return Buffer.concat([head(3, b.length), b]); }
  const n = Number(v); if (!Number.isInteger(n) || n >= 2 ** 32 || n < -(2 ** 32)) throw no('extend.row', `${JSON.stringify(v)} is in no row`);
  return n < 0 ? head(1, -1 - n) : head(0, n);
}
/** The hash that a whole row is known by (`replica::edit::row_hash`). */
export const rowHash = (row) => createHash('sha256').update(encoded(row)).digest('hex');
/** What a row of the ground's tiles or looks goes by: its place, or its name. */
export const rowName = (field, r) => (field === F.TILES ? `${r[0]},${r[1]}` : textOf(r[0]));
/** The rows that `ops` put into the ground's tiles and looks, by name with their hashes: what `back` knows them by. */
export function laidBy(ops) {
  const rows = ops.filter((o) => [F.TILES, F.LOOKS].includes(o.field) && ['rows', 'set'].includes(o.op)).flatMap((o) => (o.op === 'rows' ? o.rows : o.value).map((r) => [rowName(o.field, r), rowHash(r)]));
  return Object.fromEntries(rows);
}
/** The operation that takes `rows` out of a field of the ground: each only while it is exactly this row. */
export const rowsOut = (ground, field, rows) => ({ op: 'rows-out', node: ground, field, rows: rows.map((r) => [r[0], r[1], { hex: rowHash(r) }]) });

/**
 * What of the land that `rec` holds goes from `live`, and what stays: `{ pieces, stays }`. `pieces`: the land's edits, the last that was laid first, each
 * `{ step, rows }` with its tiles as they are. They go down to the first with a tile that something stands on, that somebody has shaped since, or that somebody's own
 * land lies against; that one stays with all within it, so nothing is left on an island. `stays`: `{ tiles, under, shaped, beside }`, null when all goes.
 * `edge`: `{ tiles, under }`, what never goes: the square out to where the old areas of `rec.over` reach, since a world lets no ground go that a thing's corner is over.
 */
export function landToGo(live, rec, library) {
  const ground = groundOf(live), at = new Map(ground.fields[F.TILES].map((r) => [rowName(F.TILES, r), r])), [x0, z0, x1, z1] = rec.core;
  const all = rec.edits.filter((e) => e.tiles?.length && e.state !== 'undone').toReversed().map((e) => ({ ...e, tiles: e.tiles.filter((t) => at.has(t)) })), mine = new Set(all.flatMap((e) => e.tiles));
  const wide = edgeOf(live, rec, library), laid = all.map((e) => ({ ...e, tiles: e.tiles.filter((t) => !wide.has(t)) })).filter((e) => e.tiles.length), kept = [...mine].filter((t) => wide.has(t));
  const theirs = new Set([...at.keys()].filter((t) => { const [x, z] = t.split(',').map(Number); return !mine.has(t) && (x < x0 || x >= x1 || z < z0 || z >= z1); }));
  const under = onNewLand(live, rec.core, library, new Set(rec.had), rec.over), held = new Set(under.flatMap((n) => n.tiles)), shaped = (e, t) => rowHash(at.get(t)) !== e.laid?.[t];
  const beside = (t) => { const [x, z] = t.split(',').map(Number); return [[1, 0], [-1, 0], [0, 1], [0, -1]].some(([a, b]) => theirs.has(`${x + a},${z + b}`)); };
  const k = laid.findIndex((e) => e.tiles.some((t) => held.has(t) || shaped(e, t) || beside(t))), stay = k < 0 ? [] : laid.slice(k), tiles = stay.flatMap((e) => e.tiles), some = new Set(tiles);
  return {
    pieces: (k < 0 ? laid : laid.slice(0, k)).map((e) => ({ step: e.step, rows: e.tiles.map((t) => at.get(t)) })),
    stays: stay.length ? { tiles: tiles.length, under: under.filter((n) => n.tiles.some((t) => some.has(t))).map(({ tiles: _, ...n }) => n), shaped: stay.flatMap((e) => (e.laid ? e.tiles.filter((t) => shaped(e, t)) : [])), beside: tiles.filter(beside), ...(stay.some((e) => !e.laid) ? { not_known: 'what was laid there: the record is of an earlier version of this tool' } : {}) } : null,
    edge: kept.length ? { tiles: kept.length, under: wide.under } : null,
  };
}
/** The definitions that `rec` holds, as they were laid, and that no thing of `live` is drawn by. */
export function looksToGo(live, rec) {
  const laid = Object.assign({}, ...rec.edits.filter((e) => e.state !== 'undone').map((e) => e.laid ?? {})), used = new Set(live.nodes.map((n) => textOf(n.fields?.[F.DEF])));
  return (groundOf(live).fields[F.LOOKS] ?? []).filter((r) => laid[textOf(r[0])] === rowHash(r) && !used.has(textOf(r[0])));
}
/** The records of the extension's own kinds that no thing of `live` is of. */
export function kindsToGo(ext, live) {
  const used = new Set(live.nodes.map((n) => plain(n.kind)));
  return live.nodes.filter((n) => plain(n.kind) === 'souls:kind' && ((k) => k.startsWith(`${ownOf(ext)}:`) && !used.has(k))(plain(textOf(n.fields[1]) ?? '')));
}

/** The land's edits: whole rows, as many as fit. */
export function landEdits(ground, rows, most = LAND_BYTES) {
  const edits = []; let now = [], bytes = 0;
  for (const r of rows) { const b = (r[2].hex.length + r[3].hex.length) / 2 + 16; if (bytes + b > most) { edits.push(now); now = []; bytes = 0; } now.push(r); bytes += b; }
  if (now.length) edits.push(now);
  return edits.map((r) => [{ op: 'rows', node: ground, field: F.TILES, rows: r }]);
}
