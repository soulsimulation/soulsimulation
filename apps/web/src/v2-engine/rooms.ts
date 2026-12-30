// What a creator's `look` shows of the inside of a building (#11663): its storeys and one room, cut open from above, and a room from its
// door. It reads the stream's nodes as capture.ts does and knows no kind of house: a storey is the rooms that lie at about one height, and the picture is cut where a storey ends, whatever is
// drawn there (a round tower, an L). A house that is one model has no rooms on record: its storeys are read off what is drawn
// (`drawnStoreys`). Plain data: no page, no three.js.
import { placedOf } from './world-state.ts';
import type { CaptureNode } from './capture.ts';

type V3 = [number, number, number];
type P2 = [number, number];
type Nodes = ReadonlyMap<string, CaptureNode>;
/** A camera for one of these pictures: `fov` its upright angle, degrees; `cut` the height above which nothing is drawn, m. */
export type InsideAim = { eye: V3; target: V3; fov: number; cut?: number };
export type Held = { id: string; name: string; p: V3 };
export type Room = { id: string; name: string; floor: number; ring: P2[]; doors: V3[]; holds: Held[]; souls: string[] };
export type Storey = { storey: number; floor: number; rooms: Room[]; ring: P2[] };

/** How high over its floor a storey is cut, m: over a door's head and a tall cupboard, under a ceiling. */
export const CUT_UP = 2.05;
/** Rooms whose floors are nearer than this in height are of one storey, m (a step down, a split level). */
const STOREY_APART = 1.5;
/** A cut stays this far under the floor above it, m. */
const UNDER_NEXT = 0.35;
/** The eye at a door: over the floor, and how far inside the opening, m. */
export const DOOR_EYE = 1.6, DOOR_IN = 0.25;
/** The widest a picture from a door is, degrees across; and what is left round what it holds. */
const WIDEST = 100, MARGIN = 6;
/** The angle of a picture from above: its lens, how steep it looks down and how far it is turned from the walls, degrees. */
const ABOVE = { fov: 35, down: 66, turn: 10 };
const RAD = Math.PI / 180;

const plain = (k: string) => k.replace(/@.*$/, '');
const open = (n: CaptureNode | undefined) => !n || /:(ground|world)$/.test(plain(n.kind));
/** A name as a person would say it: a room of a house from a file is written `e_40a17973/loft` there. */
const nameOf = (n: CaptureNode) => [n.placeName, n.name].filter((x): x is string => !!x && !/^n:[0-9a-f]+$/.test(x))[0]?.replace(/^[eh]_[a-z0-9]+\//, '') ?? plain(n.kind).replace(/^.*:/, '').replace(/_/g, ' ');

/** Whether x, z is within a ring. */
export function within(ring: readonly P2[], x: number, z: number): boolean {
  let is = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [ax, az] = ring[j]!, [bx, bz] = ring[i]!;
    if (az > z !== bz > z && x < ((bx - ax) * (z - az)) / (bz - az) + ax) is = !is;
  }
  return is;
}
/** How far x, z is from a ring's edge, m, and the way straight in from there. */
function edge(ring: readonly P2[], x: number, z: number): { far: number; into: P2 } {
  let far = Infinity, into: P2 = [0, 1];
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [ax, az] = ring[j]!, [bx, bz] = ring[i]!, dx = bx - ax, dz = bz - az, long = Math.hypot(dx, dz);
    if (long < 1e-6) continue;
    const k = Math.max(0, Math.min(1, ((x - ax) * dx + (z - az) * dz) / (long * long))), px = ax + dx * k, pz = az + dz * k, d = Math.hypot(px - x, pz - z);
    if (d >= far) continue;
    const n: P2 = [-dz / long, dx / long], m = [(ax + bx) / 2, (az + bz) / 2] as P2;
    far = d; into = within(ring, m[0] + n[0] * 0.05, m[1] + n[1] * 0.05) ? n : [-n[0], -n[1]];
  }
  return { far, into };
}

const isRoom = (n: CaptureNode) => /(^|:)room$/.test(plain(n.kind)) && (n.outline?.length ?? 0) > 2;
const toWorld = (w: { p: readonly number[]; yaw: number }, x: number, z: number): P2 => { const c = Math.cos(w.yaw), s = Math.sin(w.yaw); return [w.p[0]! + c * x + s * z, w.p[2]! + c * z - s * x]; };

/** The rooms of `id`: itself when it is one, else all that a building, or one floor of it, holds; none for anything else. */
export function roomsOf(nodes: Nodes, id: string, souls: readonly { name: string; p: readonly number[] }[] = []): Room[] {
  const asked = nodes.get(id);
  if (!asked || open(asked)) return [];
  const heldBy = (n: CaptureNode) => { for (let up: CaptureNode | undefined = n, k = 0; up && k < 12; up = nodes.get(up.parent ?? ''), k++) if (up.id === id) return true; return false; };
  const found = [...nodes.values()].filter((n) => isRoom(n) && heldBy(n)), rooms = found.flatMap((n): Room[] => {
    const w = placedOf(nodes, n.id);
    return w && w.p.every(Number.isFinite) ? [{ id: n.id, name: nameOf(n), floor: w.p[1]!, ring: n.outline!.map((p) => toWorld(w, p[0]! / 1000, p[1]! / 1000)), doors: [], holds: [], souls: [] }] : [];
  });
  // a door is written in one of the two rooms it joins, in that room's frame: it is a door of each room whose wall it stands in
  for (const n of rooms.length ? nodes.values() : []) for (const d of isRoom(n) ? (n as { doorways?: number[][] }).doorways ?? [] : []) {
    const w = placedOf(nodes, n.id);
    if (!w) continue;
    const [x, z] = toWorld(w, d[0]! / 1000, d[1]! / 1000);
    for (const r of rooms) if (Math.abs(r.floor - w.p[1]!) < 0.6 && edge(r.ring, x, z).far < 0.35) r.doors.push([x, r.floor, z]);
  }
  return filled(nodes, rooms, souls);
}

/** The rooms with what stands in each: a thing by where it is, whatever it was put into; not what the house itself is made of. */
export function filled(nodes: Nodes, rooms: Room[], souls: readonly { name: string; p: readonly number[] }[] = [], not = ''): Room[] {
  if (!rooms.length) return rooms;
  const frame = new Set([not]);
  for (const r of rooms) for (let up = nodes.get(r.id), k = 0; up && k < 12; up = nodes.get(up.parent ?? ''), k++) frame.add(up.id);
  const all = rooms.flatMap((r) => r.ring), lo = [0, 1].map((k) => Math.min(...all.map((p) => p[k]!))), hi = [0, 1].map((k) => Math.max(...all.map((p) => p[k]!)));
  const where = (p: readonly number[]) => (p[0]! < lo[0]! || p[0]! > hi[0]! || p[2]! < lo[1]! || p[2]! > hi[1]! ? undefined
    : rooms.find((r) => p[1]! > r.floor - 0.3 && p[1]! < r.floor + 2.4 && within(r.ring, p[0]!, p[2]!)));
  const own = new Map(rooms.map((r) => [r.id, r]));
  for (const n of nodes.values()) {
    if (frame.has(n.id) || n.soul || open(n) || isRoom(n) || /:(humanoid|body|floor|place|kind)$/.test(plain(n.kind))) continue;
    const p = placedOf(nodes, n.id)?.p;
    if (p) (own.get(n.parent ?? '') ?? where(p))?.holds.push({ id: n.id, name: nameOf(n), p: [p[0]!, p[1]!, p[2]!] });
  }
  for (const s of souls) where(s.p)?.souls.push(s.name);
  return rooms;
}

/**
 * The storeys of a house that is one drawn model, read off what is drawn in its box: `down(x, z)` answers the heights of all
 * that is met straight down from over it, `up(x, y, z)` how far over that point something is met, m. A storey is a height that can be
 * stood on with something over it, a man's height up at least, on a fifth of the box; a statue or a rock has none.
 */
export function drawnStoreys(ring: readonly P2[], down: (x: number, z: number) => number[], up: (x: number, y: number, z: number) => number): { floor: number; room: number }[] {
  const at = (u: number, v: number): P2 => { const [a, b, , d] = ring as [P2, P2, P2, P2]; return [a[0] + (b[0] - a[0]) * u + (d[0] - a[0]) * v, a[1] + (b[1] - a[1]) * u + (d[1] - a[1]) * v]; };
  const found: { y: number; room: number; at: number }[] = [], N = 6;
  for (let i = 0; i < N * N; i++) {
    const [x, z] = at((Math.floor(i / N) + 0.5) / N, ((i % N) + 0.5) / N);
    for (const y of down(x, z)) { const over = 0.3 + up(x, y + 0.3, z); if (over >= 1.9 && over < 12) found.push({ y, room: over, at: i }); }
  }
  found.sort((a, b) => a.y - b.y);
  const out: { floor: number; room: number; on: Set<number> }[] = [];
  for (const f of found) {
    const last = out.at(-1);
    if (last && f.y - last.floor < STOREY_APART) { last.on.add(f.at); last.room = Math.max(last.room, f.y + f.room - last.floor); } else out.push({ floor: f.y, room: f.room, on: new Set([f.at]) });
  }
  return out.filter((s) => s.on.size >= (N * N) / 5).map(({ floor, room }) => ({ floor, room }));
}

/** Those rooms by storey, the lowest first. */
export function storeysOf(rooms: readonly Room[]): Storey[] {
  const out: Storey[] = [];
  for (const r of [...rooms].sort((a, b) => a.floor - b.floor)) {
    const last = out.at(-1);
    if (last && r.floor - last.rooms.at(-1)!.floor < STOREY_APART) { last.rooms.push(r); last.ring.push(...r.ring); } else out.push({ storey: out.length, floor: r.floor, rooms: [r], ring: [...r.ring] });
  }
  return out;
}

/** The camera from above for the rooms of one storey, everything over the cut left out. `next`: the floor above, if there is one. */
export function aboveAim(rooms: readonly Room[], aspect: number, next = Infinity): InsideAim {
  const top = Math.max(...rooms.map((r) => r.floor)), low = Math.min(...rooms.map((r) => r.floor)), cut = Math.max(top + 0.9, Math.min(top + CUT_UP, next - UNDER_NEXT));
  const pts: V3[] = rooms.flatMap((r) => r.ring.flatMap(([x, z]): V3[] => [[x, r.floor, z], [x, cut, z]])), ring = rooms.flatMap((r) => r.ring);
  // along the longest wall, so that a house lies straight in its picture; from the side whose near wall hides the least
  let long = 0, along = 0;
  for (const r of rooms) for (let i = 0, j = r.ring.length - 1; i < r.ring.length; j = i++) {
    const dx = r.ring[i]![0] - r.ring[j]![0], dz = r.ring[i]![1] - r.ring[j]![1], d = Math.hypot(dx, dz);
    if (d > long + 0.01) { long = d; along = Math.atan2(dz, dx); }
  }
  const side = (a: number, k: number): P2 => [Math.sin(a) * k, -Math.cos(a) * k], holds = rooms.flatMap((r) => r.holds);
  const hidden = ([x, z]: P2) => { const near = Math.max(...ring.map((p) => p[0] * x + p[1] * z)); return holds.filter((h) => near - (h.p[0] * x + h.p[2] * z) < 0.8).length; };
  const from = hidden(side(along, 1)) <= hidden(side(along, -1)) ? 1 : -1, [sx, sz] = side(along + ABOVE.turn * RAD, from);
  const c = Math.cos(ABOVE.down * RAD), up = Math.sin(ABOVE.down * RAD), back: V3 = [sx * c, up, sz * c];
  return { ...fitted(pts, back, ABOVE.fov, aspect, [0, 1].map((k) => (Math.min(...ring.map((p) => p[k]!)) + Math.max(...ring.map((p) => p[k]!))) / 2) as P2, low), fov: ABOVE.fov, cut };
}

/** The nearest camera along `back` (a unit way from the target) that has every point in the picture, the points in its middle. */
function fitted(pts: readonly V3[], back: V3, fov: number, aspect: number, mid: P2, floor: number): { eye: V3; target: V3 } {
  const right = unit([back[2], 0, -back[0]]), upward: V3 = [back[1] * right[2] - back[2] * right[1], back[2] * right[0] - back[0] * right[2], back[0] * right[1] - back[1] * right[0]];
  const tv = Math.tan((fov * RAD) / 2) * 0.92, th = tv * aspect;
  let target: V3 = [mid[0], floor, mid[1]], d = 4;
  const seen = (p: V3) => { const v = sub(p, [target[0] + back[0] * d, target[1] + back[1] * d, target[2] + back[2] * d]), deep = -dot(v, back); return [dot(v, right) / deep, dot(v, upward) / deep, deep] as const; };
  for (let k = 0; k < 24; k++) {
    for (d = 4; d < 400; d *= 1.02) if (pts.every((p) => { const [x, y, deep] = seen(p); return deep > 0.5 && Math.abs(x) <= th && Math.abs(y) <= tv; })) break;
    const s = pts.map(seen), x = (Math.min(...s.map((q) => q[0])) + Math.max(...s.map((q) => q[0]))) / 2, y = (Math.min(...s.map((q) => q[1])) + Math.max(...s.map((q) => q[1]))) / 2;
    if (Math.hypot(x, y) < 0.004) break;
    target = [target[0] + (right[0] * x + upward[0] * y) * d, target[1] + (right[1] * x + upward[1] * y) * d, target[2] + (right[2] * x + upward[2] * y) * d];
  }
  return { eye: [target[0] + back[0] * d, target[1] + back[1] * d, target[2] + back[2] * d], target };
}
const sub = (a: V3, b: V3): V3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]], dot = (a: V3, b: V3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const unit = (a: V3): V3 => { const l = Math.hypot(...a) || 1; return [a[0] / l, a[1] / l, a[2] / l]; };

/**
 * A room from its door: at eye height, just inside the opening, turned and as wide as it takes to have the whole of it, 100 degrees
 * at most. Of several doors, the one that sees the most; a room with none on record is seen from a corner. `clear`: whether nothing is
 * drawn between two points; what is not in the picture, or stands behind something, is named in `unseen`.
 */
export function insideAim(room: Room, aspect: number, clear: (a: V3, b: V3) => boolean): { aim: InsideAim; from: 'door' | 'corner'; unseen: string[] } | null {
  const stand = (x: number, z: number, into: P2, by: number): V3 | null => { const e: V3 = [x + into[0] * by, room.floor + DOOR_EYE, z + into[1] * by]; return within(room.ring, e[0], e[2]) ? e : null; };
  const doors = room.doors.flatMap(([x, , z]) => { const { far, into } = edge(room.ring, x, z), side = within(room.ring, x, z) ? -far : far, e = stand(x, z, into, side + DOOR_IN); return e ? [e] : []; });
  const mid: P2 = [room.ring.reduce((s, p) => s + p[0], 0) / room.ring.length, room.ring.reduce((s, p) => s + p[1], 0) / room.ring.length];
  const corners = doors.length ? [] : room.ring.flatMap(([x, z]) => { const l = Math.hypot(mid[0] - x, mid[1] - z) || 1, e = stand(x, z, [(mid[0] - x) / l, (mid[1] - z) / l], 0.8); return e && clear(e, [mid[0], e[1], mid[1]]) ? [e] : []; });
  let best: { aim: InsideAim; from: 'door' | 'corner'; unseen: string[]; score: number } | null = null;
  for (const eye of doors.length ? doors : corners) {
    // the way to each corner of the room, from the widest gap between two of them round to its other side
    const ways = room.ring.filter((p) => Math.hypot(p[0] - eye[0], p[1] - eye[2]) > 0.3).map((p) => Math.atan2(p[1] - eye[2], p[0] - eye[0])).sort((a, b) => a - b);
    if (!ways.length) continue;
    let gap = -1, first = 0;
    ways.forEach((a, i) => { const g = i ? a - ways[i - 1]! : a - ways.at(-1)! + 2 * Math.PI; if (g > gap) (gap = g), (first = i); });
    const span = 2 * Math.PI - gap, turn = ways[first]! + span / 2, across = Math.min(WIDEST, span / RAD + 2 * MARGIN), far = Math.max(...room.ring.map((p) => Math.hypot(p[0] - eye[0], p[1] - eye[2])));
    const fov = Math.max(45, Math.min(80, (2 * Math.atan(Math.tan((across * RAD) / 2) / aspect)) / RAD)), wide = 2 * Math.atan(Math.tan((fov * RAD) / 2) * aspect);
    const down = Math.atan2(DOOR_EYE - 0.5, Math.max(1.5, far * 0.6)), to: V3 = [Math.cos(turn) * Math.cos(down), -Math.sin(down), Math.sin(turn) * Math.cos(down)];
    const inPicture = (p: V3) => { const v = sub(p, eye), a = Math.atan2(v[2], v[0]) - turn, flat = Math.atan2(Math.sin(a), Math.cos(a)), tilt = Math.atan2(v[1], Math.hypot(v[0], v[2])) + down; return Math.abs(flat) < wide / 2 && Math.abs(tilt) < (fov * RAD) / 2; };
    const unseen = room.holds.filter((h) => { const p: V3 = [h.p[0], h.p[1] + 0.3, h.p[2]]; return !inPicture(p) || !clear(eye, p); }).map((h) => h.name);
    const score = (room.holds.length - unseen.length) * 2 + room.ring.filter(([x, z]) => inPicture([x, room.floor + 1, z])).length;
    if (!best || score > best.score) best = { aim: { eye, target: [eye[0] + to[0] * 2, eye[1] + to[1] * 2, eye[2] + to[2] * 2], fov }, from: doors.length ? 'door' : 'corner', unseen, score };
  }
  return best && { aim: best.aim, from: best.from, unseen: best.unseen };
}

/** What the page gives for these pictures. */
export type RoomPage = {
  /** The picture's width over its height. */
  aspect(): number;
  /** Whether nothing is drawn between two points. */
  clear(a: V3, b: V3): boolean;
  /** A house as one drawn model: the rectangle it stands on, and what is met straight down and up in it; null for anything too small to go into. */
  drawn(id: string): { ring: P2[]; down(x: number, z: number): number[]; up(x: number, y: number, z: number): number } | null;
  /** Holds the camera at `aim`, with its lens and its cut, until the next; null: the page's own again. */
  hold(aim: InsideAim | null): void;
};
/** One picture of a house or a room: what it is, in an answer's words, and its camera. */
export type View = { shows: string; aim: InsideAim; from?: 'door' | 'corner'; unseen?: string[] };
export type Inside = { room: boolean; views: View[]; storeys: { storey: number; rooms: Room[] }[]; closed?: string };

/** The rooms and pictures of what is asked: a room, or a house (or one floor of it) storey by storey; null for what is neither. A
 *  house that cannot be cut open says why in `closed`. */
export function insideOf(nodes: Nodes, id: string, page: RoomPage, souls: readonly { name: string; p: readonly number[] }[] = []): Inside | null {
  const n = nodes.get(id), aspect = page.aspect();
  if (!n || open(n) || n.soul) return null;
  let rooms = roomsOf(nodes, id, souls), room = isRoom(n), next: (floor: number) => number;
  // a room is under the floor over it, wherever in the house that is
  let house: CaptureNode = n;
  for (let up = nodes.get(n.parent ?? ''), k = 0; up && !open(up) && k < 12; up = nodes.get(up.parent ?? ''), k++) house = up;
  const placed = (n as { placeIn?: { building: string; level: number | null } | null }).placeIn;
  if (rooms.length) {
    const floors = storeysOf(roomsOf(nodes, house.id)).map((s) => s.floor);
    next = (floor) => floors.find((f) => f > floor + STOREY_APART) ?? Infinity;
  } else {
    if (n.outline?.length && !placed) return null; // land, a wood, a paving
    const model = page.drawn(placed?.building ?? id);
    if (!model) return null;
    const drawn = drawnStoreys(model.ring, model.down, model.up);
    if (!drawn.length) return placed ? null : { room: false, views: [], storeys: [], closed: `${nameOf(n)} is drawn as one solid thing: there is no floor in it with a room over it` };
    if (placed && n.outline) {
      const w = placedOf(nodes, id), on = drawn[Math.min(placed.level ?? 0, drawn.length - 1)]!;
      if (!w) return null;
      rooms = [{ id, name: nameOf(n), floor: on.floor, ring: n.outline.map((p) => toWorld(w, p[0]! / 1000, p[1]! / 1000)), doors: [], holds: [], souls: [] }]; room = true;
    } else rooms = drawn.map((s, k) => ({ id: `${id}#${k}`, name: `storey ${k + 1}`, floor: s.floor, ring: model.ring, doors: [], holds: [], souls: [] }));
    filled(nodes, rooms, souls, placed?.building ?? id);
    next = (floor) => { const s = drawn.find((d) => Math.abs(d.floor - floor) < 0.01)!; return s.floor + s.room; };
  }
  const storeys = storeysOf(rooms), of = storeys.length > 1 ? ` of ${storeys.length}` : '';
  const views: View[] = storeys.map((s, k) => ({ shows: room ? 'cut open from above' : `storey ${k + 1}${of}, cut open from above`, aim: aboveAim(s.rooms, aspect, next(Math.max(...s.rooms.map((r) => r.floor)))) }));
  if (room) { const seen = insideAim(rooms[0]!, aspect, page.clear); if (seen) views.push({ shows: seen.from === 'door' ? 'from its door' : 'from a corner: no door is on record', ...seen }); }
  return { room, views, storeys };
}

/** What stands in a room, for an answer: how many of each. */
export function counted(holds: readonly Held[]): Record<string, number> {
  const n: Record<string, number> = {};
  for (const h of holds) n[h.name] = (n[h.name] ?? 0) + 1;
  return Object.fromEntries(Object.entries(n).sort((a, b) => a[0].localeCompare(b[0])));
}
