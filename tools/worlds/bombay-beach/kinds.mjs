// The town's own small kinds: homes, sheds, fences, heaps and found things of a desert town, as lists of plain boxes and posts.
//
// Why not the library's buildings: the page draws each of those on its own (about seven draws a house), and a furnished one
// brings nine more things along. A kind made of simple shapes is pooled: a hundred trailers of one colour cost what one does.
// Each home keeps a real doorway, a floor and a room (`footprint`, which admission walks through). Its bed and its bench are
// things of their own in that room (build.mjs): a place of the house itself would be judged from the ground outside it.
// Frame: metres, +z to the street, the middle on the ground.
const box = (at, size, tint, more = {}) => ({ kind: 'box', at, size, tint, ...more });
const post = (x, z, h, tint = 'post', w = 0.09) => box([x, h / 2, z], [w, h, w], tint);
const cyl = (at, r, h, tint, more = {}) => ({ kind: 'cyl', at, r, h, segments: 7, tint, ...more });
const thin = { collide: false };
const color = (d) => ({ type: 'color', default: d });
const round = (v) => Math.round(v * 1000) / 1000;
/** `size` is read off the shapes. */
const def = (name, description, tags, shapes, params, more = {}) => {
  const { args = {}, ...rest } = more, reach = [0, 0, 0];
  for (const s of shapes) for (const k of [0, 1, 2]) { const half = (s.size?.[k] ?? (k === 1 ? s.h ?? 0 : 2 * (s.r ?? 0))) / 2, d = Math.abs(s.at[k]) + half; reach[k] = Math.max(reach[k], k === 1 ? s.at[1] + half : 2 * d); }
  return { schema: 'def/1', name, version: 1, description, tags, form: 'point', make: { kind: 'gen', gen: 'kit/2', args: { v: 2, round: 0, shapes, ...args } }, params, size: { box: reach.map(round), scale: [0.5, 2] }, ...rest };
};

/** One room of w x d, its door in one wall: walls, floor, roof, dark window panes. `door`: [wall, along it]. */
function room({ w, d, h, door: [wall, at], panes, eaves = 0.25, wide = 0.95, top = 2.08 }) {
  const t = 0.12, X = w / 2 - t / 2, Z = d / 2 - t / 2, out = [];
  const piece = (side, a, b, y0, y1) => { const m = (a + b) / 2, l = round(b - a), y = round((y0 + y1) / 2), hh = round(y1 - y0); if (l > 0.01) out.push(side === 'e' || side === 'w' ? box([side === 'e' ? X : -X, y, round(m)], [t, hh, l], 'wall') : box([round(m), y, side === 's' ? Z : -Z], [l, hh, t], 'wall')); };
  for (const side of ['n', 's', 'e', 'w']) {
    const half = side === 'e' || side === 'w' ? d / 2 - t : w / 2;
    if (side !== wall) piece(side, -half, half, 0, h);
    else { piece(side, -half, at - wide / 2, 0, h); piece(side, at + wide / 2, half, 0, h); piece(side, at - wide / 2, at + wide / 2, top, h); }
  }
  for (const [side, a, l, y = 1.45, hh = 0.75] of panes) out.push(side === 'e' || side === 'w' ? box([(side === 'e' ? 1 : -1) * (w / 2 + 0.01), y, a], [0.03, hh, l], 'glass', thin) : box([a, y, (side === 's' ? 1 : -1) * (d / 2 + 0.01)], [l, hh, 0.03], 'glass', thin));
  const n = { e: [1, 0], w: [-1, 0], s: [0, 1], n: [0, -1] }[wall];
  return {
    shapes: [...out, box([0, 0.015, 0], [w - 0.02, 0.03, d - 0.02], 'floor', thin), box([0, h + 0.07, 0], [w + 2 * eaves, 0.14, d + 2 * eaves], 'roof')],
    footprint: { schema: 'lm-building-footprint/1', levels: [{ id: 0, y: 0 }], rooms: [{ id: 'home', label: 'Home', level: 0, y0: 0, y1: h, polygon: [[-w / 2 + t, -d / 2 + t], [w / 2 - t, -d / 2 + t], [w / 2 - t, d / 2 - t], [-w / 2 + t, d / 2 - t]] }],
      portals: [{ id: 'front-door', kind: 'door', level: 0, center: [n[0] ? n[0] * X : at, 1, n[1] ? n[1] * Z : at], normal: [n[0], 0, n[1]], width: wide, y0: 0, y1: top }] },
  };
}
const HOME = { wall: color('#e6e3da'), roof: color('#d5d4ce'), trim: color('#8d9a98'), glass: color('#3a444a'), floor: color('#8a7a66'), post: color('#7a6a58'), cloth: color('#8fa3ad') };
const yard = { type: 'enum', values: ['none', 'awning', 'porch', 'patched'], default: 'none' };
const on = (side, shapes) => shapes.map((s) => ({ ...s, when: `side=${side}` }));
/** A flat roof on posts along the +x side of a home: shade for the door and the car. */
const awning = (x0, wide, z0, z1, h) => [box([x0 + wide / 2, h, (z0 + z1) / 2], [wide, 0.07, z1 - z0], 'roof', { when: 'side=awning' }), ...[z0 + 0.15, (z0 + z1) / 2, z1 - 0.15].map((z) => box([x0 + wide - 0.1, h / 2, z], [0.08, h, 0.08], 'post', { when: 'side=awning' }))];

const T = { w: 3.8, d: 11, h: 2.4 }, trailer = room({ ...T, door: ['e', 1.6], panes: [['s', 0, 1.7, 1.5, 0.9], ['w', 3.4, 1.4], ['w', 0, 1], ['w', -3.4, 1.2], ['e', 4, 1.3], ['e', -2.8, 1.2]] });
const H = { w: 9, d: 6.6, h: 2.5 }, house = room({ ...H, eaves: 0.5, door: ['s', -0.8], panes: [['s', 2.4, 2, 1.45, 1], ['s', -3, 1.2], ['e', 0.5, 1.4], ['w', 0.8, 1.2], ['n', 1, 1.6]] });

/** A fence of posts and wires round the front and both sides of a lot, open at the back, with a way in at the front. It is old: its posts
 *  lean this way and that, and what it holds up hangs lower at one end. */
const lotFence = (w, deep, gate, boards) => {
  const [a, b] = gate, sides = [[[-w / 2, 0], [a, 0]], [[b, 0], [w / 2, 0]], [[-w / 2, -deep], [-w / 2, 0]], [[w / 2, -deep], [w / 2, 0]]], out = [], h = boards ? 1.3 : 1.15;
  const some = (i, k) => { const v = Math.sin(i * 12.9898 + k * 78.233) * 43758.5453; return v - Math.floor(v) - 0.5; };   // -0.5 to 0.5, always the same
  sides.forEach(([p, q], side) => {
    const l = Math.hypot(q[0] - p[0], q[1] - p[1]), n = Math.max(1, Math.round(l / 5.4)), along = p[1] === q[1];
    for (let i = 0; i <= n; i++) { const x = p[0] + ((q[0] - p[0]) * i) / n, z = p[1] + ((q[1] - p[1]) * i) / n, k = side * 31 + i; if (!out.some((s) => Math.hypot(s.at[0] - x, s.at[2] - z) < 0.1)) out.push({ ...post(round(x), round(z), round(h + some(k, 1) * 0.24), 'post', boards ? 0.12 : 0.07), pitch: round(some(k, 2) * 0.24), roll: round(some(k, 3) * 0.24), ...thin }); }
    (boards ? [[0.35, 0.16], [0.75, 0.16], [1.15, 0.16]] : [[0.75, 0.025], [1, 0.03]]).forEach(([y, t], r) => {
      const solid = y === 0.75, lean = solid ? 0 : some(side * 7 + r, 4) * (boards ? 0.36 : 0.44) / l;   // one solid a side, and that one level: many solids would close the whole lot
      out.push(box([round((p[0] + q[0]) / 2), y, round((p[1] + q[1]) / 2)], along ? [round(l), t, 0.03] : [0.03, t, round(l)], boards ? 'post' : 'wire', { collide: solid, ...(lean ? (along ? { roll: round(lean) } : { pitch: round(-lean) }) : {}) }));
    });
  });
  return out;
};
const FENCE = { post: color('#7d7266'), wire: color('#8f857a') };

/** Old television sets stacked in uneven rows, their glass to the street, on boxes and boards. */
const SETS = (() => {
  const out = [], n = [16, 15, 11, 5], tone = ['case1', 'case2', 'case3', 'case4'];
  out.push(box([0, 0.12, 0], [11.6, 0.24, 0.9], 'plank'));
  n.forEach((count, r) => { for (let i = 0; i < count; i++) {
    const k = i * 7 + r * 5, w = 0.52 + (k % 4) * 0.06, hh = 0.44 + (k % 3) * 0.03, x = round((i - (count - 1) / 2) * 0.71 + (r % 2) * 0.12 + (r === 3 ? 1.6 : 0)), y = round(0.24 + r * 0.53 + hh / 2);
    out.push(box([x, y, round(((k % 5) - 2) * 0.03)], [w, hh, 0.52], tone[k % 4], r ? {} : { collide: true }), box([round(x - 0.04), y, round(((k % 5) - 2) * 0.03 + 0.27)], [round(w * 0.68), round(hh * 0.74), 0.03], k % 6 === 1 ? 'lit' : 'glass', thin));
  } });
  return out;
})();

/** Walls that were a house: pieces of uneven height, no roof, the doorway still there. */
const RUIN = [[-2.9, 0, 0.16, 6, 2.3], [2.9, -1.4, 0.16, 3.2, 1.7], [2.9, 1.9, 0.16, 2.2, 0.7], [-1.9, -2.9, 2, 0.16, 2.4], [1.3, -2.9, 3, 0.16, 1.2], [-2.1, 2.9, 1.7, 0.16, 1.9], [1.7, 2.9, 2.5, 0.16, 2.2], [0.4, -0.6, 0.12, 2.6, 0.9]]
  .map(([x, z, w, d, h]) => box([x, h / 2, z], [w, h, d], 'wall'));

const shed = room({ w: 10, d: 12, h: 3.8, door: ['s', 0.6], wide: 3.6, top: 3.1, panes: [['s', -3.4, 1.4, 1.6, 0.9], ['e', -2, 1.6, 2.4, 0.8], ['w', 2, 1.6, 2.4, 0.8]] });
/** A wheel of a car, its axle across. */
const roller = (x, z) => [['tyre', 0.36, 0.24, 16], ['chrome', 0.17, 0.27, 8]].map(([tint, r, h, segments]) => ({ kind: 'cyl', at: [x, 0.36, z], r, h, segments, tint, roll: 1.571, ...thin }));   // a tyre and its hub
const wheel = (x, y, z, flat) => ({ kind: 'cyl', at: [x, y, z], r: 0.33, h: 0.22, segments: 12, tint: 'tyre', ...(flat ? {} : { pitch: 1.571 }) });
const JUNK = { wood: color('#8f7c63'), rust: color('#8a5236'), white: color('#dcd9d0'), tyre: color('#2b2826'), blue: color('#4f7f96') };

const when = (w, shapes) => shapes.map((s) => ({ ...s, when: w })), solid = { collide: true };
/** Long low cars of long ago: one body, four shapes of it, whole or left to rust. Lower than the library's car, and lighter to draw. */
const OLD_CAR = (() => {
  const cabin = (z0, z1, y0, y1) => ({ kind: 'loft', at: [0, 0.88, 0], polygon: [[-0.82, z0], [0.82, z0], [0.82, z1], [-0.82, z1]], top: [[-0.66, y0], [0.66, y0], [0.66, y1], [-0.66, y1]], h: 0.42, tint: 'glass', collide: false });
  const roof = (z0, z1) => box([0, 1.33, round((z0 + z1) / 2)], [1.38, 0.06, round(z1 - z0)], 'paint', solid), pillar = (z, l) => box([0, 1.09, z], [1.52, 0.42, l], 'paint', thin);
  const body = (l) => [box([0, 0.54, 0], [1.86, 0.44, l], 'paint', solid), box([0, 0.82, 0], [1.74, 0.12, round(l - 0.12)], 'paint', solid),
    ...[1, -1].map((k) => box([0, 0.46, round(k * (l / 2 + 0.03))], [1.88, 0.14, 0.1], 'chrome', thin)), box([0, 0.66, round(l / 2 + 0.01)], [1.62, 0.17, 0.04], 'lamp', thin), box([0, 0.66, round(-l / 2 - 0.01)], [1.62, 0.12, 0.04], 'rust', thin), box([0, 0.36, 0], [1.88, 0.1, round(l - 0.5)], 'rust', thin)];
  const wheels = (l, w) => [...when(`shape=${w}&state=whole`, [-0.84, 0.84].flatMap((x) => [l * 0.31, -l * 0.3].flatMap((z) => roller(x, round(z))))), ...when(`shape=${w}&state=wreck`, [...roller(0.84, round(l * 0.31)), ...roller(-0.84, round(-l * 0.3)), box([-0.7, 0.16, round(l * 0.31)], [0.4, 0.32, 0.3], 'rust', thin)])];
  const left = (l) => when('state=wreck', [box([0, 0.885, round(l * 0.32)], [1.3, 0.02, 1.1], 'tyre', thin), box([0.935, 0.62, round(-l * 0.12)], [0.02, 0.3, 1.1], 'rust', thin), box([-0.935, 0.56, round(l * 0.2)], [0.02, 0.36, 1.5], 'rust', thin), box([0.2, 0.89, round(-l * 0.4)], [1, 0.02, 0.6], 'rust', thin)]);
  return [
    ...when('shape=sedan|wagon', body(5.1)), ...wheels(5.1, 'sedan'), ...wheels(5.1, 'wagon'), ...when('shape=coupe', body(4.5)), ...wheels(4.5, 'coupe'), ...left(4.8),
    ...when('shape=sedan', [cabin(-1.5, 0.95, -1.05, 0.35), roof(-1.12, 0.42), pillar(-0.98, 0.34), pillar(-0.2, 0.09)]),
    ...when('shape=wagon', [cabin(-2.4, 0.95, -2.2, 0.35), roof(-2.28, 0.42), pillar(-2.1, 0.14), pillar(-1.1, 0.09), pillar(-0.2, 0.09)]),
    ...when('shape=coupe', [cabin(-1.75, 0.55, -0.75, -0.05), roof(-0.85, 0.05), pillar(-0.72, 0.3)]),
    // a boxy van: a band of glass round its upper half
    ...when('shape=van', [box([0, 1.08, 0], [1.82, 1.4, 4.5], 'paint', solid), box([0, 1.45, 0.05], [1.86, 0.42, 3.9], 'glass', thin), box([0, 1.45, 0.02], [1.6, 0.46, 4.54], 'glass', thin), ...[-1.2, 0.9].map((z) => box([0, 1.45, z], [1.88, 0.44, 0.14], 'paint', thin)), box([0, 0.5, 2.28], [1.8, 0.14, 0.08], 'chrome', thin), box([0, 0.8, 2.26], [1.5, 0.16, 0.04], 'lamp', thin), box([0, 0.44, 0], [1.85, 0.14, 4.3], 'rust', thin)]), ...wheels(4.5, 'van')];
})();

/** Leaves of a fan palm: flat squares that the page cuts into a stalk and a fan of pointed blades (weathered.ts); they stand out from
 *  [0, y, 0] all round, `up` radians above level, each a little off the even turn. */
const fans = (n, up, turn, y, r, tint) => Array.from({ length: n }, (_, i) => { const a = turn + (i * 2 * Math.PI) / n + ((i * 5) % 7 - 3) * 0.05, lift = up + ((i * 3) % 5 - 2) * 0.07, l = r + 0.08, c = Math.cos(lift); return { kind: 'cone', at: [round(l * c * Math.sin(a)), round(y + l * Math.sin(lift)), round(l * c * Math.cos(a))], r, h: 0.03, segments: 4, tint, pitch: round(-lift), yaw: round(a), ...thin }; });
/** A loose clump of leaves: uneven blobs, [x, y, z, radius, width, height, turn]. */
const clump = (list, tints) => list.map(([x, y, z, r, w, h, yaw], i) => ({ kind: 'sphere', at: [x, y, z], r, segments: 5, tint: tints[i % tints.length], scale: [w, h, 1], yaw, pitch: round(((i * 5) % 7 - 3) * 0.12), roll: round(((i * 3) % 5 - 2) * 0.14), ...thin }));

/** Flat sprays of leaves that stand through a crown and out of it, [x, y, z, radius, turn]: its edge is leaves, not horns (weathered.ts). */
const sprays = (list, tints) => list.map(([x, y, z, r, yaw, lean], i) => ({ kind: 'cone', at: [x, y, z], r, h: 0.03, segments: 4, tint: tints[i % tints.length], yaw, pitch: round(Math.PI / 2 - lean), ...thin }));
/** A round crown of them, [x, y, z, reach, height over width]: two that stand and one that leans far over, so that it is full from above too. */
const crowns = (list, turns, tints) => sprays(list.flatMap(([x, y, z, reach, tall = 1], k) => Array.from({ length: turns }, (_, t) => { const flat = t % 3 === 1, a = k * 0.83 + (t * Math.PI) / turns; return [round(x + 0.2 * reach * Math.sin(a * 5)), round(y + (flat ? 0.3 : 0) * reach * tall), round(z + 0.2 * reach * Math.cos(a * 7)), round(reach * 1.41 * (flat ? 0.85 : 1)), round(a), flat ? 0.95 : t % 2 ? -0.22 : 0.18]; })), tints);

/** What each part is made of, by the name of its colour, so that the page can let it wear (#10723): bleached, rusty, dusty at its foot;
 *  a plant's crown is leaves and not a ball. A colour that is not named here stays as it is. */
const OF = { wall: 'metal', roof: 'metal', glass: 'ceramic', floor: 'dirt', post: 'wood', wood: 'wood', plank: 'wood', cloth: 'fabric', load: 'fabric', rope: 'fabric', wire: 'metal', tin: 'metal', rust: 'metal', chrome: 'metal', leg: 'metal', pole: 'wood', tyre: 'rubber', paint: 'paint', trim: 'paint', white: 'paint', blue: 'paint', seat: 'paint', lamp: 'paint', case1: 'wood', case2: 'paint', case3: 'paint', case4: 'paint' };
const PLASTERED = { wall: 'plaster', trim: 'wood' }, BOARDS = { wall: 'wood' };
const OWN = { 'desert-house': PLASTERED, 'fallen-house': PLASTERED, 'yard-hut': BOARDS, 'white-screen': { wall: 'paint' }, 'welcome-board': { post: '', trim: '' }, 'log-edging': {}, 'drift-figures': { cloth1: 'fabric', cloth2: 'fabric' } };
const PLANT = { bark: 'bark', dry: 'grass', leaf: 'leaf', leaf2: 'leaf', leaf3: 'leaf' }, FANS = { bark: 'bark', dry: 'grass', dry2: 'grass', leaf: 'grass', leaf2: 'grass', leaf3: 'grass' };
const ALOE = { leaf: 'leaf', leaf2: 'leaf', leaf3: 'leaf', stalk: 'leaf', bloom: 'leaf', bloom2: 'leaf' };
const worn = (d) => { const of = d.tags.includes('aloe') ? ALOE : d.tags.includes('palm') ? FANS : d.tags.includes('plant') ? PLANT : { ...OF, ...OWN[d.name] }; return { ...d, make: { ...d.make, args: { ...d.make.args, shapes: d.make.args.shapes.map((s) => (of[s.tint] ? { ...s, material: of[s.tint], pattern: 'weathered' } : s)) } } }; };

/** A wire fence that went over: five posts at five leanings, two slack wires from head to head and lower down. */
const FALLEN = (() => {
  const posts = [[-3, 0.35], [-1.5, 0.85], [0.1, 1.2], [1.6, 0.7], [3, 0.2]].map(([x, lean]) => ({ x, lean, l: 1.15 })), out = posts.map(({ x, lean, l }) => ({ ...post(x, 0, l, 'post', 0.07), at: [x, round((l / 2) * Math.cos(lean) + 0.02), round((l / 2) * Math.sin(lean))], pitch: lean, ...thin }));
  for (const f of [0.6, 0.93]) posts.slice(1).forEach((q, i) => { const p = posts[i], [a, b] = [p, q].map((o) => [o.x, o.l * f * Math.cos(o.lean) + 0.02, o.l * f * Math.sin(o.lean)]), d = b.map((v, k) => v - a[k]), flat = Math.hypot(d[0], d[2]);
    out.push(cyl(a.map((v, k) => round((v + b[k]) / 2)), 0.012, round(Math.hypot(flat, d[1])), 'wire', { segments: 4, pitch: round(Math.PI / 2 - Math.atan2(d[1], flat)), yaw: round(Math.atan2(d[0], d[2])), ...thin })); });
  return out;
})();
/** A lit arrow on a pole, as bars by the road had them: sheet metal, a tube of light round its edge on both sides. */
const ARROW = [cyl([-0.5, 2.1, 0], 0.06, 4.2, 'pole2', { segments: 6 }), box([0, 3.6, 0], [2.4, 0.56, 0.1], 'sheet', thin), box([1.2, 3.6, 0], [0.9, 0.9, 0.098], 'sheet', { roll: 0.785, ...thin }),
  ...[3.34, 3.86].map((y) => box([-0.18, y, 0], [2, 0.07, 0.17], 'tube', { glow: 1, ...thin })), box([-1.18, 3.6, 0], [0.07, 0.59, 0.17], 'tube', { glow: 1, ...thin }), ...[1, -1].map((k) => box([1.5, round(3.6 + k * 0.32), 0], [0.93, 0.07, 0.17], 'tube', { roll: round(k * -0.785), glow: 1, ...thin })),
  ...[-0.7, -0.1, 0.5].map((x) => box([x, 3.6, 0], [0.34, 0.11, 0.16], 'tube2', { glow: 1, ...thin }))];

// --- the welcome sign at the turnoff (#10681): two logs, a painted board under a shingled roof, raised letters, and the bed round it ------------
/** The same every time, 0 to 1. */
const chance = (i, k) => { const v = Math.sin(i * 12.9898 + k * 78.233) * 43758.5453; return v - Math.floor(v); };
/** A thin rod from one point to another. */
const rod = (a, b, r, tint) => { const d = b.map((v, k) => v - a[k]), flat = Math.hypot(d[0], d[2]); return cyl(a.map((v, k) => round((v + b[k]) / 2)), r, round(Math.hypot(flat, d[1])), tint, { segments: 3, pitch: round(Math.PI / 2 - Math.atan2(d[1], flat)), yaw: round(Math.atan2(d[0], d[2])), material: 'bark', ...thin }); };
/** Fat narrow letters with slabs at their ends, as outlines 1 high: [how wide, outline, holes]. */
const GLYPHS = {
  A: [0.6, [[0, 0], [0.24, 0], [0.24, 0.11], [0.19, 0.13], [0.21, 0.27], [0.37, 0.27], [0.39, 0.13], [0.34, 0.11], [0.34, 0], [0.6, 0], [0.6, 0.12], [0.55, 0.14], [0.41, 1], [0.16, 1], [0.16, 0.9], [0.2, 0.88], [0.05, 0.14], [0, 0.12]], [[[0.23, 0.39], [0.35, 0.39], [0.29, 0.76]]]],
  B: [0.52, [[0, 0], [0.33, 0], [0.45, 0.06], [0.51, 0.17], [0.51, 0.36], [0.47, 0.47], [0.42, 0.51], [0.46, 0.57], [0.49, 0.67], [0.49, 0.84], [0.43, 0.95], [0.32, 1], [0, 1], [0, 0.88], [0.06, 0.86], [0.06, 0.14], [0, 0.12]], [[[0.25, 0.13], [0.3, 0.14], [0.33, 0.21], [0.33, 0.35], [0.3, 0.43], [0.25, 0.44]], [[0.25, 0.57], [0.29, 0.58], [0.32, 0.64], [0.32, 0.79], [0.29, 0.86], [0.25, 0.87]]]],
  C: [0.52, [[0.5, 0.32], [0.5, 0.17], [0.44, 0.06], [0.34, 0], [0.2, 0], [0.09, 0.05], [0.02, 0.17], [0, 0.32], [0, 0.68], [0.02, 0.83], [0.09, 0.95], [0.2, 1], [0.33, 1], [0.4, 0.95], [0.43, 1], [0.5, 1], [0.5, 0.66], [0.42, 0.66], [0.38, 0.8], [0.32, 0.87], [0.25, 0.87], [0.2, 0.8], [0.19, 0.68], [0.19, 0.32], [0.2, 0.2], [0.25, 0.13], [0.31, 0.13], [0.36, 0.2], [0.38, 0.32]]],
  E: [0.52, [[0, 0], [0.5, 0], [0.52, 0.28], [0.43, 0.28], [0.38, 0.14], [0.27, 0.14], [0.27, 0.43], [0.32, 0.43], [0.34, 0.35], [0.4, 0.35], [0.4, 0.65], [0.34, 0.65], [0.32, 0.57], [0.27, 0.57], [0.27, 0.86], [0.38, 0.86], [0.43, 0.72], [0.52, 0.72], [0.5, 1], [0, 1], [0, 0.88], [0.07, 0.86], [0.07, 0.14], [0, 0.12]]],
  H: [0.62, [[0, 0], [0.265, 0], [0.265, 0.12], [0.225, 0.14], [0.225, 0.43], [0.395, 0.43], [0.395, 0.14], [0.355, 0.12], [0.355, 0], [0.62, 0], [0.62, 0.12], [0.57, 0.14], [0.57, 0.86], [0.62, 0.88], [0.62, 1], [0.355, 1], [0.355, 0.88], [0.395, 0.86], [0.395, 0.56], [0.225, 0.56], [0.225, 0.86], [0.265, 0.88], [0.265, 1], [0, 1], [0, 0.88], [0.05, 0.86], [0.05, 0.14], [0, 0.12]]],
  L: [0.52, [[0, 0], [0.5, 0], [0.52, 0.32], [0.43, 0.32], [0.38, 0.14], [0.27, 0.14], [0.27, 0.86], [0.34, 0.88], [0.34, 1], [0, 1], [0, 0.88], [0.07, 0.86], [0.07, 0.14], [0, 0.12]]],
  M: [0.72, [[0, 0], [0.23, 0], [0.23, 0.12], [0.18, 0.14], [0.18, 0.62], [0.3, 0.06], [0.4, 0.06], [0.52, 0.62], [0.52, 0.14], [0.47, 0.12], [0.47, 0], [0.72, 0], [0.72, 0.12], [0.67, 0.14], [0.67, 0.86], [0.72, 0.88], [0.72, 1], [0.48, 1], [0.355, 0.44], [0.23, 1], [0, 1], [0, 0.88], [0.05, 0.86], [0.05, 0.14], [0, 0.12]]],
  O: [0.54, [[0.19, 0], [0.35, 0], [0.46, 0.05], [0.52, 0.17], [0.54, 0.32], [0.54, 0.68], [0.52, 0.83], [0.46, 0.95], [0.35, 1], [0.19, 1], [0.08, 0.95], [0.02, 0.83], [0, 0.68], [0, 0.32], [0.02, 0.17], [0.08, 0.05]], [[[0.27, 0.13], [0.33, 0.18], [0.35, 0.32], [0.35, 0.68], [0.33, 0.82], [0.27, 0.87], [0.21, 0.82], [0.19, 0.68], [0.19, 0.32], [0.21, 0.18]]]],
  T: [0.58, [[0.17, 0], [0.41, 0], [0.41, 0.12], [0.39, 0.14], [0.39, 0.86], [0.46, 0.86], [0.5, 0.7], [0.58, 0.7], [0.57, 1], [0.01, 1], [0, 0.7], [0.08, 0.7], [0.12, 0.86], [0.19, 0.86], [0.19, 0.14], [0.17, 0.12]]],
  W: [0.76, [[0, 1], [0, 0.88], [0.05, 0.86], [0.17, 0], [0.31, 0], [0.38, 0.5], [0.45, 0], [0.59, 0], [0.71, 0.86], [0.76, 0.88], [0.76, 1], [0.52, 1], [0.52, 0.88], [0.565, 0.86], [0.515, 0.38], [0.45, 0.9], [0.31, 0.9], [0.245, 0.38], [0.195, 0.86], [0.24, 0.88], [0.24, 1]]],
  Y: [0.58, [[0.17, 0], [0.41, 0], [0.41, 0.12], [0.385, 0.14], [0.385, 0.42], [0.53, 0.86], [0.58, 0.88], [0.58, 1], [0.34, 1], [0.34, 0.88], [0.38, 0.86], [0.29, 0.58], [0.2, 0.86], [0.24, 0.88], [0.24, 1], [0, 1], [0, 0.88], [0.05, 0.86], [0.195, 0.42], [0.195, 0.14], [0.17, 0.12]]],
};
const LETTER = 0.236, FACE = 0.032;   // how high a letter is, and where the board's front lies
/** One raised letter, cut by hand and worn: its middle at [x, y] on the board, leaning by `turn`. An extrude has no roll of its own that would lean it, so its outline does. */
const letter = (ch, x, y, turn, seed) => {
  const [w, outline, holes = []] = GLYPHS[ch], thinner = 0.9, c = Math.cos(turn), s = Math.sin(turn);
  const cut = (line, k) => line.map(([u, v], i) => { const a = thinner * (u - w / 2 + (chance(seed + i, k) - 0.5) * 0.026) * LETTER, b = (v - 0.5 + (chance(seed + i, k + 1) - 0.5) * 0.026) * LETTER; return [round(a * c - b * s), round(-(a * s + b * c))]; });
  return { kind: 'extrude', at: [round(x), round(y), FACE], polygon: cut(outline, 1), ...(holes.length ? { holes: holes.map((h, i) => cut(h, 5 + 2 * i)) } : {}), h: 0.02, round: 0.006, pitch: 1.571, tint: 'letter', material: 'wood', ...thin };
};
/** WELCOME in an arc, TO below it, BOMBAY BEACH straight below that. */
const WORDS = [
  ...[-0.715, -0.485, -0.25, -0.016, 0.21, 0.45, 0.69].map((x, i) => { const a = (x + 0.012) / 2.02; return letter('WELCOME'[i], x, 2.4 - 2.02 * (1 - Math.cos(a)), -a, i * 41); }),
  letter('T', -0.088, 2.042, 0, 301), letter('O', 0.09, 2.042, 0.02, 347),
  ...[['BOMBAY', [-0.915, -0.755, -0.565, -0.375, -0.215, -0.062]], ['BEACH', [0.235, 0.41, 0.58, 0.755, 0.91]]].flatMap(([word, xs], k) => xs.map((x, i) => letter(word[i], x, 1.678 + (chance(i, k + 9) - 0.5) * 0.01, (chance(i, k + 11) - 0.5) * 0.03, 401 + k * 300 + i * 37))),
];
/** A log that stands: uneven, a little bent, with splits that run along it, some all the way, some only for a part. */
const log = (x, seed) => {
  const at = [-0.06, 0.62, 1.34, 2.06, 2.8], n = 40, splits = [2, 6, 11, 15, 19, 24, 28, 33, 37].map((k, i) => [k, 0.045 + 0.05 * chance(seed, i + 3), i]);
  const ring = (l) => Array.from({ length: n }, (_, i) => { const a = (i * 2 * Math.PI) / n, cut = splits.find(([k]) => k === i), r = 0.186 * [1.06, 0.97, 1.03, 0.94, 0.99][(l + seed) % 5] * (1 + 0.035 * Math.sin(2 * a + seed) + 0.035 * Math.sin(3 * a + seed * 2 + l * 0.5) + (chance(seed + i, 1) - 0.5) * 0.075 + (l ? 0 : 0.05)) - (cut ? cut[1] * (0.15 + chance(seed + l * 5, cut[2] + 20)) : 0); return [round(r * Math.sin(a) + 0.02 * Math.sin(l * 1.4 + seed)), round(r * Math.cos(a) + 0.01 * Math.cos(l * 1.9 + seed))]; });
  // where the dark skin wore thin: long spindles that lie in the log itself, so that only its high places show them and their edge is the log's own
  const bare = [0.34, 0.95, -0.42, -1.1, 2.7].map((a, i) => { const l = (0.7 + 0.9 * chance(seed, i + 40)) / 2, w = 0.02 + 0.016 * chance(seed, i + 60), y = 0.25 + l + (2.4 - 2 * l) * chance(seed, i + 50), side = [-1, -0.7, -0.35, 0, 0.4, 0.75, 1], edge = (k) => side.map((t, q) => [round(k * w * Math.sqrt(1 - t * t) * (0.75 + 0.5 * chance(seed + q, i + (k > 0 ? 80 : 90)))), round(t * l)]);
    return { kind: 'extrude', at: [round(x + 0.177 * Math.sin(a)), round(y), round(0.177 * Math.cos(a))], polygon: [...edge(1), ...edge(-1).slice(1, -1).reverse()], h: 0.012, tint: 'bare', yaw: a, pitch: 1.571, material: 'bark', ...thin }; });
  return [...bare, ...at.slice(1).map((y, l) => ({ kind: 'loft', at: [x, at[l], 0], polygon: ring(l), top: ring(l + 1), h: round(y - at[l]), tint: 'post', material: 'bark', ...solid }))];
};
const ROOF = { half: 1.85, deep: 1.02, eave: 2.875, ridge: 3.27, courses: 7 }, PITCH = Math.atan((ROOF.ridge - ROOF.eave) / ROOF.deep), SLOPE = Math.hypot(ROOF.ridge - ROOF.eave, ROOF.deep);
/** The shingles, course by course from the eave up: each course is two combs of loose teeth, one browner, one paler, their upper part under the next course; it lies flatter than the roof, so its lower edge stands off. */
const SHINGLES = [1, -1].flatMap((side) => Array.from({ length: ROOF.courses }, (_, c) => {
  const step = (SLOPE + 0.05) / ROOF.courses, long = step + 0.07, up = SLOPE + 0.05 - (c + 1) * step, l = 2 * ROOF.half + 0.06, n = 18, edges = [0];   // `up`: from the ridge down to where it shows
  for (let i = 0; i < n; i++) edges.push(edges[i] + 0.55 + 0.9 * chance(i + c * 31, side + 4));
  const x = edges.map((v) => (v / edges[n]) * l - l / 2), back = up - 0.07;
  return [0, 1].map((odd) => {
    const teeth = []; for (let i = odd; i < n; i += 2) { const z = long + (chance(i + c * 17, side + 7) - 0.5) * 0.035, skew = (chance(i + c * 13, side + 8) - 0.5) * 0.02; teeth.push([x[i] + 0.004, 0.05], [x[i] + 0.004, z + skew], [x[i + 1] - 0.004, z - skew], [x[i + 1] - 0.004, 0.05]); }
    const polygon = [[-l / 2, 0], ...teeth, [l / 2, 0]].map(([a, z], i, all) => (i === 0 || i === all.length - 1 ? [round(a), z] : [round(Math.max(-l / 2 + 0.002, Math.min(l / 2 - 0.002, a))), round(z)]));
    const y = ROOF.ridge + 0.022 - back * Math.sin(PITCH) + odd * 0.004, z = back * Math.cos(PITCH), lean = PITCH - 0.075;
    return { kind: 'extrude', at: [0, round(y), round(side * z)], polygon, h: 0.012, pitch: round(lean), ...(side < 0 ? { yaw: 3.142 } : {}), tint: c === 0 ? 'shingle4' : ['shingle1', 'shingle2', 'shingle3'][(c * 2 + odd * (1 + (c % 2))) % 3], material: 'wood', ...thin };
  });
}).flat());
const lies = (side, d) => ({ y: ROOF.eave + (ROOF.deep - d) * Math.tan(PITCH), z: side * d, pitch: round(side * PITCH) });
const SIGN = [
  ...log(-1.466, 1), ...log(1.466, 6), box([0, 1.996, 0], [2.52, 1.3, 0.064], 'board', { material: 'wood' }), ...WORDS,
  // its frame, the beam it stands on and the one it hangs from
  ...[-1, 1].map((k) => box([k * 1.24, 2, 0], [0.05, 1.36, 0.12], 'dark', { material: 'bark', ...thin })), box([0, 2.655, 0], [2.5, 0.045, 0.12], 'dark', { material: 'bark', ...thin }), box([0, 1.345, 0], [2.5, 0.03, 0.13], 'dark', { material: 'bark', ...thin }),
  box([0, 1.265, 0.02], [2.72, 0.125, 0.16], 'dark', { material: 'bark', roll: 0.006, ...thin }), box([0, 2.755, 0], [3.3, 0.15, 0.14], 'dark', { material: 'bark', ...thin }),
  // the roof: joists, boards, eaves and gables of old red-brown boards, the gable's triangle cream
  ...[-1.72, -0.6, 0.6, 1.72].map((x) => box([x, 2.8, 0], [0.06, 0.1, 1.86], 'dark', { material: 'bark', ...thin })),
  ...[1, -1].flatMap((k) => { const m = lies(k, 0.5); return [box([0, round(m.y - 0.012), m.z], [3.66, 0.03, 1.08], 'dark', { material: 'bark', pitch: m.pitch, ...thin }), box([0, round(ROOF.eave - 0.062), k * ROOF.deep], [2 * ROOF.half + 0.02, 0.125, 0.04], 'trim', { material: 'wood', ...thin }),
    ...[-1, 1].map((e) => box([e * ROOF.half, round(m.y - 0.045), round(m.z)], [0.045, 0.135, 1.1], 'trim', { material: 'wood', pitch: m.pitch, ...thin }))]; }),
  ...[-1, 1].map((e) => ({ kind: 'extrude', at: [e * 1.815 - 0.012, 2.805, 0], polygon: [[-0.98, 0], [0.98, 0], [0.98, -0.02], [0, -0.415], [-0.98, -0.02]], h: 0.024, pitch: 1.571, yaw: 1.571, tint: 'board', material: 'wood', ...thin })), ...[-1, 1].map((e) => box([e * 1.815, 2.79, 0], [0.05, 0.035, 1.98], 'trim', { material: 'wood', ...thin })),
  ...SHINGLES, box([0, 3.285, 0], [3.72, 0.02, 0.17], 'shingle2', { material: 'wood', ...thin }),
  // the tube light under the front eave, its tin gone to rust; two old wires that hold the eaves
  box([0.12, 2.79, 0.62], [1.02, 0.05, 0.13], 'rusty', { material: 'wood', ...thin }), box([0.12, 2.752, 0.68], [1.02, 0.05, 0.012], 'rusty', { material: 'wood', pitch: 0.3, ...thin }), box([0.12, 2.745, 0.615], [0.94, 0.032, 0.034], 'tube', { glow: 0.4, ...thin }),
  ...[-1, 1].map((e) => rod([e * 1.6, 2.2, 0.12], [e * 1.72, 2.79, 0.62], 0.006, 'dark')),
];
/** Thorny leaves in rosettes, close together, green at the heart and yellow outside, with a few thin stalks in flower. */
const ALOES = (() => {
  const out = [], hearts = [[-0.52, 0.12], [-0.17, -0.24], [0.02, 0.26], [0.3, -0.12], [0.6, 0.18], [-0.4, -0.5]], n = 12;
  hearts.forEach(([x, z], k) => { const size = 0.85 + 0.3 * chance(k, 2);
    for (let i = 0; i < n; i++) { const a = i * 2.4 + k, up = 1.42 - 0.093 * i + (chance(i, k) - 0.5) * 0.2, l = size * (0.42 + 0.2 * Math.sin((i / n) * Math.PI) + 0.08 * chance(i, k + 9)), c = Math.cos(up), o = 0.015 + 0.003 * i; out.push({ kind: 'cone', at: [round(x + (o + (l / 2) * c) * Math.sin(a)), round((l / 2) * Math.sin(up) - 0.01), round(z + (o + (l / 2) * c) * Math.cos(a))], r: round(0.036 * size), h: round(l), segments: 3, tint: ['leaf', 'leaf2', 'leaf', 'leaf3', 'leaf2'][(i + k) % 5], pitch: round(Math.PI / 2 - up), yaw: round(a), scale: [1, 1, 0.5], material: 'leaf', ...thin }); } });
  // a stalk in two pieces, bent; its flowers hang close all round its tip, a slim spike
  [[-0.5, 0.1, 0.92, 0.04, 0.2], [0.32, -0.1, 1.2, -0.05, -0.12]].forEach(([x, z, h, lean, bend], k) => { const knee = [x + Math.sin(lean) * h * 0.6, h * 0.6 * Math.cos(lean)], along = (y) => [round(knee[0] + Math.sin(bend) * y), round(knee[1] + Math.cos(bend) * y), z];
    out.push({ kind: 'cyl', at: [round((x + knee[0]) / 2), round(knee[1] / 2), z], r: 0.008, h: round(h * 0.6), segments: 3, tint: 'stalk', roll: round(-lean), material: 'leaf', ...thin }, { kind: 'cyl', at: along(h * 0.2), r: 0.007, h: round(h * 0.42), segments: 3, tint: 'stalk', roll: round(-bend), material: 'leaf', ...thin });
    // small narrow buds hang close round the tip of the stalk, the lowest open and paler, and make one slender spike
    for (let i = 0; i < 9; i++) { const [px, py] = along(h * 0.42 - 0.14 + i * 0.02), a = i * 2.4 + k, down = 1.22 + 0.03 * i, l = 0.056 - 0.0025 * i, o = 0.009 - 0.0007 * i + (l / 2) * Math.cos(down); out.push({ kind: 'cone', at: [round(px + o * Math.sin(a)), round(py - (l / 2) * Math.sin(down)), round(z + o * Math.cos(a))], r: round(0.0105 - 0.0005 * i), h: round(l), segments: 3, tint: i < 2 ? 'bloom2' : 'bloom', pitch: round(Math.PI / 2 + down), yaw: round(a), material: 'leaf', ...thin }); } });
  return out;
})();
/** A low stout palm: a short trunk that nobody sees for its skirt, a wide head of stiff fans close over the ground. */
const YOUNG_PALM = (() => {
  // all come from one heart near the ground; each fan is held out on a bare stem and droops from its end, so that one sees faces of fans with stems and air between them, never a ball
  const fan = ([turn, up, stem, r, droop, tint, stalk], i) => { const a = turn + (chance(i, 3) - 0.5) * 0.24, y = tint.startsWith('dry') ? 0.56 + 0.3 * chance(i, 6) : 0.8, l = stem * 1.12, tip = up - droop, out = l * Math.cos(up) + 0.35 * r * Math.cos(tip), high = y + l * Math.sin(up) + 0.35 * r * Math.sin(tip);
    return [{ kind: 'cone', at: [round(out * Math.sin(a)), round(high), round(out * Math.cos(a))], r, h: 0.03, segments: 4, tint, pitch: round(-tip), yaw: round(a), roll: round((chance(i, 5) - 0.5) * 0.9), ...thin },
      rod([0, y, 0], [round(l * Math.cos(up) * Math.sin(a)), round(y + l * Math.sin(up)), round(l * Math.cos(up) * Math.cos(a))], 0.02, stalk)]; };
  const leaf = ['leaf', 'leaf2', 'leaf3', 'leaf2'];
  return [cyl([0, 0.4, 0], 0.34, 0.8, 'bark', { r2: 0.2, segments: 9 }),
    ...[...Array.from({ length: 6 }, (_, i) => [i * 1.047 + 0.2, 0.38 + 0.14 * (i % 2), 0.95, 1.15, 0.75, leaf[i % 4], 'stalk']), ...Array.from({ length: 5 }, (_, i) => [i * 1.257 + 0.7, 0.95 + 0.12 * (i % 2), 1.05, 1.1, 0.5, leaf[(i + 1) % 4], 'stalk']),
      [0.4, 1.42, 1.05, 0.9, 0.1, 'leaf', 'stalk'], [2.9, 1.36, 0.85, 0.75, 0.05, 'leaf3', 'stalk'], // the young ones stand
      ...Array.from({ length: 13 }, (_, i) => [i * 2.4 + 0.5, 0.1 - 0.6 * chance(i, 9), round(0.3 + 0.26 * chance(i, 8)), round(0.62 + 0.3 * chance(i, 7)), 1.05, i % 2 ? 'dry' : 'dry2', 'dry2'])].flatMap(fan)]; // the oldest hang down, dry
})();
/** Short logs set upright side by side in a bend, no two of one height, their cut ends paler. */
const EDGING = Array.from({ length: 36 }, (_, i) => { const a = -1.12 + ((i + (chance(i, 4) - 0.5) * 0.3) / 35) * 2.85, r = [0.13, 0.085, 0.16, 0.1, 0.125, 0.075, 0.175][(i * 3) % 7], h = 0.2 + 0.26 * chance(i, 5) + (i % 9 === 4 ? 0.14 : 0), R = 2.25 + (chance(i, 6) - 0.5) * 0.14, x = round(R * 1.28 * Math.sin(a)), z = round(R * Math.cos(a)), lean = { pitch: round((chance(i, 7) - 0.5) * 0.14), roll: round((chance(i, 8) - 0.5) * 0.14) };
  // split by the sun: a notch here and there runs down its side; its cut end is never quite level
  const ring = (grow) => Array.from({ length: 12 }, (_, k) => { const t = (k * Math.PI) / 6, q = r * grow * (1 + (chance(i * 13 + k, 2) - 0.5) * 0.18) * (chance(i * 13 + k, 3) < 0.22 ? 0.7 : 1); return [round(q * Math.sin(t)), round(q * Math.cos(t))]; });
  const tone = chance(i, 9), side = tone < 0.24 ? 'dark' : tone < 0.6 ? 'log2' : 'log', slab = ring(0.97);
  return [{ kind: 'loft', at: [x, -0.05, z], polygon: ring(1.08), top: ring(0.98), h: round(h + 0.05), tint: side, material: 'bark', ...lean, collide: h > 0.3 },
    { kind: 'loft', at: [round(x - lean.roll * h), round(h - 0.03), round(z + lean.pitch * h)], polygon: slab, top: ring(0.9), h: 0.05, tint: side === 'dark' ? 'log2' : 'cut', material: 'bark', pitch: round((chance(i, 14) - 0.4) * 0.5), roll: round((chance(i, 15) - 0.5) * 0.5), ...thin }]; }).flat();

export const KINDS = [
  def('desert-trailer', 'An old house trailer of the desert (4 x 11 m): thin pale walls, a flat roof, a door in its long side, one room with a counter.', ['building', 'home', 'trailer'],
    [...trailer.shapes, box([-1.5, 0.45, -0.6], [0.55, 0.9, 2.2], 'trim'), 
      box([0.3, 2.8, -2.2], [0.75, 0.6, 0.75], 'trim', thin), box([-1.93, 0.55, 0], [0.03, 0.16, 10.8], 'trim', thin), box([1.93, 0.55, -2.4], [0.03, 0.16, 5.8], 'trim', thin), box([1.95, 1.04, 2.55], [0.05, 2, 0.9], 'trim', thin), ...awning(1.9, 2.7, -1.5, 5.2, 2.3),
      // a flat deck with a rail before the door, a chair on it
      ...on('porch', [box([3, 0.02, 1.8], [2.2, 0.04, 4], 'post', thin), box([4.05, 0.95, 1.8], [0.06, 0.08, 4], 'post', thin), ...[-0.15, 1.8, 3.75].map((z) => box([4.05, 0.48, z], [0.08, 0.96, 0.08], 'post', thin)), box([2.5, 0.42, 3.4], [0.5, 0.06, 0.5], 'cloth', thin), box([2.5, 0.7, 3.62], [0.5, 0.5, 0.05], 'cloth', thin), box([2.95, 2.25, 1.6], [2.1, 0.06, 1.8], 'trim', thin)]),
      // boards over windows, a cloth on the roof held down with planks, a panel of another colour
      ...on('patched', [box([1.94, 1.45, -2.8], [0.05, 1, 1.5], 'post', thin), box([0, 1.5, 5.54], [1.9, 1, 0.05], 'post', thin), box([-0.2, 2.56, 2.2], [3.9, 0.05, 3.6], 'cloth', thin), box([-0.2, 2.62, 1], [4.2, 0.07, 0.14], 'post', thin), box([-0.2, 2.62, 3.3], [4.2, 0.07, 0.14], 'post', thin), box([1.93, 1.2, -4.6], [0.03, 2.2, 1.5], 'trim', thin)])],
    { ...HOME, side: yard }, { args: { footprint: trailer.footprint } }),
  def('desert-house', 'A low small house of the desert (9 x 7 m): plastered walls, a nearly flat roof with wide eaves, one room with a table.', ['building', 'home', 'house'],
    [...house.shapes, box([3.2, 0.38, -2.3], [1.8, 0.76, 0.9], 'floor'), box([2, 2.9, -1], [0.75, 0.5, 0.75], 'trim', thin), box([-1.74, 1.04, 3.34], [0.9, 2, 0.05], 'trim', thin),
      // a slab with a low wall of blocks and a bench; boards over windows and a cloth on the roof
      ...on('porch', [box([0.4, 0.02, 4.4], [6.4, 0.04, 2], 'floor', thin), box([2.2, 0.3, 5.35], [2.8, 0.6, 0.2], 'wall', thin), box([-2.6, 0.3, 5.35], [0.6, 0.6, 0.2], 'wall', thin), box([2.4, 0.42, 3.85], [1.5, 0.07, 0.45], 'post', thin)]),
      ...on('patched', [box([2.4, 1.45, 3.34], [2.2, 1.15, 0.05], 'post', thin), box([-2.4, 2.67, 0], [3.4, 0.05, 5], 'cloth', thin), box([-2.4, 2.72, 1.6], [3.8, 0.07, 0.14], 'post', thin), box([4.53, 1.2, -1.6], [0.04, 2, 1.7], 'trim', thin)]),
      box([-0.4, 2.45, 4.5], [6, 0.08, 2.2], 'roof', { when: 'side=awning' }), ...[-3.2, 2.4].map((x) => box([x, 1.2, 5.4], [0.12, 2.4, 0.12], 'post', { when: 'side=awning' }))],
    { ...HOME, roof: color('#a9a59b'), side: yard }, { args: { footprint: house.footprint } }),
  def('fallen-house', 'What is left of a small house: broken walls of uneven height, no roof, sand on the floor.', ['structure', 'building', 'ruin'], [...RUIN, box([0, 0.012, 0], [5.8, 0.024, 5.8], 'floor', thin), box([0.9, 0.12, 0.9], [1.6, 0.1, 0.24], 'floor', { yaw: 0.6, collide: false }), box([-1.2, 0.1, 1.4], [2.2, 0.1, 0.2], 'floor', { yaw: -0.4, collide: false })], { wall: color('#cfc4b2'), floor: color('#a8977e') }),
  def('yard-hut', 'A small shed of boards and sheet metal, open at the front.', ['structure', 'shed'],
    [box([-1.24, 1.05, 0], [0.08, 2.1, 2.2], 'wall'), box([1.24, 1.05, 0], [0.08, 2.1, 2.2], 'wall'), box([0, 1.05, -1.06], [2.4, 2.1, 0.08], 'wall'), box([-0.85, 1.05, 1.06], [0.7, 2.1, 0.08], 'wall'), box([0.85, 1.05, 1.06], [0.7, 2.1, 0.08], 'wall'), box([0, 2.16, 0], [2.8, 0.07, 2.6], 'roof')], { wall: color('#b5aa98'), roof: color('#c9c6bd') }),
  // what leans on a wall or stands beside a door: its back (z 0) goes to the wall
  def('wall-lean-boards', 'Boards, a ladder and a sheet of tin that lean on a wall.', ['clutter'], [box([-0.5, 0.85, 0.28], [0.9, 1.7, 0.05], 'tin', { pitch: -0.24, ...thin }), box([0.3, 1, 0.3], [0.22, 2.05, 0.05], 'wood', { pitch: -0.24, ...thin }), box([0.62, 0.9, 0.28], [0.16, 1.85, 0.05], 'wood', { pitch: -0.24, ...thin }), box([1.2, 1.1, 0.32], [0.06, 2.3, 0.06], 'wood', { pitch: -0.24, ...thin }), box([1.62, 1.1, 0.32], [0.06, 2.3, 0.06], 'wood', { pitch: -0.24, ...thin }), ...[0.4, 0.8, 1.2, 1.6, 2].map((y) => box([1.41, y, round(0.32 - (y - 1.1) * 0.24)], [0.4, 0.05, 0.05], 'wood', thin))], { wood: color('#9a8468'), tin: color('#a9aca8') }),
  def('wall-lean-gas', 'Two gas bottles, a cool box and a bucket beside a wall.', ['clutter'], [cyl([-0.4, 0.55, 0.3], 0.17, 1.1, 'white', thin), cyl([0, 0.55, 0.3], 0.17, 1.1, 'white', thin), box([0.75, 0.24, 0.35], [0.75, 0.48, 0.45], 'blue', thin), cyl([1.35, 0.17, 0.4], 0.16, 0.34, 'rust', thin)], { white: color('#dcd9d0'), blue: color('#4f7f96'), rust: color('#8a5236') }),
  def('wall-lean-chairs', 'Two worn garden chairs and a cable drum for a table.', ['clutter'], [...[-0.95, 0.95].flatMap((x) => [box([x, 0.4, 0.5], [0.52, 0.06, 0.5], 'seat', thin), box([x, 0.72, 0.26], [0.52, 0.55, 0.05], 'seat', thin), ...[-0.22, 0.22].map((d) => box([round(x + d), 0.2, 0.5], [0.04, 0.4, 0.46], 'leg', thin))]), cyl([0, 0.06, 0.6], 0.4, 0.06, 'wood', thin), cyl([0, 0.3, 0.6], 0.16, 0.42, 'wood', thin), cyl([0, 0.54, 0.6], 0.4, 0.06, 'wood', thin)], { seat: color('#5f9a94'), leg: color('#b9bcb8'), wood: color('#9a8468') }),
  def('old-pickup', 'An old pickup truck, sun-bleached and rusty at the edges, a load under a tarp in its bed.', ['vehicle', 'scenery'], [box([0, 0.62, 0], [1.8, 0.4, 5.2], 'paint', { collide: true }), box([0, 0.95, 1.85], [1.74, 0.34, 1.5], 'paint', { collide: true }), box([0, 1.2, 0.35], [1.7, 0.84, 1.5], 'paint', { collide: true }), box([0, 1.36, 0.36], [1.73, 0.4, 1.2], 'glass', thin), box([0, 1.36, 0.36], [1.4, 0.4, 1.54], 'glass', thin), box([0, 1.645, 0.35], [1.72, 0.06, 1.42], 'paint', thin),
    box([0, 0.98, -1.5], [1.64, 0.34, 2.1], 'load', { collide: true }), ...[-0.86, 0.86].map((x) => box([x, 1.02, -1.5], [0.08, 0.42, 2.2], 'paint', { collide: true })), box([0, 1.02, -2.56], [1.8, 0.42, 0.08], 'rust', { collide: true }), box([0, 0.55, 2.64], [1.84, 0.2, 0.1], 'rust', thin), box([0, 0.55, -2.64], [1.84, 0.18, 0.1], 'rust', thin), ...[-0.62, 0.62].map((x) => box([x, 0.92, 2.61], [0.26, 0.2, 0.04], 'lamp', thin)), ...[-0.8, 0.8].flatMap((x) => [...roller(x, 1.7), ...roller(x, -1.6)])],
    { paint: color('#e4e2dc'), rust: color('#7d5a44'), load: color('#6f7f7c'), chrome: color('#a9aaa6'), glass: color('#3a444a'), tyre: color('#2b2826'), lamp: color('#d8d3c0') }),
  def('old-car', 'A long low car of long ago, its paint gone dull in the sun. It comes as a sedan, a wagon, a coupe or a van, and whole or as a wreck without some of its wheels.', ['vehicle', 'scenery'], OLD_CAR,
    { paint: color('#d8d2c2'), rust: color('#7d5a44'), chrome: color('#a9aaa6'), glass: color('#3a444a'), tyre: color('#2b2826'), lamp: color('#d8d3c0'), shape: { type: 'enum', values: ['sedan', 'wagon', 'coupe', 'van'], default: 'sedan' }, state: { type: 'enum', values: ['whole', 'wreck'], default: 'whole' } }),
  def('fan-palm', 'A fan palm of the desert, about 8 m: a slim straight trunk, a dense round head, and under it a thick skirt of its own dry leaves.', ['plant', 'tree', 'palm'],
    [cyl([0, 3.3, 0], 0.24, 6.6, 'bark', { r2: 0.16, segments: 6 }), cyl([0, 6.05, 0], 0.17, 1.3, 'dry', { r2: 0.3, segments: 6, ...thin }), ...fans(6, -1.42, 0, 5.85, 0.74, 'dry'), ...fans(7, -1.32, 0.2, 6.3, 0.8, 'dry'), ...fans(7, -1.15, 0.6, 6.75, 0.84, 'dry'), { kind: 'sphere', at: [0, 6.85, 0], r: 0.34, segments: 5, tint: 'leaf2', ...thin }, ...fans(8, -0.72, 0.5, 6.85, 0.9, 'leaf2'), ...fans(9, -0.2, 0, 6.95, 0.95, 'leaf'), ...fans(7, 0.4, 0.3, 7, 0.92, 'leaf2'), ...fans(4, 1, 0.4, 7.05, 0.82, 'leaf')], { bark: color('#8a7763'), dry: color('#a08a66'), leaf: color('#8d9a62'), leaf2: color('#78864f') }),
  def('desert-tree', 'A loose low tree of the desert, about 6 m: a few crooked stems and grey-green leaves in clumps, with sky between them.', ['plant', 'tree', 'shade'],
    [cyl([0, 1.1, 0], 0.2, 2.2, 'bark', { r2: 0.15, segments: 5 }), cyl([0.75, 2.5, 0.25], 0.12, 2.4, 'bark', { r2: 0.06, segments: 4, roll: -0.6, ...thin }), cyl([-0.7, 2.6, -0.3], 0.12, 2.4, 'bark', { r2: 0.06, segments: 4, roll: 0.55, ...thin }),
      ...crowns([[1.5, 3, 0.7, 1.3], [-1.5, 3.3, -0.5, 1.35], [0.1, 4.3, -0.4, 1.45], [-0.7, 2.6, 1.6, 1.2], [0.9, 2.5, -1.7, 1.2]], 6, ['leaf', 'leaf2', 'leaf3'])], { bark: color('#6b5a48'), leaf: color('#697046'), leaf2: color('#7a8152'), leaf3: color('#8a8d5f') }),
  def('yard-hedge', 'A shaggy hedge of dusty bushes, 6 m long and as high as a man, along the edge of a yard.', ['plant', 'hedge', 'bush'],
    crowns([[-2.5, 0.75, 0.05, 0.96], [-1.5, 0.9, -0.1, 1.06], [-0.5, 0.72, 0.1, 0.92], [0.5, 0.92, -0.05, 1.08], [1.5, 0.78, 0.12, 0.98], [2.5, 0.85, -0.08, 1.02]], 3, ['leaf', 'leaf2', 'leaf']), { leaf: color('#6f754a'), leaf2: color('#85875a') }, { layer: 'decor' }),
  def('dry-bush', 'A low dry bush of the desert, more twigs than leaves.', ['plant', 'bush', 'scrub'], [...clump([[0, 0.28, 0, 0.42, 1.2, 0.7, 0.4]], ['leaf']), ...Array.from({ length: 13 }, (_, i) => { const up = 0.35 + (i % 4) * 0.27, turn = i * 2.4, l = 0.95 + (i % 3) * 0.15, c = (Math.cos(up) * l) / 2; return { kind: 'cone', at: [round(c * Math.sin(turn)), round(0.05 + (Math.sin(up) * l) / 2), round(c * Math.cos(turn))], r: 0.11, h: l, segments: 3, tint: i % 3 ? 'leaf2' : 'leaf', pitch: round(Math.PI / 2 - up), yaw: round(turn), ...thin }; })], { leaf: color('#9a9070'), leaf2: color('#8a8462') }, { layer: 'decor' }),
  def('fire-hall', 'A pale hall of sheet metal with a wide open gate, for the fire crew and its truck.', ['building', 'hall'], [...shed.shapes, box([0, 3.45, 6.03], [10, 0.3, 0.04], 'trim', thin), box([3.2, 0.22, -5.4], [3, 0.44, 0.5], 'trim'), box([-4.6, 0.95, -2], [0.45, 1.9, 3], 'trim')], { wall: color('#e2dfd6'), roof: color('#b5b2a9'), trim: color('#a83c2e'), glass: color('#3a444a'), floor: color('#a39a8c') }, { args: { footprint: shed.footprint } }),
  def('white-screen', 'A plain white wall, 18 m wide and 7 m high, that films are thrown on, held by posts behind it.', ['structure', 'wall', 'screen'], [box([0, 3.75, 0], [18, 6.5, 0.3], 'wall'), ...[-8, -4, 0, 4, 8].map((x) => box([x, 3.5, -0.3], [0.25, 7, 0.3], 'post')), box([0, 0.25, 0], [18, 0.5, 0.24], 'post')], { wall: color('#f6f4ee'), post: color('#8d8a82') }),
  def('sea-swing', 'Two old swings on a frame of grey poles, out in the shallow water.', ['structure', 'art'], [...[-1.7, 1.7].flatMap((x) => [-1, 1].map((k) => cyl([x, 1.45, k * 0.62], 0.07, 3.2, 'pole', { pitch: k * -0.39 }))), cyl([0, 2.9, 0], 0.08, 3.9, 'pole', { roll: 1.571, ...thin }),
    ...[-0.8, 0.8].flatMap((x) => [...[-0.24, 0.24].map((k) => box([x + k, 1.72, 0], [0.025, 2.3, 0.025], 'rope', thin)), box([x, 0.56, 0], [0.56, 0.05, 0.22], 'seat', thin)])], { pole: color('#9b948a'), rope: color('#4c463f'), seat: color('#b9503a') }),
  def('car-shade', 'A flat roof on four posts, for one car.', ['structure', 'shade'], [box([0, 2.3, 0], [3.2, 0.08, 5.8], 'roof'), ...[-1.5, 1.5].flatMap((x) => [-2.7, 2.7].map((z) => post(x, z, 2.26)))], { roof: color('#d5d4ce'), post: color('#7a6a58') }),
  def('lot-fence', 'Thin posts with wires round a lot of the town, with a way in at the front.', ['boundary', 'fence'], lotFence(15.6, 27, [2.2, 7], false), FENCE),
  def('lot-fence-wide', 'Thin posts with wires round a wide lot of the town, with a way in at the front.', ['boundary', 'fence'], lotFence(18.4, 30, [2.6, 7.6], false), FENCE),
  def('lot-fence-boards', 'Rough posts and boards along the front and sides of a lot, with a way in.', ['boundary', 'fence'], lotFence(15.6, 9, [2.2, 7], true), { post: color('#8a6f58') }),
  def('lot-fence-fallen', 'A few metres of an old wire fence that went over: posts that lean, slack wires.', ['boundary', 'fence', 'ruin'], FALLEN, FENCE),
  def('pier-landing', 'The landward end of an old pier: grey posts beside its first boards and a low step up from the sand.', ['structure', 'pier'], [...[[-1.63, 0.12, 1.25], [1.63, 0.12, 1.05], [-1.63, 4.3, 0.85], [1.63, 4.3, 0.95]].map(([x, z, h], i) => box([x, round(h / 2 - 0.1), z], [0.2, h, 0.2], 'post', { yaw: [0.08, -0.05, 0.03, 0.1][i], ...thin })), box([0, 0.06, -0.025], [3, 0.24, 0.05], 'dark', thin), box([0, 0.1, -0.29], [2.4, 0.045, 0.42], 'wood', thin), ...[-0.95, 0.95].map((x) => box([x, 0.04, -0.29], [0.12, 0.08, 0.38], 'dark', thin))], { post: color('#857d72'), wood: color('#978f83'), dark: color('#5f574d') }),
  def('pallet-stack', 'Old wooden pallets in an uneven stack.', ['clutter'], [0, 1, 2, 3, 4].flatMap((i) => { const y = i * 0.15, yaw = round(((i * 3) % 5 - 2) * 0.05); return [box([0, round(y + 0.05), 0], [1.02, 0.1, 0.82], 'dark', { yaw, collide: false }), box([0, round(y + 0.125), 0], [1.2, 0.03, 1], 'wood', { yaw })]; }), { wood: color('#9a8468'), dark: color('#4a3f34') }),
  // lamps: each lights the ground and the wall beside it at night, by its own light (the page's one map of lights)
  ...[['door-lamp', 'warm', '#ffb968', '#ffd9a0'], ['door-lamp-white', 'white', '#ffe6c8', '#fff6e6']].map(([name, tone, light, bulb]) => def(name, `A bare ${tone} bulb under a tin shade beside a door, its wire down the wall.`, ['light', 'lamp'], [box([0, 1.12, 0.02], [0.03, 2.24, 0.03], 'arm', thin), box([0, 2.24, 0.14], [0.03, 0.03, 0.26], 'arm', thin), { ...cyl([0, 2.21, 0.26], 0.14, 0.08, 'shade', thin), r2: 0.04, segments: 8 }, { kind: 'sphere', at: [0, 2.14, 0.26], r: 0.055, segments: 6, tint: 'bulb', glow: 1, ...thin }], { arm: color('#6f6a62'), shade: color('#7f8a86'), bulb: color(bulb) }, { components: { light: { color: light, range: 8, on: true, at: [0, 2.14, 0.3] } } })),
  def('tube-lamp', 'A long tube of greenish light over a shop front, its wire down the wall.', ['light', 'lamp'], [box([-0.85, 1.3, 0.02], [0.03, 2.6, 0.03], 'arm', thin), box([0, 2.62, 0.06], [1.7, 0.06, 0.12], 'shade', thin), box([0, 2.56, 0.08], [1.5, 0.045, 0.05], 'tube', { glow: 1, ...thin })], { arm: color('#6f6a62'), shade: color('#c9cbc7'), tube: color('#dcffe0') }, { components: { light: { color: '#b9f2c4', range: 8, on: true, at: [0, 2.5, 0.6] } } }),
  def('street-light', 'A street lamp on a wooden pole, its arm over the road, its light yellow.', ['street', 'light', 'lamp'], [cyl([0, 3, 0], 0.1, 6, 'mast', { r2: 0.075, segments: 7 }), box([0, 5.7, 0.75], [0.05, 0.05, 1.5], 'arm', thin), box([0, 5.68, 1.6], [0.24, 0.12, 0.5], 'shade', thin), box([0, 5.6, 1.6], [0.18, 0.05, 0.4], 'bulb', { glow: 1, ...thin })], { mast: color('#6b5a48'), arm: color('#8a8d8a'), shade: color('#8a8d8a'), bulb: color('#ffca72') }, { components: { light: { color: '#ffae4a', range: 14, on: true, at: [0, 5.5, 1.6] } } }),
  def('lit-arrow', 'An old arrow of sheet metal on a pole, edged with tubes of light, that points to the bar.', ['signage', 'light', 'landmark'], ARROW, { pole2: color('#7d7266'), sheet: color('#2f5f66'), tube: color('#ff3d22'), tube2: color('#ffd27a') }, { components: { light: { color: '#ff7048', range: 8, on: true, at: [0.4, 3.6, 0.2] } } }),
  def('yard-heap-boards', 'A heap of old boards, drums and a rusty cooker behind a house.', ['clutter'], [box([0, 0.12, 0], [2.6, 0.24, 1.1], 'wood'), box([0.2, 0.32, 0.1], [2.2, 0.16, 0.7], 'wood', { yaw: 0.35 }), box([-0.3, 0.46, 0], [1.9, 0.08, 0.3], 'wood', { yaw: -0.5 }), cyl([1.8, 0.44, 0.5], 0.29, 0.88, 'rust'), cyl([1.7, 0.44, -0.3], 0.29, 0.88, 'blue'), cyl([-1.7, 0.29, 0.6], 0.29, 0.88, 'rust', { pitch: 1.571 }), box([-1.6, 0.45, -0.5], [0.6, 0.9, 0.6], 'white')], JUNK),
  def('yard-heap-tyres', 'Old tyres, a washing machine and a broken trailer frame behind a house.', ['clutter'], [wheel(0, 0.11, 0, true), wheel(0.05, 0.33, 0.04, true), wheel(-0.03, 0.55, 0, true), wheel(0.8, 0.11, 0.3, true), wheel(0.55, 0.33, -0.62), box([-1.1, 0.42, 0.2], [0.6, 0.84, 0.6], 'white'), box([-0.6, 0.2, -1.2], [3, 0.1, 0.1], 'rust'), box([-0.6, 0.2, -0.75], [3, 0.1, 0.1], 'rust'), box([1.5, 0.3, 0.9], [0.8, 0.6, 0.5], 'wood')], JUNK),
  def('yard-heap-boat', 'A small dry boat on blocks with crates round it.', ['clutter'], [{ kind: 'loft', at: [0, 0.35, 0], polygon: [[-0.45, -1.9], [0.45, -1.9], [0.45, 1.2], [0, 2.1], [-0.45, 1.2]], top: [[-0.9, -2.1], [0.9, -2.1], [0.9, 1.3], [0, 2.7], [-0.9, 1.3]], h: 0.8, tint: 'white' }, box([0, 0.18, -1.2], [1.2, 0.36, 0.3], 'wood'), box([0, 0.18, 0.9], [1.2, 0.36, 0.3], 'wood'), box([1.5, 0.3, 0.4], [0.7, 0.6, 0.6], 'wood'), box([1.6, 0.25, -0.6], [0.6, 0.5, 0.6], 'blue')], JUNK),
  def('wall-of-old-sets', 'A long wall of old television sets, stacked four high on boards beside the street, their dead glass to the road.', ['landmark', 'art'], SETS, { case1: color('#6b4a34'), case2: color('#8d8a82'), case3: color('#4d4f52'), case4: color('#7fb0a4'), glass: color('#5d7078'), lit: color('#d8cfae'), plank: color('#8f7c63') }),
  def('welcome-board', 'A wide cream board between two thick old logs, under a little roof of shingles, that says Welcome to Bombay Beach in raised dark letters.', ['signage', 'sign'], SIGN, { post: color('#5b4b40'), bare: color('#6b5a4d'), board: color('#e6daae'), letter: color('#3d291d'), dark: color('#3a2b22'), trim: color('#7a452f'), rusty: color('#7a4a26'), tube: color('#f4ecd6'), shingle1: color('#85705e'), shingle2: color('#6c594b'), shingle3: color('#97846f'), shingle4: color('#a59b90') },
    { args: { surfaces: true }, components: { sign: { lines: ['Welcome to', 'Bombay Beach'] }, light: { color: '#ffdcae', range: 5, on: true, at: [0.12, 2.7, 0.7] } } }),
  def('aloe-bed', 'Aloes close together: thorny green and yellow leaves in rosettes, a few thin stalks with orange-red flowers.', ['aloe', 'succulent', 'scrub'], ALOES, { leaf: color('#8b9a48'), leaf2: color('#b0ad58'), leaf3: color('#b89f5e'), stalk: color('#8a5a44'), bloom: color('#c4532f'), bloom2: color('#d98a5a') }, { layer: 'decor' }),
  def('young-fan-palm', 'A young fan palm of the desert, about 3 m: stiff green fans close over the ground, and under them a skirt of its own dry leaves.', ['plant', 'palm'], YOUNG_PALM, { bark: color('#6b5846'), dry: color('#a58d62'), dry2: color('#8a7350'), leaf: color('#71884a'), leaf2: color('#5d753c'), leaf3: color('#8a9a55'), stalk: color('#93995c') }),
  def('log-edging', 'A low edging of short logs set upright side by side in a bend, no two of one height.', ['boundary', 'edging'], EDGING, { log: color('#8f7c68'), log2: color('#746353'), dark: color('#51473f'), cut: color('#a49784') }, { args: { surfaces: true } }),
  def('pier-stump', 'A dark old post of a pier that is gone.', ['structure', 'ruin'], [cyl([0, 0.55, 0], 0.15, 1.1, 'post', { segments: 6 })], { post: color('#4a3f36') }),
  // things made of what the sea left, in the manner of what stands on that beach, none a copy of a real one
  def('pipe-ribs', 'Seven bent ribs of rusty pipe in a row, smaller toward one end, high enough to walk through.', ['landmark', 'art'], Array.from({ length: 7 }, (_, i) => ({ kind: 'arch', at: [0, round(1.55 - i * 0.09), i * 1.1 - 3.3], size: [round(3.2 - i * 0.22), round(3.1 - i * 0.18), 0.12], segments: 7, tint: 'rust', collide: false })), { rust: color('#8a4f32') }),
  def('post-ring', 'A ring of old pier posts of uneven height with bright bottles on their tops.', ['landmark', 'art'], Array.from({ length: 11 }, (_, i) => { const w = (i * 2 * Math.PI) / 12, h = round(1.2 + ((i * 5) % 7) * 0.22), x = round(3.2 * Math.sin(w)), z = round(3.2 * Math.cos(w)); return [cyl([x, h / 2, z], 0.13, h, 'post'), cyl([x, h + 0.14, z], 0.06, 0.28, ['bottle1', 'bottle2', 'bottle3'][i % 3], thin)]; }).flat(), { post: color('#5a4a3c'), bottle1: color('#3f8f8b'), bottle2: color('#d9a23a'), bottle3: color('#b5482f') }),
  def('drift-figures', 'Five tall figures of drift wood and old cloth that stand close together and look out over the water.', ['landmark', 'art'], [[-2.1, 0.3, 1.9, 'cloth1'], [-1, -0.5, 2.3, 'wood'], [0.1, 0.2, 2.05, 'cloth2'], [1.2, -0.3, 2.5, 'wood'], [2.2, 0.4, 1.7, 'cloth1']].flatMap(([x, z, h, t], i) => [box([x, round(h * 0.38), z], [0.42, round(h * 0.76), 0.26], t, { yaw: round((i % 3 - 1) * 0.2) }), box([x, round(h * 0.72), z], [0.78, 0.12, 0.16], 'wood', { yaw: round((i % 2 - 0.5) * 0.5), ...thin }), cyl([x, round(h * 0.91), z], 0.13, round(h * 0.16), 'head', thin)]), { wood: color('#8f7c63'), cloth1: color('#b9ab94'), cloth2: color('#7d8f94'), head: color('#5a4a3c') }),
  def('tyre-tower', 'A leaning tower of tyres, painted in bands, with a tin star on a pole at the top.', ['landmark', 'art'], [...Array.from({ length: 13 }, (_, i) => cyl([round(Math.sin(i * 0.9) * 0.06 + i * 0.02), round(0.13 + i * 0.26), round(Math.cos(i * 1.3) * 0.06)], round(0.62 - i * 0.022), 0.25, ['tyre', 'band1', 'tyre', 'band2'][i % 4], { segments: 9 })), box([0.26, 3.9, 0], [0.06, 1.1, 0.06], 'tin', thin), ...[0, 1.047, 2.094].map((roll) => box([0.26, 4.4, 0], [1, 0.13, 0.05], 'tin', { roll, ...thin }))], { tyre: color('#2e2c2a'), band1: color('#c9654a'), band2: color('#4f9a94'), tin: color('#b9bcb8') }),
  def('tin-sails', 'Three masts of drift wood with sails of old sheet metal, set in the salt like a ship that is not there.', ['landmark', 'art'], [[-2.2, 2.6, 1.4, 'tin'], [0, 3.8, 2, 'rust'], [2, 2.9, 1.5, 'white']].flatMap(([z, h, w, t]) => [post(0, z, h, 'wood', 0.14), box([round(w / 2 + 0.05), round(h * 0.6), z], [w, round(h * 0.55), 0.04], t, thin), box([round(w / 2), round(h * 0.89), z], [round(w * 1.15), 0.07, 0.07], 'wood', thin)]), { wood: color('#8f7c63'), tin: color('#b9bcb8'), rust: color('#9a5a3a'), white: color('#e4e0d4') }),
].map(worn);
