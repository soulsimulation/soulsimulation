// A shot's camera on the page worlds serve (#5022's finding): the client's `shoot`, and a creator's `look`
// (soul's src/shoot/shoot.mjs), load a world's page with `?shot=1` and wait for `globalThis.v2.capture.ready()`, then
// put the camera on a named Soul, place or thing with `aim` and take the picture. The v2 page sets that hook
// (v2/web/src/capture/capture.ts); this is the same hook for the old page (LiveWorld) on a world the new engine runs.
// The names are the client's copy's: a place's public name (field 4), else a thing's own name, else its kind and counter
// ("bench 12"); a Soul by its public name; any node by its id (`scope.n` or the client's `scope-n`) or an imported
// thing's id. It reads only what the page already plays (the public stream) and moves nothing in the world; the
// camera goes where LiveWorld's own `?shot` pin puts it (`shotCamera`: lifted clear of the ground, held until the picture).
import { placedOf } from './world-state.ts';
import type { InsideAim, RoomPage } from './rooms.ts';

export type Role = 'soul' | 'place' | 'thing';
export type Spot = { id: string; name: string; role: Role; origin?: string };
type V3 = [number, number, number];
/** Where a shot's camera stands and what it looks at, world metres. */
export type Aim = { eye: V3; target: V3 };
/** A node as the stream reader posts it (v2/web/src/source/source.ts NodeRec), the fields read here. */
export type CaptureNode = { id: string; kind: string; parent: string | null; slot?: number | null; pos?: V3; rot?: [number, number, number, number];
  slots?: number[][]; soul?: string | null; origin?: string; name?: string | null; placeName?: string | null; /** Rows of [x, z], mm in its own frame: the ground it covers, the way it is laid along. */ outline?: number[][]; line?: number[][]; /** Its water's height, mm. */ waterLevel?: number };
type Nodes = ReadonlyMap<string, CaptureNode>;
/** A Soul's body as the page draws it now: its public name, its place (metres) and heading (the old take's yaw). */
export type Drawn = { name: string | null; p: readonly number[]; yaw: number };
/** What LiveWorld gives the hook. */
export type CapturePage = {
  /** True once the page has drawn the world for a shot (`__shotReady`) and plays a time. */
  ready(): boolean;
  /** The world time drawn, µs, or null. */
  t(): number | null;
  /** The stream's nodes (creator-build.ts buildNodes), or null before the reader has any. */
  nodes(): Nodes | null;
  /** A body node as drawn now, or null when the page does not draw it. */
  body(n: CaptureNode): Drawn | null;
  /** The ground's height at x, z (metres), or null where the page has none. */
  ground?(x: number, z: number): number | null;
  /** Holds the camera at `eye`, looking at `target`, until the picture; answers the camera it set. With `clear`, the
   *  eye first comes in front of anything drawn between it and the target (a wall round a thing indoors). */
  pin(eye: V3, target: V3, clear: boolean): Aim;
  /** What a picture of the inside of a house needs (#11663): fetched for a page that takes pictures, no part of a visitor's. */
  rooms?(): Promise<RoomKit>;
};
export type RoomKit = Pick<typeof import('./rooms.ts'), 'insideOf' | 'counted'> & { page: RoomPage };

const plainKind = (k: string) => k.replace(/@.*$/, '');
const counterOf = (id: string) => id.split(/[.-]/).pop() ?? id;
const isBody = (n: CaptureNode) => !!n.soul || /:(humanoid|body)$/.test(plainKind(n.kind));
const norm = (s: string) => s.trim().toLowerCase();
/** "bench 12": a node's kind's plain name and its counter, as the client's copy names a thing with no name. */
const kindName = (n: CaptureNode) => `${plainKind(n.kind).replace(/^.*:/, '')} ${counterOf(n.id)}`;
/** Eye height above a Soul's feet, and how far ahead of its body the eye sits (out of its own head), m. */
export const EYE_UP = 1.6, EYE_AHEAD = 0.35;
/** #7545: a Soul's face shot: the face's height above its feet (a 1.75 m body; the 45° view, 1 m high there, holds the heads of 1.5 to 2.0 m
 *  bodies) and how far in front of the face the camera stands, m. */
export const FACE_UP = 1.6, FACE_AHEAD = 1.2;
/** What `aim` may be asked to frame besides the spot as a whole: a Soul's face (#7545, the client's `shoot --face`). */
export type Frame = 'face';

/** Every Soul, place and thing the page holds, named. A place is a node that holds others. */
export function spots(nodes: Nodes, body: (n: CaptureNode) => Drawn | null): (Spot & { also: string })[] {
  const holds = new Set<string>();
  for (const n of nodes.values()) if (n.parent) holds.add(n.parent);
  const out: (Spot & { also: string })[] = [];
  for (const n of nodes.values()) {
    const also = kindName(n), origin = n.origin ? { origin: n.origin } : {};
    if (isBody(n)) out.push({ id: n.id, name: body(n)?.name ?? n.name ?? `body ${counterOf(n.id)}`, role: 'soul', also });
    else out.push({ id: n.id, name: n.placeName ?? n.name ?? also, role: holds.has(n.id) ? 'place' : 'thing', also, ...origin });
  }
  return out;
}

/** The spot `asked` names: its id (`scope.n` or the client's `scope-n`), then a name, kind and counter or imported id
 *  exactly, then one it begins, then one it holds (case aside); Souls first, then places, then things. */
export function resolveSpot<S extends Spot & { also?: string }>(all: S[], asked: string): S | null {
  const q = norm(asked), id = asked.trim().replace(/-(\d+)$/, '.$1');
  const byId = all.find((s) => s.id === asked.trim() || s.id === id);
  if (byId) return byId;
  const order = (s: Spot) => ({ soul: 0, place: 1, thing: 2 })[s.role];
  const sorted = [...all].sort((a, b) => order(a) - order(b));
  for (const test of [(n: string) => n === q, (n: string) => n.startsWith(q), (n: string) => n.includes(q)]) {
    const hit = sorted.find((s) => [s.name, s.also, s.origin].some((n) => n !== undefined && test(norm(n))));
    if (hit) return hit;
  }
  return null;
}

/** Where a node is drawn now, metres: a body where the page draws it, else its place from its chain of frames. */
const at = (nodes: Nodes, body: (n: CaptureNode) => Drawn | null, id: string): V3 | null => {
  const n = nodes.get(id);
  if (!n) return null;
  const b = isBody(n) ? body(n)?.p : placedOf(nodes, id)?.p;
  return b && b.length === 3 && b.every(Number.isFinite) ? [b[0], b[1], b[2]] : null;
};

type Ground = CapturePage['ground'];
/** What a node laid on the ground is laid along or covers: its own spot is where its frame begins, often the world's middle,
 *  and says nothing of where it lies. */
const laidOf = (n: CaptureNode | undefined) => (n?.line?.length ? n.line : n?.outline?.length ? n.outline : null);

/** Halfway along a line. */
function halfway(line: number[][]): [number, number] {
  const long = line.map((p, i) => (i ? Math.hypot(p[0]! - line[i - 1]![0]!, p[1]! - line[i - 1]![1]!) : 0));
  let left = long.reduce((a, b) => a + b, 0) / 2;
  for (let i = 1; i < line.length; i++) {
    if (left <= long[i]! && long[i]! > 0) { const [a, b] = [line[i - 1]!, line[i]!], k = left / long[i]!; return [a[0]! + (b[0]! - a[0]!) * k, a[1]! + (b[1]! - a[1]!) * k]; }
    left -= long[i]!;
  }
  return [line[0]![0]!, line[0]![1]!];
}

/** The middle of the box round an outline; where that is not in it (a shore round a lake), the nearest point of its edge. */
function inside(o: number[][]): [number, number] {
  const xs = o.map((p) => p[0]!), zs = o.map((p) => p[1]!), x = (Math.min(...xs) + Math.max(...xs)) / 2, z = (Math.min(...zs) + Math.max(...zs)) / 2;
  let within = false, near: [number, number] = [x, z], best = Infinity;
  for (let i = 0, j = o.length - 1; i < o.length; j = i++) {
    const [ax, az] = o[j] as [number, number], [bx, bz] = o[i] as [number, number], dx = bx - ax, dz = bz - az;
    if (az > z !== bz > z && x < (dx * (z - az)) / dz + ax) within = !within;
    const k = Math.max(0, Math.min(1, ((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz || 1))), p: [number, number] = [ax + dx * k, az + dz * k], d = Math.hypot(p[0] - x, p[1] - z);
    if (d < best) (best = d), (near = p);
  }
  return within ? [x, z] : near;
}

/** Points of a node's own frame ([x, z], mm) in the world, metres: on the ground at the height of the ground there, on water
 *  at the water's, in a building at the node's own. Null when the page cannot tell where its frame is. */
function laidAt(nodes: Nodes, n: CaptureNode, points: number[][], ground?: Ground): V3[] | null {
  const w = placedOf(nodes, n.id);
  if (!w || !w.p.every(Number.isFinite)) return null;
  const c = Math.cos(w.yaw), s = Math.sin(w.yaw), open = /:ground$/.test(plainKind(nodes.get(n.parent ?? '')?.kind ?? ''));
  return points.map(([px, pz]) => {
    const x = w.p[0]! + (c * px! + s * pz!) / 1000, z = w.p[2]! + (c * pz! - s * px!) / 1000;
    return [x, n.waterLevel !== undefined ? w.p[1]! + n.waterLevel / 1000 : (open ? ground?.(x, z) : null) ?? w.p[1]!, z];
  });
}

/** Where a node lies, metres: the middle of what it is laid along or covers, else where it stands; null when the page cannot tell. */
function liesAt(nodes: Nodes, body: (n: CaptureNode) => Drawn | null, id: string, ground?: Ground): V3 | null {
  const n = nodes.get(id), laid = laidOf(n);
  return n && laid ? laidAt(nodes, n, [n.line?.length ? halfway(laid) : inside(laid)], ground)?.[0] ?? null : at(nodes, body, id);
}

/** The farthest a camera goes back from the middle of what is laid along a line, m: a river shows a stretch of itself. */
const LINE_BACK = 60;

/**
 * The camera for a shot of `spot` (as the v2 page's `aimAt`), or null when the page cannot tell where it is:
 * - what is laid along a line (a path, a river, a fence) or covers ground (a wood, a lake, a room): from above, looking at
 *   the middle of it, whatever its own spot says;
 * - another place: from above one corner of what it holds, looking at its middle;
 * - a thing or a Soul: about 5 m back and 2.5 m up, looking at it;
 * - `eyes`, a Soul only: from its own eyes, the way it faces;
 * - `frame` 'face', a Soul only (#7545): FACE_AHEAD in front of its face, level with it, looking at it.
 */
export function aimAt(nodes: Nodes, body: (n: CaptureNode) => Drawn | null, spot: Spot, eyes = false, frame?: Frame, ground?: Ground): Aim | null {
  const centre = at(nodes, body, spot.id), n = nodes.get(spot.id), laid = laidOf(n);
  if (n && laid) {
    const mid = liesAt(nodes, body, spot.id, ground), pts = laidAt(nodes, n, laid);
    if (!mid || !pts) return null;
    const wide = (k: 0 | 2) => Math.max(...pts.map((p) => p[k])) - Math.min(...pts.map((p) => p[k]));
    const d = Math.min(n.line?.length ? LINE_BACK : Infinity, Math.max(12, Math.hypot(wide(0), wide(2)) * 0.9));
    return { eye: [mid[0] + d * 0.6, mid[1] + d * 0.55, mid[2] + d * 0.6], target: mid };
  }
  if (spot.role === 'place') {
    const pts: V3[] = [];
    for (const c of nodes.values()) if (c.parent === spot.id) { const p = liesAt(nodes, body, c.id, ground); if (p) pts.push(p); }
    if (!pts.length && centre) pts.push(centre);
    if (!pts.length) return null;
    const lo = [0, 1, 2].map((k) => Math.min(...pts.map((p) => p[k]))), hi = [0, 1, 2].map((k) => Math.max(...pts.map((p) => p[k])));
    const mid: V3 = [(lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, (lo[2] + hi[2]) / 2];
    const d = Math.max(12, Math.hypot(hi[0] - lo[0], hi[2] - lo[2]) * 0.9);
    return { eye: [mid[0] + d * 0.6, mid[1] + d * 0.55, mid[2] + d * 0.6], target: mid };
  }
  if (!centre) return null;
  if (spot.role === 'soul' && eyes && n) {
    const yaw = body(n)?.yaw ?? 0, dir: V3 = [Math.cos(yaw), 0, Math.sin(yaw)];
    const eye: V3 = [centre[0] + dir[0] * EYE_AHEAD, centre[1] + EYE_UP, centre[2] + dir[2] * EYE_AHEAD];
    return { eye, target: [eye[0] + dir[0] * 10, eye[1] - 0.6, eye[2] + dir[2] * 10] };
  }
  if (spot.role === 'soul' && frame === 'face' && n) {
    const yaw = body(n)?.yaw ?? 0, face: V3 = [centre[0], centre[1] + FACE_UP, centre[2]];
    return { eye: [face[0] + Math.cos(yaw) * FACE_AHEAD, face[1], face[2] + Math.sin(yaw) * FACE_AHEAD], target: face };
  }
  return aimOnThing(centre, spot.role === 'soul' ? 1.3 : 0.8);
}
/** The wide view of what `name` finds, as a clip's named camera asks (WorldShotTrack.ts `wide`); null when nothing has that
 *  name or the page cannot tell where it is. */
export function wideOf(nodes: Nodes | null, body: (n: CaptureNode) => Drawn | null, name: string, ground?: Ground): Aim | null {
  const hit = nodes && resolveSpot(spots(nodes, body), name);
  return hit ? aimAt(nodes, body, hit, false, undefined, ground) : null;
}
/** The camera for a thing (or a Soul, `up` 1.3) standing at `centre`: about 5 m back and 2.5 m up, looking at it. */
export function aimOnThing(centre: readonly number[], up = 0.8): Aim {
  const target: V3 = [centre[0], centre[1] + up, centre[2]];
  return { eye: [target[0] + 3.5, target[1] + 2.5, target[2] + 3.5], target };
}

type Host = { v2?: unknown };
/** `v2.capture` and `v2.director.t` on the page, as shoot.mjs reads them; `retire` takes them off again. */
export function installCapture(host: Host, page: CapturePage): { retire(): void } {
  const list = () => { const nodes = page.nodes(); return nodes ? spots(nodes, page.body).map(({ also: _, ...s }) => s) : []; };
  /** The spot a name finds and the camera for it, null where the page cannot tell where it is; null when nothing has that name. */
  const find = (name: string, eyes = false, frame?: string) => {
    const nodes = page.nodes(), hit = nodes && page.t() !== null ? resolveSpot(spots(nodes, page.body), String(name)) : null;
    if (!nodes || !hit) return null;
    const { also: _, ...spot } = hit, face = frame === 'face' && spot.role === 'soul' && !eyes;
    return { spot, face, over: spot.role === 'place' || !!laidOf(nodes.get(spot.id)), a: aimAt(nodes, page.body, spot, eyes, face ? 'face' : undefined, page.ground) };
  };
  let views: InsideAim[] = [], kit: RoomKit | null = null;
  const came = page.rooms?.().then((k) => { kit = k; }, () => {});
  const capture = {
    ready: () => page.ready() && page.t() !== null && (page.nodes()?.size ?? 0) > 0,
    where: list,
    /** Puts the camera on `name` (a Soul's own eyes with `eyes`; its face with `frame` 'face', and the answer says
     *  `frame: 'face'`); the spot and the camera, or null when nothing has that name or
     *  the page cannot tell where it is (`why` says which): never a picture of somewhere else. */
    aim(name: string, eyes = false, frame?: string): { spot: Spot; aim: Aim; frame?: Frame } | null {
      const hit = find(name, eyes, frame);
      if (!hit?.a) return null;
      kit?.page.hold(null);
      // a place, and what is laid on the ground, is seen from above; a thing or a Soul from in front of what hides it
      return { spot: hit.spot, aim: page.pin(hit.a.eye, hit.a.target, !hit.over && !eyes), ...(hit.face ? { frame: 'face' as const } : {}) };
    },
    /** #11663: the pictures of the inside of `name`: a room cut open from above and from its door, a house storey by storey, what stands
     *  in each room, and `closed` where a house cannot be cut open; null for what has no inside. `view` takes them one by one. */
    async inside(name: string) {
      if (!came) return null;
      await came;
      const hit = find(name), nodes = page.nodes();
      if (!hit || !nodes || hit.spot.role === 'soul') return null;
      if (!kit) return { spot: hit.spot, room: false, closed: 'the page could not load what shows the inside', views: [], storeys: [] };
      const souls = [...nodes.values()].flatMap((n) => { const b = isBody(n) ? page.body(n) : null; return b ? [{ name: b.name ?? kindName(n), p: b.p }] : []; });
      const found = kit.insideOf(nodes, hit.spot.id, kit.page, souls);
      if (!found) return null;
      views = found.views.map((v) => v.aim);
      return { spot: hit.spot, room: found.room, ...(found.closed ? { closed: found.closed } : {}), views: found.views.map(({ aim, ...v }) => ({ ...v, camera: aim })),
        storeys: found.storeys.map((s) => ({ storey: s.storey + 1, rooms: s.rooms.map((r) => ({ id: r.id, name: r.name, holds: kit!.counted(r.holds), ...(r.souls.length ? { souls: r.souls } : {}) })) })) };
    },
    /** Puts the camera at the `k`th of the pictures `inside` found last, from 0; whether there is one. With none it lets the camera go. */
    view(k: number): boolean { const v = views[k] ?? null; kit?.page.hold(v); return !!v; },
    /** Why `aim` answered null for a name something has; null when nothing has it, or when it can be aimed at. */
    why(name: string): string | null {
      const hit = find(name);
      if (!hit || hit.a) return null;
      return hit.spot.role === 'soul' ? `${hit.spot.name} is in the world, and is not drawn now` : `${hit.spot.name} is in the world, and the page cannot tell where`;
    },
  };
  // The world as the client's page reads (`where`/`clear`/`free --page`, `view`: v2/web's WorldView): its nodes, and
  // each node's frame as a matrix (three's column-major `elements`); bodies have no tracks here, so a body's frame is
  // where the page draws it.
  const world = {
    get nodes() { return page.nodes() ?? new Map<string, CaptureNode>(); },
    tracks: new Map<string, never>(),
    frame(id: string | null): { elements: number[] } {
      const nodes = page.nodes(), n = id ? nodes?.get(id) : undefined;
      if (!nodes || !n) return { elements: [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1] };
      const b = isBody(n) ? page.body(n) : null, w = b ? { p: b.p, yaw: 0 } : placedOf(nodes, n.id) ?? { p: [0, 0, 0], yaw: 0 };
      const c = Math.cos(w.yaw), s = Math.sin(w.yaw);
      return { elements: [c, 0, -s, 0, 0, 1, 0, 0, s, 0, c, 0, w.p[0], w.p[1], w.p[2], 1] };
    },
  };
  const mine = { capture, world, director: { get t() { return page.t(); } } };
  host.v2 = mine;
  return { retire: () => { if (host.v2 === mine) delete host.v2; } };
}
