// #10950: where a double click or a double tap sets the visitor down, and what they look at from there: a person's eyes over
// the floor that was clicked, some steps before the place, nearly level, so the horizon and the sky are in the picture.
//
// - A place on the ground, a floor or a deck: seen in the visitor's own heading, or with the Souls near it in the picture
//   when they are in clear sight.
// - A wall, a roof, a tree's crown: from the ground before it, facing it.
// - A Soul: from its face side when that is clear. A thing: from its front, as far away as its size asks.
// Never inside a solid or a body, never with a wall at the nose, never farther from the place than before.
//
// Pure: the drawn world is asked through a probe (camera/place-probe.ts's contract) and the height of the land or water. It
// chooses a view only; WorldRtsCamera flies there.
import type { SolidProbe, V3 } from './place-shot.ts';
type Mut3 = [number, number, number];

export type Body = { /** Its feet. */ at: V3; /** The unit way it faces on the ground. */ face: V3 };
export type LandingWorld = {
  solid: SolidProbe;
  /** The land or the water's surface, null where the world has none. */
  ground: (x: number, z: number) => number | null;
  /** The Souls here now. */
  bodies: readonly Body[];
};
export type Click = {
  /** The visitor's eye and heading (radians; 0 looks along -z, + turns right). */
  eye: V3; yaw: number;
  /** The clicked point, and which way its surface faces (toward the eye); null: the land. */
  point: V3; normal: V3 | null;
  /** The picture: the tangent of half its height's angle, and its width over its height. */
  half: number; aspect: number;
  soul?: Body | null;
  /** A thing's middle, half its diagonal, and the side its entry says one stands to use it. */
  thing?: { center: V3; radius: number; front: V3 | null } | null;
};
export type Landing = { eye: V3; yaw: number; pitch: number };

const DEG = Math.PI / 180;
export const LANDING = {
  /** The eye over the floor (m), the pitch (radians), and how far the pitch may give way to keep the place in the picture. */
  eye: 1.7, pitch: -4 * DEG, down: -8 * DEG, up: 0,
  /** How far before the place (m), and the nearest from which the place is still in the picture. */
  before: 8, near: 4,
  /** A Soul is seen from here. */
  soul: 4.5,
  /** Souls this near the place are looked at (m), those within `group` of the nearest one together, from `souls` m or nearer;
   *  never by a turn of more than `turn`. */
  around: 25, group: 6, souls: 9, turn: 120 * DEG,
  /** Nothing solid in the middle of the picture nearer than this (m), where the world allows. */
  open: 6,
  /** Room round the eye from solids and from bodies (m). */
  clear: 0.6, body: 1.5, headroom: 0.3,
  /** A surface this far over the land is no ground (m). */
  raised: 0.6,
  /** A thing larger than this (half its diagonal, m) is walked on or stood before, not looked at as one piece. */
  large: 3,
} as const;

const DOWN: V3 = [0, -1, 0], UP: V3 = [0, 1, 0], L = LANDING;
const flat = (x: number, z: number) => Math.hypot(x, z);
const ahead = (yaw: number): V3 => [Math.sin(yaw), 0, -Math.cos(yaw)];
const yawTo = (a: V3, b: V3) => Math.atan2(b[0] - a[0], a[2] - b[2]);
const wrap = (a: number) => Math.atan2(Math.sin(a), Math.cos(a));
const gaze = (yaw: number, pitch: number): V3 => [Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), -Math.cos(yaw) * Math.cos(pitch)];
const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));
/** Round the compass in eight, and each turn away from a wish, the smallest first. */
const ROUND = Array.from({ length: 8 }, (_, i) => ahead(i * 45 * DEG)), TURNS = [0, 30, -30, 60, -60, 90, -90, 120, -120, 150, -150, 180].map((d) => d * DEG);

/** Whether nothing solid stands between two points, asked both ways (a drawn face is one-sided). */
function sees(w: LandingWorld, a: V3, b: V3, short = 0.1): boolean {
  const d: V3 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]], l = Math.hypot(...d); if (l <= short) return true;
  const u: V3 = [d[0] / l, d[1] / l, d[2] / l];
  for (let s = 1; s < l - 0.5; s += 1) { const g = w.ground(a[0] + u[0] * s, a[2] + u[2] * s); if (g !== null && a[1] + u[1] * s < g - 0.05) return false; }
  return w.solid(a, u, l - short) === null && w.solid([b[0] - u[0] * short, b[1] - u[1] * short, b[2] - u[2] * short], [-u[0], -u[1], -u[2]], l - short) === null;
}
/** What one stands on at (x, z), coming down from head height over `near`; null off the land with nothing under. */
function floorAt(w: LandingWorld, x: number, z: number, near: number): number | null {
  const g = w.ground(x, z), from = Math.max(near, g ?? near) + 2.1, d = w.solid([x, from, z], DOWN, from - Math.min(near, g ?? near) + 6), h = d === null ? null : from - d;
  return h === null ? g : g === null ? h : Math.max(h, g);
}

/** What was clicked: a floor to stand on (land, deck, a room's floor), or something to stand before, on the side `out`. */
function surface(w: LandingWorld, c: Click): { floor: number } | { out: V3 | null } {
  const [x, y, z] = c.point, n = c.normal, g = w.ground(x, z), over = g === null ? 0 : y - g;
  if (n && Math.abs(n[1]) < 0.5) { const l = flat(n[0], n[2]) || 1; return over < 0.12 ? { floor: y } : { out: [n[0] / l, 0, n[2] / l] }; }
  if (n && n[1] < 0) return { out: null };
  if (over < L.raised) return { floor: g === null ? y : Math.max(y, g) };
  if (c.eye[1] - y < 3.2 || w.solid([x, y + 0.1, z], UP, 9) !== null) return { floor: y };  // the visitor stands there already, or a roof covers it
  // a deck goes on round the place; a crown, a pitched roof or a lamp's cap doesn't, and under a flat roof are walls
  const level = (r: number, off: number) => ROUND.filter((u) => { const d = w.solid([x + u[0] * r, y + 1, z + u[2] * r], DOWN, 1 + off); return d !== null && d > 1 - off; }).length;
  if (level(1.6, 0.35) < 5 || level(4, 0.8) < 2) return { out: null };
  let under = y;
  for (let i = 0; i < 4 && y - under < 1.8; i++) { const d = w.solid([x, under - 0.05, z], DOWN, 12); if (d === null) { under = g ?? under; break; } under -= 0.05 + d; }
  if (y - under < 1.8) return { floor: y };
  const low = Math.min(under + 1.3, y - 0.3);  // walls from within, or a solid block from without
  return ROUND.filter((u) => w.solid([x, low, z], u, 15) !== null || w.solid([x + u[0] * 15, low, z + u[2] * 15], [-u[0], 0, -u[2]], 15) !== null).length >= 6 ? { out: null } : { floor: y };
}
/** The open ground before something solid: from `at`, the way `out`. */
function foot(w: LandingWorld, at: V3, out: V3): Mut3 | null {
  for (let s = 0; s <= 30; s += 0.5) {
    const x = at[0] + out[0] * s, z = at[2] + out[2] * s, g = w.ground(x, z), top = Math.max(at[1], g ?? at[1]) + 1, d = w.solid([x, top, z], DOWN, top - (g ?? at[1] - 12));
    const h = d === null ? g : top - d; if (h !== null && (g === null || h - g < L.raised) && at[1] - h > (s ? 0 : -1)) return [x, h, z];
  }
  return null;
}

/** The place in the picture from `eye`: a pitch between `down` and `up`, the usual one when that does; null: none does. */
function pitchFor(c: Click, eye: V3, yaw: number, p: V3): number | null {
  const d = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]], f = ahead(yaw), on = d[0] * f[0] + d[2] * f[2], side = -d[0] * f[2] + d[2] * f[0];
  if (on < 0.3) return null;
  for (const pitch of [L.pitch, -6 * DEG, -2 * DEG, L.down, L.up]) {
    const depth = on * Math.cos(pitch) + d[1] * Math.sin(pitch), rise = d[1] * Math.cos(pitch) - on * Math.sin(pitch);
    if (depth > 0 && Math.abs(rise) < depth * c.half * 0.93 && Math.abs(side) < depth * c.half * c.aspect * 0.93) return pitch;
  }
  return null;
}
/** How far it is open in the middle of the picture (m, up to `far`): five looks, bodies and rising land counted. */
function openAhead(w: LandingWorld, eye: V3, yaw: number, far: number): number {
  let open = far;
  for (const [dy, dp] of [[0, -2], [-9, -2], [9, -2], [0, 6], [0, -7]]) {
    const u = gaze(yaw + dy * DEG, dp * DEG); open = Math.min(open, w.solid(eye, u, open) ?? open);
    for (let s = 1; s < open; s += 1) { const g = w.ground(eye[0] + u[0] * s, eye[2] + u[2] * s); if (g !== null && eye[1] + u[1] * s < g) open = s; }
  }
  const f = ahead(yaw);
  for (const b of w.bodies) { const x = b.at[0] - eye[0], z = b.at[2] - eye[2], on = x * f[0] + z * f[2]; if (on > 0 && on < open && Math.abs(-x * f[2] + z * f[0]) < 0.4 && Math.abs(b.at[1] - eye[1] + L.eye) < 2) open = on; }
  return open;
}
/** How many of six looks to the sides of the picture's middle meet something nearer than `near`: a wall there fills the view as well. */
const filled = (w: LandingWorld, c: Click, eye: V3, yaw: number, near: number) => [-0.85, -0.6, -0.35, 0.35, 0.6, 0.85].filter((k) => w.solid(eye, gaze(yaw + Math.atan(k * c.half * c.aspect), 3 * DEG), near) !== null).length;
/** A person's eyes at (x, z) over a floor like the place's, or null where nobody could stand. */
function standAt(w: LandingWorld, x: number, z: number, near: number, step: number): Mut3 | null {
  const y = floorAt(w, x, z, near), g = w.ground(x, z); if (y === null) return null;
  if (g !== null && y - g > L.raised && Math.abs(y - near) > step) return null;  // on top of something, or off the deck
  const eye: Mut3 = [x, y + L.eye, z];
  if (w.bodies.some((b) => flat(b.at[0] - x, b.at[2] - z) < L.body && Math.abs(b.at[1] - y) < 2)) return null;
  if (w.solid(eye, UP, L.headroom) !== null || w.solid([x, y + 0.5, z], UP, L.eye - 0.5) !== null) return null;
  for (const u of ROUND) if (w.solid(eye, u, L.clear) !== null || w.solid([x + u[0] * L.clear, eye[1], z + u[2] * L.clear], [-u[0], 0, -u[2]], L.clear) !== null) return null;
  return eye;
}

type Wish = {
  /** What is stood before, and the point there that must be in clear sight. */
  base: V3; sight: V3; /** The last metres before it are its own. */ short?: number;
  /** The heading wished for (from the stand toward `base`), the distances to try, and what is looked at from there. */
  yaw: number; far: readonly number[]; look: V3 | null;
  turns: readonly number[]; /** As open as this ahead is enough (m). */ open: number; step: number;
  /** Must be in the picture; `seen`: must be in clear sight too. */
  keep: readonly V3[]; seen?: V3;
  /** Any stand will do when none is good. */
  settle: boolean;
};
function stand(w: LandingWorld, c: Click, wish: Wish): Landing | null {
  let best: Landing | null = null, score = -Infinity;
  for (const turn of wish.turns) for (const far of wish.far) {
    const way = ahead(wish.yaw + turn), eye = standAt(w, wish.base[0] - way[0] * far, wish.base[2] - way[2] * far, wish.base[1], wish.step);
    if (!eye || !sees(w, eye, wish.sight, wish.short ?? 0.4) || wish.seen && !sees(w, eye, wish.seen, 0.5)) continue;
    const yaw = wish.look ? yawTo(eye, wish.look) : wish.yaw + turn, pitches = wish.keep.map((p) => pitchFor(c, eye, yaw, p)), kept = pitches.every((p) => p !== null);
    let open = openAhead(w, eye, yaw, 8); const on = ahead(yaw);
    if (w.ground(eye[0] + on[0] * 15, eye[2] + on[2] * 15) === null && w.ground(eye[0], eye[2]) !== null) open = Math.min(open, wish.open - 0.5);  // out over the edge of the land
    const at: Landing = { eye, yaw: wrap(yaw), pitch: pitches[0] ?? L.pitch };
    const sides = kept && open >= wish.open || wish.settle ? filled(w, c, eye, yaw, clamp(far * 0.8, 5, 12)) : 6;  // clearly nearer than the place
    if (kept && open >= wish.open && sides <= 1) return at;
    if (!wish.settle) continue;
    const s = Math.min(open, wish.open) + (kept ? 3 : 0) - sides * 0.6; if (s > score + 0.25) { best = at; score = s; }
  }
  if (!best || openAhead(w, best.eye, best.yaw, 3) >= 3) return best;
  // a wall at the nose from every side: turn on the spot to the nearest open way, else the most open one
  let most = 0, to = best.yaw;
  for (const turn of TURNS) { const open = openAhead(w, best.eye, best.yaw + turn, L.open); if (open > most + 0.25) { most = open; to = wrap(best.yaw + turn); if (open >= L.open) break; } }
  return { eye: best.eye, yaw: to, pitch: L.pitch };
}

/** Where to stand and look for this click; null: nobody could stand near it. */
export function landing(c: Click, w: LandingWorld): Landing | null {
  const p = c.point, way = Math.hypot(p[0] - c.eye[0], p[1] - c.eye[1], p[2] - c.eye[2]), h = ahead(c.yaw), sides = [1, 0.75, 0.55];
  // never farther from the place than half the way there, but far enough to have it in the picture; and near the floor no step back at all
  const reach = (full: number, near: number, b: V3 = p) => {
    const s = Math.min(full, Math.max(way / 2, Math.min(way, near))), on = (b[0] - c.eye[0]) * h[0] + (b[2] - c.eye[2]) * h[2], low = c.eye[1] - b[1] < L.near;
    return low ? Math.max(0.5, Math.min(s, Math.max(on, 0.5))) : s;
  };
  if (c.soul) {
    const b = c.soul.at, far = reach(L.soul, L.soul, b), face = yawTo([b[0] + c.soul.face[0], 0, b[2] + c.soul.face[2]], [b[0], 0, b[2]]), others = { ...w, bodies: w.bodies.filter((o) => flat(o.at[0] - b[0], o.at[2] - b[2]) > 0.3) }, chest: V3 = [b[0], b[1] + 1.2, b[2]];
    const wish = { base: b, sight: chest, look: b, far: [Math.max(far, 2.4), 3.4], open: 2.2, step: 0.8, keep: [chest], settle: false };
    return stand(others, c, { ...wish, yaw: face, turns: TURNS.slice(0, 5) }) ?? stand(others, c, { ...wish, yaw: c.yaw, turns: TURNS, settle: true });
  }
  const thing = c.thing, tall = (r: number) => Math.max(r * 2.4, 2.6), small = thing && thing.radius <= L.large ? thing : null, s = surface(w, c);
  if (small && !('floor' in s && p[1] - (floorAt(w, p[0], p[2], s.floor - 2) ?? p[1]) < 0.05 && small.center[1] - s.floor < 0.1)) {
    const m = small.center, low = floorAt(w, m[0] + h[0] * -(small.radius + 0.6), m[2] + h[2] * -(small.radius + 0.6), m[1] - 1.5) ?? m[1], base: V3 = [m[0], low, m[2]];
    const wish = { base, sight: m, short: small.radius, look: m, far: sides.map((k) => reach(tall(small.radius), 2.6, base) * k), open: 1.5, step: 1.2, keep: [m] };
    const at = (small.front ? stand(w, c, { ...wish, yaw: yawTo([m[0] + small.front[0], 0, m[2] + small.front[2]], [m[0], 0, m[2]]), turns: TURNS.slice(0, 5), settle: false }) : null) ?? stand(w, c, { ...wish, yaw: c.yaw, turns: TURNS, settle: true });
    if (at) return at;
  }
  if ('out' in s) {
    // before it, on the side that was clicked (a roof, a crown: the visitor's side), as far off as it is large
    const outs = [s.out, [-h[0], 0, -h[2]] as V3, ...TURNS.slice(1).map((t) => { const u = ahead(c.yaw + t); return [-u[0], 0, -u[2]] as V3; })].filter((u): u is V3 => !!u);
    // first with the very place in the picture, however high, from the side that was clicked; then with the foot of it; then anywhere
    for (const [settle, high] of [[false, true], [false, false], [true, false]]) for (const out of high ? outs.slice(0, 2) : outs) {
      const f = foot(w, p, out); if (!f) continue;
      const size = Math.max(p[1] - f[1], thing ? Math.min(thing.radius, 14) : 0), full = high ? clamp((p[1] - f[1] - L.eye) / (c.half * 0.9), L.before, 28) : clamp(size * 1.8, L.before, 22), m = thing && thing.radius < 14 ? thing.center : p, far = Math.max(reach(full, L.near, f), 3);
      const at = stand(w, c, { base: f, sight: [f[0], f[1] + 1, f[2]], look: [(m[0] + p[0]) / 2, 0, (m[2] + p[2]) / 2], yaw: Math.atan2(-out[0], out[2]), far: (high ? [1.15, 1] : sides).map((k) => far * k), open: Math.min(4, far * 0.6), step: 1.2, turns: settle ? TURNS : TURNS.slice(0, 5), keep: [high ? p : [p[0], Math.min(p[1], f[1] + 2), p[2]]], settle });
      if (at) return at;
    }
  }
  const base: V3 = [p[0], 'floor' in s ? s.floor : w.ground(p[0], p[2]) ?? p[1], p[2]], sight: V3 = [p[0], base[1] + 0.9, p[2]], far = reach(L.before, L.near);
  const near = w.bodies.map((b) => ({ b, d: flat(b.at[0] - p[0], b.at[2] - p[2]) })).filter((x) => x.d <= L.around && Math.abs(x.b.at[1] - base[1]) < 6).sort((a, b) => a.d - b.d);
  for (const first of near.slice(0, 4)) {
    const group = near.filter((x) => flat(x.b.at[0] - first.b.at[0], x.b.at[2] - first.b.at[2]) <= L.group), k = 1 / group.length;
    const m: V3 = [group.reduce((a, x) => a + x.b.at[0] * k, 0), base[1], group.reduce((a, x) => a + x.b.at[2] * k, 0)], off = flat(m[0] - p[0], m[2] - p[2]);
    const yaw = off > 3 ? yawTo(p, m) : c.yaw; if (Math.abs(wrap(yaw - c.yaw)) > L.turn) continue;
    const d = clamp(L.souls - Math.max(0, first.d), Math.min(L.near, far), far), chest: V3 = [first.b.at[0], first.b.at[1] + 1.2, first.b.at[2]];
    const at = stand(w, c, { base, sight, look: m, yaw, far: [d, far], open: 3, step: 1.2, turns: TURNS.slice(0, 5), keep: [base, chest], seen: chest, settle: false }); if (at) return at;
  }
  return stand(w, c, { base, sight, look: null, yaw: c.yaw, far: sides.map((k) => far * k), open: L.open, step: 1.2, turns: TURNS, keep: [base], settle: true })
    // no place before it: over it
    ?? ((eye) => eye && { eye, yaw: c.yaw, pitch: L.pitch })(standAt(w, base[0], base[2], base[1], 1.2));
}

/** Seconds in the air, for `metres` of way. */
export const flightSeconds = (metres: number) => 0.8 + 0.8 * clamp((metres - 15) / 105, 0, 1);
const ease = (t: number) => { const k = clamp(t, 0, 1); return k * k * (3 - 2 * k); };
/** Where the eye is at `t` (0..1) of its way: the height first by `lead` (1: a straight line). */
export function along(from: V3, to: V3, t: number, lead: number): Mut3 {
  const k = ease(t), y = ease(t * lead); return [from[0] + (to[0] - from[0]) * k, from[1] + (to[1] - from[1]) * y, from[2] + (to[2] - from[2]) * k];
}
/** The view at `t`: the heading turns all the way, the pitch comes up in the second half. */
export function viewAlong(from: { yaw: number; pitch: number }, to: { yaw: number; pitch: number }, t: number) {
  return { yaw: from.yaw + wrap(to.yaw - from.yaw) * ease(t), pitch: from.pitch + (to.pitch - from.pitch) * ease((t - 0.35) / 0.65) };
}
/** How the eye may fly there without passing a solid: height first, else straight, else not at all (null: a dip to dark). */
export function wayThere(w: Pick<LandingWorld, 'solid'>, from: V3, to: V3): number | null {
  for (const lead of [1.25, 1]) {
    let at: V3 = from, free = true;
    for (let i = 1; i <= 12 && free; i++) {
      const next = along(from, to, i / 12, lead), d: V3 = [next[0] - at[0], next[1] - at[1], next[2] - at[2]], l = Math.hypot(...d); if (l < 1e-6) continue;
      const u: V3 = [d[0] / l, d[1] / l, d[2] / l]; free = w.solid(at, u, l) === null && w.solid(next, [-u[0], -u[1], -u[2]], l) === null; at = next;
    }
    if (free) return lead;
  }
  return null;
}
