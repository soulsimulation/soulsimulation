// #10951: whether a double click means "take me inside", and where to: the first solid thing drawn under the mouse, the
// building it is part of, the storey and the room the mouse points into (a roof: the building's topmost room that fits).
//
// - Inside, where a camera fits: a person's eyes over that room's floor, at the place and the heading with the widest
//   view of the room, what was clicked and the Souls there in the picture; never in a thing, a body or a wall.
// - Else the doorstep: before the nearest door to the outside, at eye height, facing it. Without a door this file has no
//   answer, and camera/landing.ts sets the visitor down before the side that was clicked.
// - Out again: from inside, a window or a door to the outside leads out in front of it, looking away from the house; a
//   door between two rooms leads into the other one; a bare wall leads nowhere.
// - The way there goes through an open door in the light where one leads there (`throughDoor`); else the page cuts to dark.
//
// Rooms come from the world's own nodes where it has them (`roomsOf`: every building of the engine's own kinds). A thing a
// player made is only drawn: there a room is what the rays find behind the wall that was clicked (`drawnRoom`): a floor
// with a roof over it, walls round a good part of it, and a way to look out (a closed box is no room).
//
// Pure: the drawn world is asked through a probe, as in camera/landing.ts. A drawn face stops a ray from its front only, so
// every question about a wall is asked from both sides.
import { rotate, worldPose, type MapNode } from './space-map/inputs.ts';
import type { Click, Landing, LandingWorld } from './landing.ts';
import type { V3 } from './place-shot.ts';

type XZ = readonly [x: number, z: number];
/** A standing box: its middle, half its sides, its turn, its lower and upper end. */
export type Box = { x: number; z: number; hx: number; hz: number; yaw: number; y0: number; y1: number };
/** An opening in a wall: its middle (y: the floor), the unit way through it on the ground, half its width, its lower and
 *  upper edge, and the rooms on both sides (`b` is where `way` leads; null: the outside). */
export type Opening = { at: V3; way: V3; half: number; y0: number; y1: number; a: string | null; b: string | null; window: boolean };
export type Room = { id: string; building: string; ring: XZ[]; y0: number; y1: number; area: number };
export type Building = { rooms: Room[]; openings: Opening[]; things: Map<string, Box[]> };
export type Entry = { how: 'inside' | 'doorstep' | 'out'; to: Landing; /** What the camera turns round there. */ pivot: V3; room: string | null;
  /** The click met the floor or a thing in this room, not a wall: a landing before that (landing.ts) goes first when it ends in this room. */ met?: boolean;
  /** The door or window the look went through, when that is nearer than the clicked point: the way there goes no farther in the light. */ by?: V3 };

const DEG = Math.PI / 180;
export const ENTER = {
  /** The eye over a room's floor and over the ground outside (m); the pitch (radians). */
  eye: 1.6, outside: 1.7, pitch: -4 * DEG,
  /** Room round the eye in a room: from walls and things, over it, and from a body (m). A smaller room has none that fits. */
  clear: 0.35, headroom: 0.2, body: 1,
  /** The least that is open in the middle of the picture, what counts as far, and what a window or a door in the wall adds (m). */
  open: 1.4, far: 10, light: 2.5,
  /** A wall is at most this thick (m): how far behind the clicked point its room is looked for. */
  wall: 2.2,
  /** In a hall or a dome one stands this near the place the mouse points at (m). */
  near: 12,
  /** Out by an opening: this far before it (m), tried in this order. */
  leave: [3, 4.5, 2.4, 6, 8, 1.8],
  /** Before a door: tried in this order (m), and turned to its side by these (radians). */
  step: [3, 2.4, 4.5, 1.8], aside: [0, 25 * DEG, -25 * DEG, 50 * DEG, -50 * DEG],
  /** A room that is only drawn: how many of 24 looks round must meet a wall, its least floor (m²), its highest roof (m). */
  walls: 8, floor: 2, roof: 12,
} as const;
const E = ENTER, DOWN: V3 = [0, -1, 0], UP: V3 = [0, 1, 0], N = 24;
const dir = (yaw: number, pitch = 0): V3 => [Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), -Math.cos(yaw) * Math.cos(pitch)];
const ROUND = Array.from({ length: N }, (_, i) => (i * 2 * Math.PI) / N);
const go = (p: V3, u: V3, d: number): V3 => [p[0] + u[0] * d, p[1] + u[1] * d, p[2] + u[2] * d];
const back = (u: V3): V3 => [-u[0], -u[1], -u[2]];
const wrap = (a: number) => Math.atan2(Math.sin(a), Math.cos(a));
const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));

// ---- rooms of the world's own nodes

/** What makes a room and a window here, whatever they are called: an outline with a height is a hollow one stands in; a width, a
 *  height and a sill are an opening in a wall (the engine reads the same fields: v2/crates/sim/src/setdown). In mm. */
const WIDTH = 8, HEIGHT = 9, SILL = 10;
const field = (n: MapNode, k: number) => Number(n.fields?.[k] ?? 0) || 0;
const hollow = (n: MapNode) => (n.outline?.length ?? 0) >= 3 && field(n, HEIGHT) > 0, opening = (n: MapNode) => field(n, WIDTH) > 0 && field(n, HEIGHT) > 0 && n.fields?.[SILL] !== undefined;
type Nodes = ReadonlyMap<string, MapNode & { course?: unknown; roam?: unknown }>;
/** Whether a node or what it stands on goes about (a bus, a cable car, a thing in a hand): nobody is set down in it. */
function moves(nodes: Nodes, n: ReturnType<Nodes['get']>): boolean { for (let i = 0; n && i < 32; i++) { if (n.course || n.roam || n.soul) return true; n = n.parent === null ? undefined : nodes.get(n.parent); } return false; }
const areaOf = (r: readonly XZ[]) => Math.abs(r.reduce((s, [x, z], i) => { const [u, v] = r[(i + 1) % r.length]; return s + x * v - u * z; }, 0)) / 2;
/** Every room of the world that stands still. */
export function roomsOf(nodes: Nodes): Room[] {
  const out: Room[] = [], still = new Map<string, boolean>();
  for (const n of nodes.values()) {
    if (!hollow(n) || n.parent === null) continue;
    const building = nodes.get(n.parent)?.parent ?? n.parent; if (!still.has(building)) still.set(building, !moves(nodes, nodes.get(building)));
    const at = still.get(building) ? worldPose(nodes, n.id) : null; if (!at) continue;
    const ring = n.outline!.map(([x, z]): XZ => { const p = rotate(at.q, [x / 1000, 0, z / 1000]); return [at.p[0] + p[0], at.p[2] + p[2]]; });
    out.push({ id: n.id, building, ring, y0: at.p[1], y1: at.p[1] + field(n, HEIGHT) / 1000, area: areaOf(ring) });
  }
  return out;
}
/** The rooms of one building with its doors, its windows and what stands in it. */
export function buildingOf(nodes: Nodes, all: readonly Room[], id: string): Building {
  const rooms = all.filter((r) => r.building === id), of = new Set(rooms.map((r) => r.id)), openings: Opening[] = [], things = new Map<string, Box[]>();
  const open = (at: V3, way: V3, half: number, y0: number, y1: number, window: boolean) => {
    const side = (d: number) => [0.35, 0.6, 0.9, 1.6, 2.6].map((k) => roomAt(rooms, go([at[0], y0 + (window ? 0.2 : 1), at[2]], way, d * k))?.id).find((r) => r) ?? null, a = side(-1), b = side(1);
    if (a !== b) openings.push(a ? { at, way, half, y0, y1, a, b, window } : { at, way: back(way), half, y0, y1, a: b, b: a, window });
  };
  for (const n of nodes.values()) {
    const window = of.has(n.parent ?? '') && opening(n), own = n.id === id || of.has(n.id);
    // a room's doorways stand in its floor's frame, not in its own (all 815 of a recorded town do), at the room's height
    if (window || own && n.doorways?.length) { const p = worldPose(nodes, of.has(n.id) ? n.parent! : n.id), base = of.has(n.id) ? rooms.find((r) => r.id === n.id)!.y0 : p?.p[1] ?? 0; if (p) {
      const turned = (yaw: number) => { const v = rotate(p.q, [Math.sin(yaw), 0, Math.cos(yaw)]), l = Math.hypot(v[0], v[2]) || 1; return [v[0] / l, 0, v[2] / l] as V3; };
      if (window) { const y = p.p[1] + field(n, SILL) / 1000; open(p.p, turned(0), field(n, WIDTH) / 2000, y, y + field(n, HEIGHT) / 1000, true); }
      else for (const [x, z, yaw, wide, high] of n.doorways!) { const q = rotate(p.q, [x / 1000, 0, z / 1000]); open([p.p[0] + q[0], base, p.p[2] + q[2]], turned((yaw / 1000) * DEG), (wide || 900) / 2000, base, base + (high || 2100) / 1000, false); }
    } }
    if (!n.solids?.length || own) continue;
    let room = n.parent; for (let i = 0; room && !of.has(room) && i < 6; i++) room = nodes.get(room)?.parent ?? null;
    const p = room && of.has(room) ? worldPose(nodes, n.id) : null; if (!p) continue;
    const x = rotate(p.q, [1, 0, 0]), yaw = Math.atan2(-x[2], x[0]), boxes = things.get(room!) ?? []; things.set(room!, boxes);
    for (const [cx, cz, hx, hz, turn, y0, y1] of n.solids) { const c = rotate(p.q, [cx / 1000, 0, cz / 1000]); if (hx > 0 && hz > 0 && y1 > y0) boxes.push({ x: p.p[0] + c[0], z: p.p[2] + c[2], hx: hx / 1000, hz: hz / 1000, yaw: yaw + (turn / 1000) * DEG, y0: p.p[1] + y0 / 1000, y1: p.p[1] + y1 / 1000 }); }
  }
  return { rooms, openings, things };
}
const within = (r: readonly XZ[], x: number, z: number) => { let inside = false; r.forEach(([a, b], i) => { const [c, d] = r[(i + 1) % r.length]; if (b > z !== d > z && x < ((c - a) * (z - b)) / (d - b) + a) inside = !inside; }); return inside; };
/** How far (x, z) is from the outline. */
const toEdge = (r: readonly XZ[], x: number, z: number) => r.reduce((least, [a, b], i) => { const [c, d] = r[(i + 1) % r.length], l = (c - a) ** 2 + (d - b) ** 2, t = l ? clamp(((x - a) * (c - a) + (z - b) * (d - b)) / l, 0, 1) : 0; return Math.min(least, Math.hypot(x - a - t * (c - a), z - b - t * (d - b))); }, Infinity);
/** How far it is from (x, z) inside the outline to its edge, along a way on the ground. */
const toWall = (r: readonly XZ[], x: number, z: number, u: V3) => r.reduce((least, [a, b], i) => { const [c, d] = r[(i + 1) % r.length], ex = c - a, ez = d - b, k = u[0] * ez - u[2] * ex; if (Math.abs(k) < 1e-9) return least; const t = ((a - x) * ez - (b - z) * ex) / k, s = ((a - x) * u[2] - (b - z) * u[0]) / k; return t > 1e-6 && s >= -1e-6 && s <= 1 + 1e-6 ? Math.min(least, t) : least; }, Infinity);
/** The room that holds a point; `more`: also this far over its ceiling or under its floor. */
const roomAt = (rooms: readonly Room[], p: V3, more = 0.05) => rooms.find((r) => p[1] >= r.y0 - more && p[1] <= r.y1 + more && within(r.ring, p[0], p[2])) ?? null;
/** How far a ray goes before it meets one of the boxes, as the drawn ones may not be there yet. */
function toBox(boxes: readonly Box[], p: V3, u: V3, far: number): number | null {
  let first = far;
  for (const b of boxes) {
    const c = Math.cos(b.yaw), s = Math.sin(b.yaw), x = p[0] - b.x, z = p[2] - b.z, o = [x * c - z * s, p[1], x * s + z * c], v = [u[0] * c - u[2] * s, u[1], u[0] * s + u[2] * c], lo = [-b.hx, b.y0, -b.hz], hi = [b.hx, b.y1, b.hz];
    let t0 = 0, t1 = first; for (let i = 0; i < 3 && t0 <= t1; i++) { if (Math.abs(v[i]) < 1e-9) { if (o[i] < lo[i] || o[i] > hi[i]) t1 = -1; continue; } const a = (lo[i] - o[i]) / v[i], e = (hi[i] - o[i]) / v[i]; t0 = Math.max(t0, Math.min(a, e)); t1 = Math.min(t1, Math.max(a, e)); }
    if (t0 <= t1) first = Math.min(first, t0);
  }
  return first < far ? first : null;
}

/** The room behind the first window a look goes in at, within `far`, or an open door of a room with windows (one without is a
 *  pavilion, and the look goes on through it). */
function throughWindow(whole: (id: string) => Building, all: readonly Room[], eye: V3, ray: V3, far: number): Room | null {
  const met = all.map((r) => ({ r, t: toWall(r.ring, eye[0], eye[2], ray) })).filter(({ r, t }) => t < far && eye[1] + ray[1] * t > r.y0 && eye[1] + ray[1] * t < r.y1).sort((a, b) => a.t - b.t).slice(0, 3);
  for (const { r, t } of met) { const x = go(eye, ray, t); const own = whole(r.building).openings.filter((o) => o.a === r.id || o.b === r.id); if (own.some((o) => o.window) && own.some((o) => lies(o, x))) return r; }
  return null;
}
/** Whether a point on a wall lies in an opening of it. */
const lies = (o: Opening, x: V3) => { const u = x[0] - o.at[0], v = x[2] - o.at[2]; return Math.abs(u * o.way[0] + v * o.way[2]) < 0.6 && Math.abs(-u * o.way[2] + v * o.way[0]) < o.half + 0.15 && x[1] > o.y0 - 0.2 && x[1] < o.y1 + 0.2; };

// ---- where a camera fits

/** Whether nothing solid stands between two points, from either side. */
const clearLine = (w: LandingWorld, a: V3, b: V3) => { const l = Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]); if (l < 1e-6) return true; const u: V3 = [(b[0] - a[0]) / l, (b[1] - a[1]) / l, (b[2] - a[2]) / l]; return w.solid(a, u, l) === null && w.solid(b, back(u), l) === null; };
/** Nothing within `clear` round the eye, from either side, and room over it; and no solid body it is in the middle of: of a
 *  block one meets the outsides on the way in, and nothing on the way out. */
export function stands(w: LandingWorld, eye: V3, clear: number, body: number, high: number): boolean {
  if (w.bodies.some((b) => Math.hypot(b.at[0] - eye[0], b.at[2] - eye[2]) < body && Math.abs(b.at[1] + high - eye[1]) < 2) || w.solid(eye, UP, E.headroom) !== null || !clearLine(w, eye, go(eye, DOWN, high - 0.45))) return false;
  let hidden = 0;
  for (let i = 0; i < N; i += 3) { const u = dir(ROUND[i]), out = w.solid(eye, u, 6), l = out ?? 6, into = w.solid(go(eye, u, l), back(u), l); if (l < clear || into !== null && l - into < clear) return false; if (into !== null && into < l - 0.02) hidden++; }
  return hidden < 6;
}

type Sight = { eye: V3; yaw: number; score: number };
/** The world, and whether the time to choose is over. */
type Timed = LandingWorld & { late?: () => boolean };
/** The best view of a room: a grid of places and 24 headings judged on its outline and its things alone, then the best of them on
 *  the drawn scene. `seen`: what should be in the picture; `seed`: the place the mouse points at. */
function bestView(w: Timed, c: Click, r: Room, boxes: readonly Box[], seed: XZ, seen: V3 | null, ways: readonly Opening[] = [], memo?: Map<string, unknown>): Sight | null {
  // a window or a door in the picture gives light and shows where one is: worth a few metres of room
  const past = (eye: V3, u: V3, l: number) => (ways.some((o) => lies(o, go(eye, u, l))) ? l + E.light : l);
  const xs = r.ring.map((p) => p[0]), zs = r.ring.map((p) => p[1]), big = r.area > 4 * E.near ** 2, x0 = Math.max(Math.min(...xs), big ? seed[0] - E.near : -Infinity), x1 = Math.min(Math.max(...xs), big ? seed[0] + E.near : Infinity), z0 = Math.max(Math.min(...zs), big ? seed[1] - E.near : -Infinity), z1 = Math.min(Math.max(...zs), big ? seed[1] + E.near : Infinity);
  const step = clamp(Math.sqrt(((x1 - x0) * (z1 - z0)) / 70), 0.3, 2), wide = Math.atan(c.half * c.aspect), y = r.y0 + E.eye, souls = w.bodies.filter((b) => within(r.ring, b.at[0], b.at[2]) && Math.abs(b.at[1] - r.y0) < 1.2);
  if (r.y1 - r.y0 < E.eye + E.headroom) return null;
  const list = kept(memo, `v ${r.id} ${r.ring[0]} ${r.y0} ${seed} ${seen}`, () => { const list: Sight[] = []; for (let x = x0 + step / 2; x < x1; x += step) for (let z = z0 + step / 2; z < z1; z += step) {
    if (!within(r.ring, x, z) || toEdge(r.ring, x, z) < E.clear || boxes.some((b) => { const u = x - b.x, v = z - b.z, k = Math.cos(b.yaw), s = Math.sin(b.yaw); return b.y0 < y + E.headroom && b.y1 > r.y0 + 0.3 && Math.abs(u * k - v * s) < b.hx + E.clear && Math.abs(u * s + v * k) < b.hz + E.clear; })) continue;
    const eye: V3 = [x, y, z], open = ROUND.map((a) => { const u = dir(a), l = toWall(r.ring, x, z, u); return Math.min(E.far, toBox(boxes, eye, u, l) ?? past(eye, u, l)); });
    const put = (yaw: number, more = 0) => {
      let sum = 0, n = 0; ROUND.forEach((a, i) => { if (Math.abs(wrap(a - yaw)) <= Math.max(wide, 8 * DEG)) { sum += open[i]; n++; } });
      const mid = open[Math.round((((yaw / (2 * Math.PI)) % 1) + 1) * N) % N]; if (mid < E.open) return;
      const inView = (p: V3, lo: number) => { const d = Math.hypot(p[0] - x, p[2] - z); return d > lo && d < E.far && Math.abs(wrap(Math.atan2(p[0] - x, z - p[2]) - yaw)) < wide * 0.85; };
      const score = sum / Math.max(1, n) + Math.min(mid, 4) * 0.3 + 0.25 * Math.cos(yaw - c.yaw) + (seen && inView(seen, 0.8) ? 1 : 0) + Math.min(3, souls.filter((b) => inView(b.at, 1.3)).length * 1.5) - (big ? 0.15 * Math.hypot(x - seed[0], z - seed[1]) : 0) + more;
      list.push({ eye, yaw: wrap(yaw), score });
    };
    for (const a of ROUND) put(a);
    if (seen) put(Math.atan2(seen[0] - x, z - seen[2])); for (const b of souls.slice(0, 4)) put(Math.atan2(b.at[0] - x, z - b.at[2]));
  }
  return list.sort((a, b) => b.score - a.score); });
  const asked = new Map<V3, V3 | null>(); let best: Sight | null = null, tried = 0;
  for (const s of list) {
    if (w.late?.() || best && s.score + 0.8 < best.score || asked.size > 24 || tried > 40) break;
    let eye = asked.get(s.eye);
    if (eye === undefined) {
      // the floor there: a stairwell has none, a thing the page draws and the nodes do not name is stood on by nobody
      const d = w.solid(s.eye, DOWN, big ? 6 : E.eye + 0.4), g = w.ground(s.eye[0], s.eye[2]), hit = d === null ? -Infinity : y - d, floor = big && g !== null ? Math.max(hit, g) : hit;
      const at: V3 = [s.eye[0], floor + E.eye, s.eye[2]], fits = floor > -Infinity && (big ? floor < r.y0 + 6 : Math.abs(floor - r.y0) < 0.25) && (g === null || at[1] > g + 1.2) && stands(w, at, E.clear, E.body, E.eye);
      asked.set(s.eye, eye = fits ? at : null);
    }
    if (!eye) continue; tried++;
    // what the drawn scene shows in that heading: a shut door leaf, a shelf the nodes call flat
    let open = 0, mid: number = E.far; const look = [-0.8, -0.4, 0, 0.4, 0.8]; for (const k of look) { const u = dir(s.yaw + Math.atan(k * c.half * c.aspect), E.pitch), l = w.solid(eye, u, E.far) ?? E.far; open += Math.min(l, past(eye, u, toWall(r.ring, eye[0], eye[2], u)) + 0.5) / look.length; if (!k) mid = l; }
    if (mid < E.open) continue;
    const score = Math.min(s.score, open + s.score * 0.3 + 1) - Math.max(0, 3 - mid) * 0.8 - (seen && !clearLine(w, eye, go(eye, [(seen[0] - eye[0]), (seen[1] + 0.05 - eye[1]), (seen[2] - eye[2])], 0.85)) ? 0.6 : 0);
    if (!best || score > best.score) best = { eye, yaw: s.yaw, score };
  }
  return best;
}
const inside = (r: Room, v: Sight, seen: V3 | null): Entry => { const u = dir(v.yaw, E.pitch), d = seen ? clamp((seen[0] - v.eye[0]) * u[0] + (seen[2] - v.eye[2]) * u[2], 2.1, 6) : clamp(toWall(r.ring, v.eye[0], v.eye[2], u), 2.1, 6); return { how: 'inside', to: { eye: v.eye, yaw: v.yaw, pitch: E.pitch }, pivot: go(v.eye, u, d), room: r.id || null }; };

// ---- before a door

/** What one stands on outside at (x, z), near the height `y`. */
function floorOut(w: LandingWorld, x: number, z: number, y: number): number | null { const g = w.ground(x, z), top = Math.max(y, g ?? y) + 1.9, d = w.solid([x, top, z], DOWN, top - Math.min(y, g ?? y) + 4), h = d === null ? null : top - d; return h === null ? g : g === null ? h : Math.max(g, h); }
/** Before an opening, on the outside: facing it (`turned` 0) or looking away from the house. */
function before(w: Timed, rooms: readonly Room[], o: Opening, away: boolean): Landing | null {
  const out = o.b === null ? o.way : back(o.way), base = Math.atan2(out[0], -out[2]), front: V3 = [o.at[0] + out[0] * 0.5, 0, o.at[2] + out[2] * 0.5]; let best: Landing | null = null, most = -Infinity;
  const g = floorOut(w, front[0], front[2], o.at[1]) ?? o.at[1], over = Math.max(0, o.at[1] - g), steps = away ? E.leave : over > 1 ? [over * 2.2, over * 1.6, ...E.step] : E.step;
  for (const far of steps) for (const aside of E.aside) {
    if (w.late?.()) return best;
    const u = dir(base + aside), x = o.at[0] + u[0] * far, z = o.at[2] + u[2] * far, y = floorOut(w, x, z, over > 1 ? g : o.at[1]); if (y === null || y - o.at[1] > 1.2) continue;
    const eye: V3 = [x, y + E.outside, z]; if (roomAt(rooms, eye, 0.5) || !stands(w, eye, 0.5, 1.2, E.outside)) continue;
    const door: V3 = [front[0], away ? eye[1] : o.at[1] + 1.2, front[2]]; if (!clearLine(w, eye, door) && !away) continue;
    if (!away) return { eye, yaw: wrap(base + aside + Math.PI), pitch: clamp(Math.atan2(door[1] - eye[1], far), -8 * DEG, 14 * DEG) };
    // straight on is best; a tree or a wall across the picture is worse than a step aside or a turn
    for (const turn of [0, 30, -30, 60, -60].map((d) => d * DEG)) {
      const [l, a, m, b, q] = [-24, -10, 0, 10, 24].map((d) => w.solid(eye, dir(base + turn + d * DEG, -2 * DEG), 8) ?? 8), open = Math.min(a, m, b) + Math.min(l, q) * 0.6 - (Math.abs(turn) + Math.abs(aside)) * 1.5;
      if (open > most) { most = open; best = { eye, yaw: wrap(base + turn), pitch: E.pitch }; } if (open >= 12.7) return best;
    }
  }
  return best;
}

// ---- a room that is only drawn

/** Behind the clicked face: a floor with a roof over it, walls round a good part of it and a way to look out; null: there is none. */
export function drawnRoom(w: Timed, c: Click, thing: { center: V3; radius: number } | null): { room: Room; seed: XZ } | null {
  const p = c.point, n = c.normal; if (!n) return null;
  const flat = Math.hypot(n[0], n[2]), seeds: V3[] = [];
  if (Math.abs(n[1]) < 0.6) for (const d of [1.1, 2, 3.2]) for (const up of [0, 1.5]) {
    const s: V3 = [p[0] - (n[0] / flat) * d, p[1] + up, p[2] - (n[2] / flat) * d], wall = w.solid(s, [n[0] / flat, 0, n[2] / flat], d);
    if (up || wall === null || wall > d - 0.7) seeds.push(s);  // else the clicked thing is thin, and this is behind it
  }
  if (n[1] > 0.3) { seeds.push([p[0], p[1] - 0.3, p[2]]); if (thing) seeds.push([(p[0] + thing.center[0]) / 2, p[1] - 0.3, (p[2] + thing.center[2]) / 2]); for (const [x, z] of [[2, 0], [-2, 0], [0, 2], [0, -2]]) seeds.push([p[0] + x, p[1] - 0.3, p[2] + z]); }
  for (const s of seeds) {
    if (w.late?.()) break;
    if (thing && Math.hypot(s[0] - thing.center[0], s[2] - thing.center[2]) > thing.radius) continue;  // the room of a house behind a fence is not the fence's
    let from = s[1];
    for (let storey = 0; storey < 3; storey++) {
      const d = w.solid([s[0], from, s[2]], DOWN, 14), g = w.ground(s[0], s[2]), y = Math.max(d === null ? -Infinity : from - d, g ?? -Infinity); if (y === -Infinity || y > from) break;
      const eye: V3 = [s[0], y + E.eye, s[2]], roof = w.solid([s[0], y + 0.6, s[2]], UP, E.roof), room = roof !== null && roof + 0.6 > E.eye + E.headroom ? around(w, eye, y, roof + 0.6) : null;
      if (room) return { room, seed: [s[0], s[2]] };
      if (d === null) break; from -= d + 0.05;
    }
  }
  return null;
}
function around(w: LandingWorld, eye: V3, floor: number, high: number): Room | null {
  const ring: XZ[] = []; let walls = 0, hollow = 0, open = false;
  for (const a of ROUND) {
    const u = dir(a), d = w.solid(eye, u, E.far); let l = d ?? E.far;
    const into = w.solid(go(eye, u, l), back(u), l); if (into !== null && into < l - 0.6) hollow++;  // a face that is there from outside only: the inside of a block
    if (d === null) { open = true; for (let s = 1; s <= E.far; s += 1.2) if (w.solid(go(eye, u, s), UP, high + 2) === null) { l = Math.max(0.3, s - 0.9); break; } }
    else if (w.solid(go(eye, u, d * 0.85), UP, high + 2) !== null) walls++; else l *= 0.6;
    ring.push([eye[0] + u[0] * l, eye[2] + u[2] * l]);
  }
  const area = areaOf(ring); if (walls < E.walls || hollow > 4 || area < E.floor) return null;
  for (const up of [-0.7, -0.2, 0.4]) { if (open) break; for (const a of ROUND) if (w.solid([eye[0], eye[1] + up, eye[2]], dir(a + 0.06), 25) === null) { open = true; break; } }
  return open ? { id: '', building: '', ring, y0: floor, y1: floor + high, area } : null;
}

// ---- the click

export type Ask = { click: Click; world: LandingWorld; nodes: Nodes | null; /** The thing that was clicked (a node's id), when the page knows it. */ thing: string | null;
  /** The page's own scattered trees and rocks: under a fir's crown is no room. */ wild?: boolean;
  /** What needs no ray, kept for a choice made in slices (landing.ts, `choosing`), which asks again from the start each time. */ memo?: Map<string, unknown> };
const kept = <T>(memo: Map<string, unknown> | undefined, key: string, make: () => T): T => { if (memo?.has(key)) return memo.get(key) as T; const v = make(); memo?.set(key, v); return v; };
/** The room a point is in. */
export const roomIn = (nodes: Nodes, p: V3, memo?: Map<string, unknown>) => roomAt(kept(memo, 'rooms', () => roomsOf(nodes)), p, 0.3)?.id ?? null;
/** Where this click leads into or out of a building; 'stay': it means nothing (a bare wall from inside); null: it is no click on a
 *  building, or nobody can stand in it or before a door of it. */
export function enterBuilding({ click: c, world, nodes, thing, wild, memo }: Ask): Entry | 'stay' | null {
  if (c.soul || wild) return null;  // what is under the mouse decides: a Soul before a wall is the Soul, a tree is the tree
  // when the time to choose is over (landing.ts, `choosing`): the best so far, and no further room is looked at
  let asked = 0; const w: Timed = { ...world, late: () => world.cut !== undefined && asked > world.cut, solid: (from, u, far) => { asked++; return world.solid(from, u, far); } };
  const p = c.point, off: V3 = [p[0] - c.eye[0], p[1] - c.eye[1], p[2] - c.eye[2]], l = Math.hypot(...off) || 1, ray: V3 = [off[0] / l, off[1] / l, off[2] / l], all = nodes ? kept(memo, 'rooms', () => roomsOf(nodes)) : [], whole = (id: string) => kept(memo, `b ${id}`, () => buildingOf(nodes!, all, id));
  const enter = (b: Building, order: readonly Room[], seed: V3, seen: V3 | null) => {
    for (const r of order.slice(0, 8)) {
      if (w.late?.()) break;
      const n = r.ring.length, mx = r.ring.reduce((t, q) => t + q[0] / n, 0), mz = r.ring.reduce((t, q) => t + q[1] / n, 0);
      // in a dome near the place; where nobody can stand there (its ribs, a pool), farther in
      for (const k of r.area > 4 * E.near ** 2 ? [0, 0.4, 1] : [0]) {
        const s = r === order[0] && !k ? seen : null, v = bestView(w, c, r, b.things.get(r.id) ?? [], [seed[0] + (mx - seed[0]) * k, seed[2] + (mz - seed[2]) * k], s, b.openings.filter((o) => o.a === r.id || o.b === r.id), memo); if (v) return inside(r, v, s);
      }
    }
    return null;
  };
  const step = (b: Building, at: V3) => { const low = Math.min(...b.rooms.map((r) => r.y0)), up = (o: Opening) => (o.at[1] > low + 1 ? 100 : 0);  // a balcony's door last
    for (const o of b.openings.filter((o) => !o.window && o.b === null).sort((x, y) => up(x) - up(y) || Math.hypot(x.at[0] - at[0], (x.at[1] - at[1]) / 2, x.at[2] - at[2]) - Math.hypot(y.at[0] - at[0], (y.at[1] - at[1]) / 2, y.at[2] - at[2]))) { const to = before(w, b.rooms, o, false); if (to) return { how: 'doorstep' as const, to, pivot: [o.at[0], o.at[1] + 1.2, o.at[2]] as V3, room: null }; } return null; };
  const here = roomAt(all, c.eye, 0.3), there = roomAt(all, p);
  if (here && nodes) {
    if (there === here && !(c.normal && Math.abs(c.normal[1]) < 0.5 && toEdge(here.ring, p[0], p[2]) < 0.25)) return null;  // its floor, or a thing in it
    const b = whole(here.building), t = toWall(here.ring, c.eye[0], c.eye[2], ray), x = go(c.eye, ray, t);  // where the look leaves the room
    const o = Number.isFinite(t) && b.openings.find((o) => (o.a === here.id || o.b === here.id) && lies(o, x));
    if (o) {
      const next = o.a === here.id ? o.b : o.a; if (next === null) { const to = before(w, b.rooms, o, true); return to && { how: 'out', to, pivot: go(to.eye, dir(to.yaw, to.pitch), 8), room: null, by: x }; }
      const on = there && there !== here ? there : null; const at = enter(b, [on ?? b.rooms.find((r) => r.id === next)!], on ? p : o.at, on ? p : null); return at && { ...at, by: x };
    }
    if (there && there !== here) return there.building === here.building ? enter(b, [there], p, p) : null;
    return l - t < 0.8 && here.area < 4 * E.near ** 2 ? 'stay' : null;
  }
  const node = nodes && thing ? nodes.get(thing) ?? null : null; let owner: string | null = null;
  if (node) for (let n: typeof node | null = node, i = 0; n && i < 32; i++) { if (all.some((r) => r.building === n!.id)) { owner = n.id; break; } n = n.parent === null ? null : nodes!.get(n.parent) ?? null; }
  // a shell that is a thing of its own (a dome's glass) belongs to the room it stands round
  const t = c.thing; if (node && !owner && t) owner = all.find((r) => { const n = r.ring.length, wide = Math.sqrt(r.area / Math.PI); return wide > t.radius * 0.35 && wide < t.radius * 1.2 && Math.hypot(r.ring.reduce((s, q) => s + q[0] / n, 0) - t.center[0], r.ring.reduce((s, q) => s + q[1] / n, 0) - t.center[2]) < t.radius * 0.3; })?.building ?? null;
  // a look in at a window goes into that room, also where it leaves by another window and meets the ground behind the house; a
  // thing seen through both (a mill, a tree) is itself what was clicked
  const pane = nodes && !there && (owner || !node?.solids?.length) && throughWindow(whole, all, c.eye, ray, l);
  const glass = pane && owner && pane.building !== owner ? null : pane;  // a house behind a house
  // nobody says what was clicked: the building only when its own wall or roof is there, not the ground or a thing before it
  const own = (r: Room) => within(r.ring, p[0], p[2]) || !!c.normal && toEdge(r.ring, p[0], p[2]) < (Math.abs(c.normal[1]) < 0.7 ? 0.7 : p[1] > r.y1 - 0.5 ? 1.2 : 0);
  if (nodes && all.length && (glass || there || owner || !t && all.some((r) => p[1] > r.y0 - 0.6 && p[1] < r.y1 + 9 && own(r)))) {
    // seen through a window or an open door; else the first room behind the face, along the look and then straight in
    const ways: V3[] = [ray, ...(c.normal && Math.abs(c.normal[1]) < 0.7 ? [back(c.normal)] : [])]; let room = there ?? (glass || null);
    for (const u of ways) for (let d = 0.1; d <= E.wall && !room; d += 0.1) { const r = roomAt(all, go(p, u, d), 0.15); if (r && (!owner || r.building === owner)) room = r; }
    // a roof, a gable, a chimney: the building under it, from the top
    const under = room ? null : all.filter((r) => (owner ? r.building === owner : p[1] > r.y0 && p[1] < r.y1 + 9 && own(r)))[0];
    const id = room?.building ?? under?.building;
    if (id) {
      const b = whole(id), near = (r: Room) => (within(r.ring, p[0], p[2]) ? 0 : toEdge(r.ring, p[0], p[2])), y = room?.y0 ?? Infinity;
      const order = [...b.rooms].sort((r, q) => (room ? Number(q === room) - Number(r === room) || Math.abs(r.y0 - y) - Math.abs(q.y0 - y) : q.y0 - r.y0) || near(r) - near(q) || q.area - r.area);
      // in a dome one lands where the look meets its floor
      const first = order[0], q = there ? p : glass ? go(c.eye, ray, toWall(first.ring, c.eye[0], c.eye[2], ray) + 0.3) : p, t = ray[1] < -0.05 ? (first.y0 - q[1]) / ray[1] : 4, seed = there ? p : go(q, ray, clamp(t, 1, 60));
      const at = enter(b, order, within(first.ring, seed[0], seed[2]) ? seed : q, there ? p : null);
      if (at && there && at.room === there.id && !(c.normal && Math.abs(c.normal[1]) < 0.5 && toEdge(there.ring, p[0], p[2]) < 0.25)) at.met = true;
      const far = there || glass ? toWall(first.ring, c.eye[0], c.eye[2], ray) : l, to = at ?? step(b, q);
      return to && far < l ? { ...to, by: go(c.eye, ray, far) } : to;
    }
  }
  if (node && moves(nodes!, node) || w.solid(c.eye, UP, 6) !== null && l < 8) return null;
  const drawn = drawnRoom(w, c, t ?? null), v = drawn && bestView(w, c, drawn.room, [], drawn.seed, null, [], memo);
  return v ? inside(drawn!.room, v, null) : null;
}

/** A way through a door: places at even steps, and how much of it lies before the door (0 to 1) and the heading through it. */
export type Way = { path: V3[]; metres: number; gate: number; yaw: number };
const STEPS = 40;
/** The way from one place to another through the one door between them, in the light: null where there is none, it is shut,
 *  somebody stands in it, or it is a long way round. Every step of the way that is flown is asked from both sides, with a
 *  shoulder's room beside it. */
export function throughDoor(w: LandingWorld, nodes: Nodes, from: V3, to: V3, memo?: Map<string, unknown>): Way | null {
  const all = kept(memo, 'rooms', () => roomsOf(nodes)), a = roomAt(all, from, 0.3), b = roomAt(all, to, 0.3), id = (b ?? a)?.building; if (a?.id === b?.id || !id || a && b && a.building !== b.building) return null;
  const straight = Math.hypot(to[0] - from[0], to[1] - from[1], to[2] - from[2]), ways: Way[] = [];
  for (const o of kept(memo, `b ${id}`, () => buildingOf(nodes, all, id)).openings) {
    const out = o.a === (a?.id ?? null) && o.b === (b?.id ?? null); if (o.window || !out && !(o.b === (a?.id ?? null) && o.a === (b?.id ?? null))) continue;
    const u = out ? o.way : back(o.way), mid: V3 = [o.at[0], Math.min(o.y0 + E.eye, o.y1 - 0.4), o.at[2]], legs = [from, go(mid, u, -0.7), go(mid, u, 0.7), to], ends = legs.map(() => 0);
    legs.forEach((p, i) => { if (i) ends[i] = ends[i - 1] + Math.hypot(p[0] - legs[i - 1][0], p[1] - legs[i - 1][1], p[2] - legs[i - 1][2]); });
    const metres = ends[3]; if (metres > straight * 1.5 + 2) continue;
    const on = (d: number): V3 => { const i = d < ends[1] ? 1 : d < ends[2] ? 2 : 3, k = clamp((d - ends[i - 1]) / (ends[i] - ends[i - 1] || 1), 0, 1), p = legs[i - 1], q = legs[i]; return [p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k, p[2] + (q[2] - p[2]) * k]; };
    // the corners rounded: each place is the mean of the way 0.6 m round it, less near the ends, which stay where they are
    const path = Array.from({ length: STEPS + 1 }, (_, i): V3 => { const d = (i / STEPS) * metres, h = Math.min(0.6, d, metres - d), at = [-1, -0.5, 0, 0.5, 1].map((k) => on(d + k * h)); return [0, 1, 2].map((k) => at.reduce((t, q) => t + q[k] / 5, 0)) as unknown as V3; });
    ways.push({ path, metres, gate: (ends[1] + 0.7) / metres, yaw: Math.atan2(u[0], -u[2]) });
  }
  return ways.sort((x, y) => x.metres - y.metres).find(({ path }) => {
    if (inTheWay(w, path)) return false;
    return clearWay(w, path, 0, STEPS);
  }) ?? null;
}
/** Whether every step of the way that is flown, from place `a` to place `b` of it, is free, with a shoulder's room beside it. */
function clearWay(w: LandingWorld, path: readonly V3[], a: number, b: number): boolean {
  for (let i = a; i < b; i++) {
    const p = path[i], q = path[i + 1], l = Math.hypot(q[0] - p[0], q[2] - p[2]) || 1, sx = (-(q[2] - p[2]) / l) * 0.25, sz = ((q[0] - p[0]) / l) * 0.25;
    for (const k of i > 1 && i < STEPS - 2 ? [0, 1, -1] : [0]) if (!clearLine(w, [p[0] + sx * k, p[1], p[2] + sz * k], [q[0] + sx * k, q[1], q[2] + sz * k])) return false;
  }
  return true;
}
const smooth = (v: number) => { const k = clamp(v, 0, 1); return k * k * (3 - 2 * k); };
/** When the eye is in the door (0 to 1 of the time). */
export function gateAt(way: Way): number { let lo = 0, hi = 1; for (let n = 0; n < 20; n++) { const m = (lo + hi) / 2; if (smooth(m) < way.gate) lo = m; else hi = m; } return lo; }
/** Whether the door is still open for an eye at `t` of the way, and nobody stepped into it. */
export function stillOpen(w: LandingWorld, way: Way, t: number): boolean {
  const from = Math.floor(smooth(t) * STEPS), to = Math.min(STEPS, Math.ceil((way.gate + 1 / way.metres) * STEPS));
  return !inTheWay(w, way.path.slice(from, to + 1)) && clearWay(w, way.path, from, to);
}
const inTheWay = (w: LandingWorld, path: readonly V3[]) => w.bodies.some((s) => path.some((p) => Math.hypot(p[0] - s.at[0], p[2] - s.at[2]) < 0.45 && Math.abs(s.at[1] + 1 - p[1]) < 1.3));
/** Where the eye is on that way at `t` (0 to 1), and where it looks: through the door until it is there, then to `to`. */
export function onWay(way: Way, from: { yaw: number; pitch: number }, to: { yaw: number; pitch: number }, t: number): { eye: V3; yaw: number; pitch: number } {
  const ease = smooth, d = ease(t) * STEPS, i = Math.min(STEPS - 1, Math.floor(d)), k = d - i, p = way.path[i], q = way.path[i + 1];
  const lo = gateAt(way);
  const turn = (a: { yaw: number; pitch: number }, b: { yaw: number; pitch: number }, v: number) => ({ yaw: a.yaw + wrap(b.yaw - a.yaw) * ease(v), pitch: a.pitch + (b.pitch - a.pitch) * ease(v) }), gate = { yaw: way.yaw, pitch: E.pitch };
  return { eye: [p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k, p[2] + (q[2] - p[2]) * k], ...(lo < 0.08 ? turn(from, to, t) : t < lo ? turn(from, gate, t / lo) : turn(gate, to, (t - lo) / (1 - lo))) };
}
/** Seconds more than a straight flight, for the turns before and behind the door. */
export const turnSeconds = (way: Way, from: number, to: number) => 0.3 * (Math.abs(wrap(way.yaw - from)) + Math.abs(wrap(to - way.yaw)));
