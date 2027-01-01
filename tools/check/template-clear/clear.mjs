#!/usr/bin/env node
// Where a world template lays something where it can't lie (#10061). From the template's exported facts
// (v2/tools/import-eden/export) and how big each kind is drawn; no world runs, and no kind is named here. Whether a
// thing is a path, a building or a post is read from what it has: a path is a walked strip on the ground, a building
// has rooms and walls round them, a surface is what other things stand on.
//
//   node tools/check/template-clear/clear.mjs [template] [--facts <file>] [--all | --write]     every template when none is named
//
// It prints what is not in known.json (`--all`: everything) and exits 1 when there is any, or when a known fault is
// gone and its line still stands. `--write` writes known.json anew: only to take lines out, or for a fault that is
// meant so (its `why` is kept).
import {execFileSync} from 'node:child_process';
import {mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {isMain} from '../../lib/is-main.mjs';

const root = resolve(fileURLToPath(new URL('../../..', import.meta.url)));
export const KNOWN = join(root, 'tools/check/template-clear/known.json');

/** Kept proofs of old worlds, never the start of a new one. */
const OLD = ['mars-two-upgrade-e6613f11', 'unified-mars-live-proof-20261027'];
export const templates = () => readdirSync(join(root, 'worlds/templates')).filter((f) => f.endsWith('.json') && !OLD.includes(f.slice(0, -5))).sort().map((f) => f.slice(0, -5));
const mapOf = (t) => `content/worlds/${t.startsWith('mars') ? 'mars' : t.startsWith('littlemartians') ? 'little-martians' : 'eden'}/map.json`;

/** From here on it is a fault, metres. */
export const LIMITS = {
  building: 0.3, // as wide a part of a path, inside a building's walls
  inPath: 0.3, // how far a thing reaches in from the path's edge
  inThing: 0.3, // one outline into another
  water: 0.1, // a path's ground under the water's level
  floor: 0.15, // ground over a building's floor
  below: 0.15, // a thing's foot under the top it stands on
  step: 0.15, overlap: 0.5, // between two pieces of one surface
  end: 2, // a path's end from the nearest thing it could lead to
  over: 0.3, // what lies on the ground, over dry ground that falls away under it
  plot: 0.3, // as wide a part of a path, on a bed or a playing court
  body: 0.34, // half a standing body's width with its clearance (v2/crates/sim/src/ground, HUMAN_RADIUS + MARGIN)
};

// --- Plan geometry, metres (x, z); a box is {x, z, hx, hz, a, y0, y1} ------------------------------------------------
const turn = (a, u, v) => [u * Math.cos(a) + v * Math.sin(a), -u * Math.sin(a) + v * Math.cos(a)];
export const corners = (b) => [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([u, v]) => { const [x, z] = turn(b.a, u * b.hx, v * b.hz); return [b.x + x, b.z + z]; });
const bounds = (p) => [Math.min(...p.map((q) => q[0])), Math.min(...p.map((q) => q[1])), Math.max(...p.map((q) => q[0])), Math.max(...p.map((q) => q[1]))];
const meet = (a, b, m = 0) => a[0] < b[2] + m && b[0] < a[2] + m && a[1] < b[3] + m && b[1] < a[3] + m;
export function inside(p, x, z) {
  let r = false;
  for (let i = 0, j = p.length - 1; i < p.length; j = i++) if ((p[i][1] > z) !== (p[j][1] > z) && x < ((p[j][0] - p[i][0]) * (z - p[i][1])) / (p[j][1] - p[i][1]) + p[i][0]) r = !r;
  return r;
}
function toEdge(p, x, z) {
  let m = Infinity;
  for (let i = 0, j = p.length - 1; i < p.length; j = i++) {
    const [ax, az] = p[j], dx = p[i][0] - ax, dz = p[i][1] - az, l = dx * dx + dz * dz;
    const u = l ? Math.max(0, Math.min(1, ((x - ax) * dx + (z - az) * dz) / l)) : 0;
    m = Math.min(m, Math.hypot(x - ax - dx * u, z - az - dz * u));
  }
  return m;
}
/** How far two boxes reach into each other in the plan, 0 when apart. */
export function into(a, b) {
  let best = Infinity;
  for (const q of [a, b]) for (const [u, v] of [[1, 0], [0, 1]]) {
    const [ax, az] = turn(q.a, u, v);
    const reach = [a, b].reduce((r, w) => { const [cx, cz] = turn(w.a, 1, 0), [sx, sz] = turn(w.a, 0, 1); return r + w.hx * Math.abs(ax * cx + az * cz) + w.hz * Math.abs(ax * sx + az * sz); }, 0);
    best = Math.min(best, reach - Math.abs((b.x - a.x) * ax + (b.z - a.z) * az));
  }
  return Math.max(0, best);
}

// --- The facts, read as metres ----------------------------------------------------------------------------------------
export function groundOf(g) {
  const tiles = new Map(g.tiles.map((t) => { const b = Buffer.from(t.heights, 'base64'); return [`${t.tx},${t.tz}`, new Int32Array(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength))]; }));
  const M = g.tileM;
  return (x, z) => {
    const i = Math.floor(x / M), j = Math.floor(z / M), h = tiles.get(`${i},${j}`);
    if (!h) return 0;
    const n = Math.round(Math.sqrt(h.length)), st = n === M + 1 ? 1 : M / n, u = (x - i * M) / st, v = (z - j * M) / st;
    const a = Math.min(Math.floor(u), n - 2), b = Math.min(Math.floor(v), n - 2), p = u - a, q = v - b;
    return ((h[b * n + a] * (1 - p) + h[b * n + a + 1] * p) * (1 - q) + (h[(b + 1) * n + a] * (1 - p) + h[(b + 1) * n + a + 1] * p) * q) / 1000;
  };
}

/** One solid part `b` of the thing `t`, as it stands in the world. */
export function boxOf(t, b, ground) {
  const [X, Y, Z, W] = t.world, a = (W / 1000) * (Math.PI / 180), [u, v] = turn(a, b[0], b[1]), x = (X + u) / 1000, z = (Z + v) / 1000, y = t.worldShape ? (b[8] ? 0 : ground(x, z)) : Y / 1000;
  return { x, z, hx: b[2] / 1000, hz: b[3] / 1000, a: a + (b[4] / 1000) * (Math.PI / 180), y0: y + b[5] / 1000, y1: y + b[6] / 1000 };
}

/** Everything of `facts` that lies where it can't. `sizes`: each thing's drawn size by its id, [across, up, along] in metres. */
export function wrong(facts, sizes = new Map()) {
  const ground = groundOf(facts.ground), kind = new Map(facts.kinds.map((k) => [k.ref, k])), byId = new Map(facts.things.map((t) => [t.id, t]));
  const out = [], say = (rule, t, by, x, z, m) => out.push({ rule, thing: t.name, ...(by ? { by: by.name } : {}), at: [+x.toFixed(1), +z.toFixed(1)], m: +m.toFixed(2) });
  const things = facts.things.map((t) => {
    const [X, Y, Z, W] = t.world, a = (W / 1000) * (Math.PI / 180), s = (t.scale_ppm ?? 1e6) / 1e6;
    const at = ([x, z]) => { const [u, v] = turn(a, x, z); return [(X + u) / 1000, (Z + v) / 1000]; };
    const boxes = (t.solids ?? []).map((b) => boxOf(t, b, ground));
    const floors = (t.floors ?? []).map((f) => ({ ...f, p: f.polygon.map(at), up: f.y / 1000, abs: !!f.abs }));
    const size = sizes.get(t.id), k = kind.get(t.ref);
    let top = t; while (top.parent && byId.has(top.parent)) top = byId.get(top.parent);
    return { ...t, a, x: X / 1000, y: Y / 1000, z: Z / 1000, boxes, floors, top, layer: k?.layer, door: !!k?.door, point: k?.form === 'point', area: t.shape?.area?.map(([x, z]) => [x / 1000, z / 1000]), line: t.shape?.path?.map(([x, z]) => [x / 1000, z / 1000]),
      size: size && [size[0] * s, size[1] * s, size[2] * s] };
  });
  const rooms = things.filter((t) => t.rooms?.length && !t.worldShape).map((t) => {
    const p = t.floors.filter((f) => f.level === 0).map((f) => f.p), y = t.y + Math.min(...t.floors.filter((f) => f.level === 0).map((f) => f.up));
    // walls: what stands on the ground floor and is higher than one can step over; posts alone leave a building open
    const walls = t.boxes.filter((b) => b.y0 < y + 0.3 && b.y1 > y + 0.8), round = p.reduce((n, q) => n + q.reduce((m, c, i) => m + Math.hypot(c[0] - q[(i + 1) % q.length][0], c[1] - q[(i + 1) % q.length][1]), 0), 0);
    return { t, p, y, box: p.length ? bounds(p.flat()) : null, closed: walls.reduce((n, b) => n + 2 * Math.max(b.hx, b.hz), 0) > 0.3 * round };
  }).filter((r) => r.box);
  const housed = new Set(rooms.map((r) => r.t.id)), indoors = (t) => t.top.id !== t.id && housed.has(t.top.id);
  const open = things.filter((t) => !indoors(t) && !housed.has(t.id));
  const waters = things.filter((t) => t.water && t.area).map((t) => ({ t, p: t.area, level: t.water.level / 1000 }));
  const paths = things.filter((t) => t.worldShape && t.line && !t.water && t.floors.length && !t.boxes.length && t.floors.every((f) => !f.abs && f.up <= 0.15));
  // Ground meant for something else than walking over: what is planted, and what is played on.
  const plots = things.filter((t) => t.worldShape && t.floors.some((f) => /^(garden-bed|pitch)/.test(f.tag ?? ''))).flatMap((t) => t.floors.map((f) => ({ t, p: f.p, box: bounds(f.p) })));
  const surfaces = things.filter((t) => t.layer === 'surface' && t.point && t.size && t.size[1] > 0.2 && !indoors(t)).map((t) => ({ t, box: { x: t.x, z: t.z, hx: t.size[0] / 2, hz: t.size[2] / 2, a: t.a }, top: t.y + t.size[1] }));
  const onSurface = new Set();

  // A thing on a surface stands on its top, not in it.
  for (const t of open) {
    if (!t.point || t.layer === 'surface' || !t.boxes.length) continue;
    const s = surfaces.find((q) => q.t.id !== t.id && inside(corners(q.box), t.x, t.z) && t.y < q.top + 0.3 && t.y > q.t.y - 1);
    if (!s) continue;
    onSurface.add(t.id);
    if (s.top - t.y > LIMITS.below) say('below the surface', t, s.t, t.x, t.z, s.top - t.y);
  }
  // Two pieces of one surface meet end to end: not in each other, and with no step.
  surfaces.forEach((p, i) => surfaces.slice(i + 1).forEach((q) => {
    if (p.t.ref !== q.t.ref || Math.hypot(p.t.x - q.t.x, p.t.z - q.t.z) > 12) return;
    const d = into({ ...p.box, hz: p.box.hz + 0.2 }, { ...q.box, hz: q.box.hz + 0.2 }) - 0.4, step = Math.abs(p.top - q.top);
    if (d <= -0.4) return;
    if (d > LIMITS.overlap) say('surfaces in each other', q.t, p.t, q.t.x, q.t.z, d);
    if (step > LIMITS.step) say('a step between surfaces', q.t, p.t, q.t.x, q.t.z, step);
  }));

  // What lies on the ground (a path, a lawn) is one flat top: where the ground falls away it hangs in the air (#10448).
  for (const t of things) {
    if (!t.worldShape || t.water || t.boxes.length || !t.floors.length || t.floors.some((f) => f.abs || f.up > 0.15)) continue;
    let most = 0, at = null;
    for (const { p: q, up } of t.floors) {
      const [x0, z0, x1, z1] = bounds(q);
      for (let x = x0 + 0.25; x < x1; x += 0.5) for (let z = z0 + 0.25; z < z1; z += 0.5) {
        const h = ground(x, z);
        if (up - h > Math.max(most, LIMITS.over) && inside(q, x, z) && !waters.some((w) => h < w.level && inside(w.p, x, z))) { most = up - h; at = [x, z]; }
      }
    }
    if (at) say('over the ground', t, null, ...at, most);
  }

  for (const p of paths) for (const { p: q } of p.floors) {
    // the strip as rows across it: its two sides run along the outline, there and back
    const n = q.length >> 1, rows = [];
    for (let i = 0; i + 1 < n; i++) {
      const [a, b, c, d] = [q[i], q[q.length - 1 - i], q[i + 1], q[q.length - 2 - i]], k = Math.max(1, Math.ceil(Math.hypot(c[0] - a[0], c[1] - a[1]) / 0.25));
      for (let j = 0; j < k; j++) { const u = j / k; rows.push([[a[0] + (c[0] - a[0]) * u, a[1] + (c[1] - a[1]) * u], [b[0] + (d[0] - b[0]) * u, b[1] + (d[1] - b[1]) * u]]); }
    }
    const box = bounds(q);
    for (const r of rooms) {
      if (!r.closed || !meet(box, r.box)) continue;
      let most = 0, at = null, long = 0;
      for (const [a, b] of rows) {
        const w = Math.hypot(b[0] - a[0], b[1] - a[1]), k = Math.max(2, Math.ceil(w / 0.1)); let inn = 0, x = 0, z = 0;
        for (let j = 0; j <= k; j++) { const X = a[0] + ((b[0] - a[0]) * j) / k, Z = a[1] + ((b[1] - a[1]) * j) / k; if (r.p.some((f) => inside(f, X, Z))) { inn++; x += X; z += Z; } }
        if (inn) long++;
        if ((inn * w) / (k + 1) > most) { most = (inn * w) / (k + 1); at = [x / inn, z / inn]; }
      }
      if (most > LIMITS.building && long > 1) say('path in a building', p, r.t, ...at, most);
    }
    for (const r of plots) {
      if (!meet(box, r.box)) continue;
      let most = 0, at = null;
      for (const [a, b] of rows) {
        const w = Math.hypot(b[0] - a[0], b[1] - a[1]), k = Math.max(2, Math.ceil(w / 0.1)); let inn = 0, x = 0, z = 0;
        for (let j = 0; j <= k; j++) { const X = a[0] + ((b[0] - a[0]) * j) / k, Z = a[1] + ((b[1] - a[1]) * j) / k; if (inside(r.p, X, Z)) { inn++; x += X; z += Z; } }
        if ((inn * w) / (k + 1) > most) { most = (inn * w) / (k + 1); at = [x / inn, z / inn]; }
      }
      if (most > LIMITS.plot) say('path over a plot', p, r.t, ...at, most);
    }
    // A thing on the middle of the path, where no body gets past it within the path's width.
    for (const t of open) {
      if (!t.point || t.door || onSurface.has(t.id) || t.layer === 'surface') continue;
      const solid = t.boxes.filter((b) => { const g = ground(b.x, b.z); return b.y0 - g <= 1.8 && b.y1 - g >= 0.22 && meet(box, bounds(corners(b)), LIMITS.body); });
      if (!solid.length) continue;
      const off = (x, z) => Math.min(...solid.map((b) => { const [u, v] = turn(-b.a, x - b.x, z - b.z); return Math.hypot(Math.max(0, Math.abs(u) - b.hx), Math.max(0, Math.abs(v) - b.hz)); }));
      const across = ([a, b]) => { const k = 2 * Math.max(2, Math.ceil(Math.hypot(b[0] - a[0], b[1] - a[1]) / 0.2)); for (let j = 0; j <= k; j++) if (off(a[0] + ((b[0] - a[0]) * j) / k, a[1] + ((b[1] - a[1]) * j) / k) >= (j * 2 === k ? 0.01 : LIMITS.body)) return false; return true; };
      // a path may end at what it leads to
      const middle = ([a, b]) => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2], ends = [middle(rows[0]), middle(rows.at(-1))];
      const shut = rows.filter(across).map(middle).filter((m) => ends.every((e) => Math.hypot(m[0] - e[0], m[1] - e[1]) > LIMITS.end));
      if (shut.length) say('across a path', t, p, ...shut[shut.length >> 1], shut.length * 0.25);
    }
    for (const w of waters) {
      let deep = 0, at = null;
      for (const [a, b] of rows) { const x = (a[0] + b[0]) / 2, z = (a[1] + b[1]) / 2; if (inside(w.p, x, z) && w.level - ground(x, z) > deep) { deep = w.level - ground(x, z); at = [x, z]; } }
      if (deep > LIMITS.water) say('path under water', p, w.t, ...at, deep);
    }
    for (const t of open) {
      if (!t.point || t.door || onSurface.has(t.id) || t.layer === 'surface') continue;
      let most = 0, at = null;
      for (const b of t.boxes) {
        const g = ground(b.x, b.z);
        if (b.y0 - g > 1.8 || b.y1 - g < 0.15 || !meet(box, bounds(corners(b)))) continue;
        for (const u of [-1, -0.5, 0, 0.5, 1]) for (const v of [-1, -0.5, 0, 0.5, 1]) {
          const [dx, dz] = turn(b.a, u * b.hx, v * b.hz), x = b.x + dx, z = b.z + dz;
          if (inside(q, x, z)) { const d = toEdge(q, x, z); if (d > most) { most = d; at = [x, z]; } }
        }
      }
      if (most > LIMITS.inPath) say('in a path', t, p, ...at, most);
    }
  }

  // No two gates of a wall or a fence stand in one another.
  const gates = things.filter((t) => t.worldShape && t.line).flatMap((t) => (t.openings ?? []).map((o) => ({ t, b: { x: o.at[0] / 1000, z: o.at[1] / 1000, hx: o.width / 2000, hz: 0.1, a: (o.yaw / 1000) * (Math.PI / 180) } })));
  gates.forEach((g, i) => gates.slice(i + 1).forEach((h) => { const d = into(g.b, h.b); if (d > 0.05) say('gate in a gate', h.t, g.t, h.b.x, h.b.z, d); }));

  // A thing's own outline: round its solids lower than a person. One larger than 6 m may be a hall with things in it:
  // there each solid counts for itself.
  const outlines = open.filter((t) => t.point && t.layer !== 'surface' && !t.parent).flatMap((t) => {
    const low = t.boxes.filter((b) => b.y0 < t.y + 2);
    if (!low.length) return [];
    const pts = low.flatMap(corners).map(([x, z]) => turn(-t.a, x - t.x, z - t.z)), [x0, z0, x1, z1] = bounds(pts), [mx, mz] = turn(t.a, (x0 + x1) / 2, (z0 + z1) / 2);
    const o = { x: t.x + mx, z: t.z + mz, hx: (x1 - x0) / 2, hz: (z1 - z0) / 2, a: t.a, y0: Math.min(...low.map((b) => b.y0)), y1: Math.max(...low.map((b) => b.y1)) };
    return (Math.max(o.hx, o.hz) > 3 ? low : [o]).map((b) => ({ t, o: b, r: Math.hypot(b.hx, b.hz) }));
  });
  const pairs = new Map();
  outlines.forEach((p, i) => { for (let j = i + 1; j < outlines.length; j++) {
    const q = outlines[j]; if (p.t.id === q.t.id || Math.hypot(p.o.x - q.o.x, p.o.z - q.o.z) > p.r + q.r || p.o.y0 >= q.o.y1 - 0.05 || q.o.y0 >= p.o.y1 - 0.05) continue;
    const d = into(p.o, q.o), k = `${p.t.id} ${q.t.id}`; if (d > LIMITS.inThing && d > (pairs.get(k)?.d ?? 0)) pairs.set(k, { p, q, d });
  } });
  for (const { p, q, d } of pairs.values()) say('in a thing', q.t, p.t, q.o.x, q.o.z, d);

  for (const t of open) {
    if (!t.point || !t.boxes.length) continue;
    const g = ground(t.x, t.z), w = waters.find((q) => inside(q.p, t.x, t.z) && q.level > g + 0.1);
    const high = Math.max(...t.boxes.map((b) => b.y1), t.size ? t.y + t.size[1] : -Infinity);
    if (w && high < w.level) say('under water', t, w.t, t.x, t.z, w.level - high);
    // two posts of a kind (much higher than wide) nearer to each other than they are high
    if (t.size && t.size[1] > 3 && Math.max(t.size[0], t.size[2]) < t.size[1] / 5) for (const o of open) if (o.ref === t.ref && o.id > t.id) { const d = Math.hypot(o.x - t.x, o.z - t.z); if (d < Math.min(4, t.size[1])) say('twice', o, t, o.x, o.z, d); }
  }

  for (const r of rooms) {
    if (r.t.parent) continue;
    let most = 0, at = null;
    for (const p of r.p) { const b = bounds(p); for (let x = b[0]; x <= b[2]; x += 0.25) for (let z = b[1]; z <= b[3]; z += 0.25) if (inside(p, x, z)) { const d = ground(x, z) - r.y; if (d > most) { most = d; at = [x, z]; } } }
    if (most > LIMITS.floor) say('ground over a floor', r.t, null, ...at, most);
  }

  // What a path can lead to: another path or a deck, an area (not one that is only a name for a place), a building, a thing.
  const strips = things.filter((t) => t.worldShape && t.line && t.floors.length);
  // Where the world's own ground ends (a point at its rim), the far land takes a road on.
  const M = facts.ground.tileM, own = new Set(facts.ground.tiles.map((t) => `${t.tx},${t.tz}`)), rim = (x, z) => [-0.5, 0.5].some((d) => [-0.5, 0.5].some((e) => !own.has(`${Math.floor((x + d) / M)},${Math.floor((z + e) / M)}`)));
  for (const p of paths) {
    if (Math.hypot(p.line[0][0] - p.line.at(-1)[0], p.line[0][1] - p.line.at(-1)[1]) < 0.5) continue;
    for (const [x, z] of [p.line[0], p.line.at(-1)]) {
      if (own.size && rim(x, z)) continue;
      let near = Infinity; const see = (q) => { if (near > LIMITS.end && meet([x, z, x, z], bounds(q), 8)) near = Math.min(near, inside(q, x, z) ? 0 : toEdge(q, x, z)); };
      for (const s of strips) if (s.id !== p.id) s.floors.forEach((f) => see(f.p));
      for (const t of things) if (t.area) { if (t.layer !== 'volume' || t.water) see(t.area); } else if (t.point && !indoors(t) && t.id !== p.id && !(t.size && t.size[1] > 30)) near = Math.min(near, Math.max(0, Math.hypot(t.x - x, t.z - z) - 1.5));
      for (const r of rooms) r.p.forEach(see);
      if (near > LIMITS.end) say('ends in open ground', p, null, x, z, Math.min(near, 99));
    }
  }
  return out;
}

const key = (f) => [f.rule, f.thing, f.by ?? ''].join(' | ');
/** What of `found` is new or has grown (by more than 0.1 m, or has moved by more than 2 m), and which known lines are gone. */
export function against(found, known) {
  const left = [...known], fresh = [];
  for (const f of found) {
    const i = left.findIndex((k) => key(k) === key(f) && Math.hypot(k.at[0] - f.at[0], k.at[1] - f.at[1]) <= 2);
    const k = i < 0 ? null : left.splice(i, 1)[0];
    const worse = k && (f.rule === 'twice' ? k.m - f.m : f.m - k.m) > 0.1;
    if (!k || worse) fresh.push(k ? { ...f, was: k.m } : f);
  }
  return { fresh, gone: left };
}

/** The template's facts, exported as the engine takes them. */
export function factsOf(template) {
  const dir = mkdtempSync(join(tmpdir(), 'template-clear-')), file = join(dir, 'facts.json');
  try {
    execFileSync(process.execPath, ['v2/tools/import-eden/export/export.ts', '--template', `worlds/templates/${template}.json`, '--map', mapOf(template), '--out', file], { cwd: root, stdio: ['ignore', 'ignore', 'inherit'] });
    return JSON.parse(readFileSync(file, 'utf8'));
  } finally { rmSync(dir, { recursive: true, force: true }); }
}
/** How big each thing with a place of its own is drawn, with what the template sets on it. */
export async function sizesOf(facts) {
  const { WorldModel, coreLibrary } = await import('../../../packages/world-compiler/src/index.ts');
  const m = new WorldModel({ constants: { ground: 'land', extent: 1000 }, seed: 'sizes', assets: () => undefined }), out = new Map();
  m.library = coreLibrary();
  const point = new Set(facts.kinds.filter((k) => k.form === 'point').map((k) => k.ref)), same = new Map();
  for (const t of facts.things) {
    const as = `${t.ref} ${t.params ?? ''}`;
    if (!point.has(t.ref) || t.parent || t.rooms) continue;
    // a kind of the world's own has no drawn size here: the rules that need one leave it out
    if (!same.has(as)) { let box; try { const d = m.resolvedDef(t.ref); box = d && m.bake(d, JSON.parse(t.params || '{}'), 0, undefined).box; } catch { box = undefined; } same.set(as, box); }
    if (same.get(as)) out.set(t.id, same.get(as));
  }
  return out;
}

export const line = (f) => `${f.rule}: ${f.thing}${f.by ? ` / ${f.by}` : ''} at ${f.at.join(', ')}, ${f.m} m${f.was === undefined ? '' : ` (was ${f.was})`}`;

if (isMain(import.meta.url)) {
  const args = process.argv.slice(2), fi = args.indexOf('--facts'), file = fi < 0 ? null : args.splice(fi, 2)[1];
  const named = args.find((a) => !a.startsWith('--')), all = JSON.parse(readFileSync(KNOWN, 'utf8'));
  for (const template of named ? [named] : file ? ['eden-2026'] : templates()) {
    const facts = file ? JSON.parse(readFileSync(file, 'utf8')) : factsOf(template), found = wrong(facts, await sizesOf(facts)), known = all[template] ?? [];
    if (args.includes('--write')) {
      const why = new Map(known.filter((k) => k.why).map((k) => [key(k), k.why]));
      all[template] = found.map((f) => ({ ...f, ...(why.has(key(f)) ? { why: why.get(key(f)) } : {}) })).sort((a, b) => (key(a) < key(b) ? -1 : key(a) > key(b) ? 1 : a.at[0] - b.at[0]));
      console.log(`${template}: ${found.length} written`);
    } else if (args.includes('--all')) { found.forEach((f) => console.log(line(f))); console.log(`${template}: ${found.length} in all`); }
    else {
      const { fresh, gone } = against(found, known);
      fresh.forEach((f) => console.log(`new: ${line(f)}`)); gone.forEach((f) => console.log(`gone, take it out of known.json: ${line(f)}`));
      console.log(`${template}: ${fresh.length} new, ${gone.length} gone, ${known.length} known`); if (fresh.length || gone.length) process.exitCode = 1;
    }
  }
  if (args.includes('--write')) writeFileSync(KNOWN, `{\n${Object.entries(all).filter(([, l]) => l.length).sort(([a], [b]) => (a < b ? -1 : 1)).map(([t, l]) => ` ${JSON.stringify(t)}: [\n${l.map((f) => `  ${JSON.stringify(f)}`).join(',\n')}\n ]`).join(',\n')}\n}\n`);
}
