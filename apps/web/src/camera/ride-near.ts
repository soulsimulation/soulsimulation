import * as THREE from 'three';
/** The camera of a ride that is small as drawn (a bicycle, a cart): near it, low, on the open street. A ride as big as a balloon keeps
 *  the shot from far off (`riderPose`), and so does one whose size the page cannot say.
 *
 *  By a ride that stands the camera stands too, and turns after it when it goes, until it is past. By one that goes a shot stands in
 *  one direction and at one distance from its rider for as long as it lasts, and travels along: beside and a little ahead, where the
 *  face is seen, else beside, else behind and aside, straight behind only where nothing else is free. Before it is taken it is tried on
 *  the way ahead: the place, the camera's own way from one place to the next, and the line to the rider's head. It never
 *  goes into a building the rider is not in, nor looks through one. A
 *  wall ahead ends the shot before it hides the rider: by a cut to the place that lasts longest. */
export type Checks = { /** Room about a point. */ clear(p: readonly number[], radius: number): boolean; /** Nothing drawn stands between, seen from `a`. */ sees(a: readonly number[], b: readonly number[]): boolean;
  /** How far from `a` towards `b` the first thing is, seen from either side; Infinity: nothing. */ reach(a: readonly number[], b: readonly number[]): number;
  /** How far from `a` towards `b` a building begins that the rider is not in, whatever its walls are made of (glass hides nobody, its frames do); Infinity: none does. */ indoors?(a: readonly number[], b: readonly number[]): number };
/** Where the ride goes: flat `[s, x, y, z]`, from the moment shown (s 0); `known`: so far ahead the world has told it (s), the rest is straight on. */
export type Way = { at: readonly number[]; known: number };
export type Size = { /** Its longest side, m. */ long: number; /** Half its narrowest, m. */ half: number };
export type Place = { azimuth: number; far: number };
/** What is known of a place on the way ahead, in the world's time (s): tried up to `to`, where the ride is at `p`; since when the rider is hidden; the moments they were; when the place ends. */
type Tried = { to: number; p: readonly number[]; hid: number | null; posts: readonly number[]; ends: { at: number; wall: boolean } | null };
type Found = Place & { /** The seconds it stays free (Infinity: as far as was tried). */ lasts: number; /** How often something passes before the rider in that time. */ posts: number; /** How much of the face it shows, as `worth` counts it. */ shows: number };
export type NearRide = { size: Size; /** Null: its first place is still looked for, one direction a picture. */ place: Place | null; tried: Tried | null; /** When this shot began, when it was last looked at, when the next is looked for at the earliest. */ since: number; checked: number; again: number;
  /** How many shots it has had; whether this picture is the first of one. */ n: number; cut: boolean; travel: number | null;
  /** Since when, at each look, the rider is hidden where the ride is now: by what came in between, also while the ride stands (s, the page's clock). */ bad: number | null;
  /** Where the camera stands, by a ride that stood when the shot began; null: it travels along. Since when the rider's back is to it. */
  stands: readonly number[] | null; away: number | null; /** #12194: its time is up and no other side shows a face: somebody else is shown. */ over?: boolean;
  /** Looking for the next place: the directions still to try, the best so far; `other`: only for a change, nothing is in the way. */ search: { left: number[]; best: Found | null; other: boolean } | null };

export const NEAR = {
  /** The camera stands so many lengths of the ride off, between these (m); as far as `most` it is the shot from far off. */
  lengths: 1.6, least: 6, most: 14,
  /** Where a wall leaves less room than that it goes nearer, to `tight` (m), and stands `off` before the wall. `room` of its distance is as good as all of it. */
  tight: 2, off: .5, room: .75,
  /** Room about the lens (m). */
  lens: .3,
  /** Things that pass before the rider so many times in `ahead` s hide them as a wall does (a row of trees). */
  row: 3,
  /** No shot begins where something thin passes before the rider in its first seconds, if there is another place: looked for at every so many metres of the way. */
  thin: 1.5, thinStep: .15,
  /** The way ahead is tried so often (s, m); a new place so far (s). */
  each: .4, step: .5, ahead: 4,
  /** A shot is looked at so often (s); the next is looked for once it ends within `soon` (s), and after a search in vain so much later. */
  look: .2, soon: 1.1, again: .5,
  /** Hidden where the ride is now for so long: no post that passes (s). A size nobody could say is asked for again so often (s). */
  bad: .35, ask: .5,
  /** No cut sooner after another, but where the camera itself would meet a wall (s); while the viewer stays, another side after so long (s). */
  cut: 4, anew: 48, /** #12194: so is a ride of several, stayed on or not: a talk aboard stands no longer from one side (s). A face is seen from so far aside of the way it looks (radians). */ talk: 15, face: 1.2,
  /** The first place is looked for so long at most, if one is found by then (s). */ first: .4,
  /** A camera that stands does so at least this long (s) while the rider is seen, and until the ride is so much farther than the place was. */
  shot: 2.5, past: 1.7,
  /** The rider's back is to the camera (it turned a corner) for so long: another side, if one shows the face (s). */ away: 2.5,
  /** A ride that has stood still for so long is no ride any more: whoever sits on it is filmed as anybody who sits (s), until it moves this far (m). */ halt: 3, stir: .3,
} as const;
/** The directions tried, from straight behind (radians), on one side of the rider: those that show the face, best first; then beside, and behind aside. */
const FACE = [2.1, 1.8, 2.5], REST = [1.45, 1, .6];
const HEAD = 1.6;

/** How far off a ride of this size is filmed; null: from far off, as a balloon is. */
export function nearBy(size: Size | null): number | null {
  if (!size) return null;
  const far = Math.max(NEAR.least, size.long * NEAR.lengths);
  return far < NEAR.most ? far : null;
}
/** The size of the thing drawn at `at` (the page marks what it draws with its thing's id), without who sits on it; null: none is there. */
export function drawnSize(roots: readonly THREE.Object3D[], at: readonly number[]): Size | null {
  let best: THREE.Object3D | null = null, near = .5;
  const see = (o: THREE.Object3D) => {
    if (o.userData.entity !== undefined) { const m = o.matrixWorld.elements, d = Math.hypot(m[12] - at[0], m[13] - at[1], m[14] - at[2]); if (d < near) { near = d; best = o; } return; }
    for (const c of o.children) see(c);
  };
  roots.forEach(see);
  if (!best) return null;
  const s = new THREE.Box3().setFromObject(best).getSize(new THREE.Vector3());
  return s.x + s.y + s.z > 0 ? { long: Math.max(s.x, s.y, s.z), half: Math.min(s.x, s.z) / 2 } : null;
}
/** How high over the ride's floor the camera stands and looks: low and level by a small one, up to a big one's. */
const height = (far: number) => { const k = Math.max(0, Math.min(1, (far - NEAR.least) / (NEAR.most - NEAR.least))); return { eye: 1.9 + 1.7 * k, aim: 1.2 + 1.8 * k }; };
export function nearPose(at: readonly number[], size: Size, place: { azimuth: number; far: number }) {
  const h = height(nearBy(size) ?? NEAR.most);
  return { position: [at[0] + Math.cos(place.azimuth) * place.far, at[1] + h.eye, at[2] + Math.sin(place.azimuth) * place.far] as [number, number, number],
    target: [at[0], at[1] + h.aim, at[2]] as [number, number, number], fov: 45 };
}
/** What has to be seen from there: the rider's head, up to the ride itself (what the rider sits in hides nobody). */
function riderAt(p: readonly number[], eye: readonly number[], size: Size): number[] {
  const head = [p[0], p[1] + HEAD, p[2]], short = Math.max(.6, size.half + .3) / Math.hypot(eye[0] - head[0], eye[1] - head[1], eye[2] - head[2]);
  return head.map((x, k) => x + (eye[k] - x) * short);
}
/** Whether no building the rider is not in stands on the line. */
const open = (a: readonly number[], b: readonly number[], see: Checks) => (see.indoors?.(a, b) ?? Infinity) === Infinity;
/** Tries a place on the way ahead up to `until` (s), on from what `was` tried: it ends where the camera would meet something, or where the
 *  rider is hidden at two moments on end (one is a post that passes) or by one thing after another. */
export function tryPlace({ at }: Way, size: Size, place: Place, see: Checks, clock: number, until: number, was: Tried | null = null): Tried {
  const eyeAt = (p: readonly number[]) => nearPose(p, size, place).position, sees = (p: readonly number[], eye: readonly number[]) => { const head = riderAt(p, eye, size); return see.sees(eye, head) && open(head, eye, see); };
  const here = at.slice(1, 4), t: Tried = was ? { ...was } : { to: clock, p: here, hid: sees(here, eyeAt(here)) ? null : clock, posts: [], ends: see.clear(eyeAt(here), NEAR.lens) ? null : { at: clock, wall: true } };
  for (let i = 4; i < at.length && !t.ends && at[i] <= until + 1e-6; i += 4) {
    const c = clock + at[i], p = at.slice(i + 1, i + 4); if (c - t.to < NEAR.each - 1e-6 || Math.hypot(p[0] - t.p[0], p[1] - t.p[1], p[2] - t.p[2]) < NEAR.step) continue;
    const from = eyeAt(t.p), eye = eyeAt(p);
    if (!see.sees(from, eye) || !see.sees(eye, from) || !see.clear(eye, NEAR.lens) || !open(from, eye, see)) t.ends = { at: t.hid ?? c, wall: true };
    else if (sees(p, eye)) t.hid = null; else if (t.hid !== null) t.ends = { at: t.hid, wall: false };
    else { t.hid = c; t.posts = [...t.posts.filter((x) => c - x < NEAR.ahead), c]; if (t.posts.length >= NEAR.row) t.ends = { at: c, wall: false }; }
    t.to = c; t.p = p;
  }
  return t;
}
/** Whether something passes before the rider in the first `NEAR.thin` s of a place, however thin it is (`tryPlace` looks at moments, and a post stands between two of them). */
function crossed({ at }: Way, size: Size, place: Place, see: Checks): boolean {
  let last = at.slice(1, 4), gone = 0;
  for (let i = 4; i < at.length && at[i] <= NEAR.thin + 1e-6; i += 4) {
    const p = at.slice(i + 1, i + 4), by = Math.hypot(p[0] - last[0], p[2] - last[2]);
    for (; gone <= by && by > 0; gone += NEAR.thinStep) { const q = last.map((x, k) => x + (p[k] - x) * gone / by), eye = nearPose(q, size, place).position; if (!see.sees(eye, riderAt(q, eye, size))) return true; }
    gone -= by; last = p;
  }
  return false;
}
/** What a place is worth: first that it lasts, then that it isn't much nearer than it should be and little passes before the rider, then how
 *  much of the face it shows. Without the last, FREE: nothing after it in the order is looked for. */
const FREE = 2.5, worth = (p: Found, full: number) => 1.5 * Math.min(1, p.lasts / NEAR.ahead) + Math.min(1, p.far / full / NEAR.room) - .2 * p.posts + p.shows;
/** The place in one direction: as far off as it should be, or as the first wall behind the rider leaves; null: no room. */
function placeAt(way: Way, size: Size, azimuth: number, travel: number, see: Checks, clock: number): Found | null {
  const [, x, y, z] = way.at, full = nearBy(size)!, eye = nearPose([x, y, z], size, { azimuth, far: full }).position;
  const rim = [x + Math.cos(azimuth) * size.half, y + HEAD, z + Math.sin(azimuth) * size.half];
  const free = size.half + Math.min(see.reach(rim, eye), see.indoors?.(rim, eye) ?? Infinity), room = free === Infinity ? full : Math.min(full, free - NEAR.off);
  let best: Found | null = null; const off = apart(azimuth, travel), shows = off < 1.4 ? .6 : off < 1.8 ? .4 : off < 2.7 ? .2 : 0;
  for (const far of room > full * NEAR.room ? [room, full * .6] : [room]) {
    if (far < NEAR.tight) continue;
    const t = tryPlace(way, size, { azimuth, far }, see, clock, NEAR.ahead), lasts = (t.ends?.at ?? t.hid ?? Infinity) - clock, p = { azimuth, far, lasts, posts: t.posts.length, shows };
    if (lasts > 0 && p.posts < NEAR.row && crossed(way, size, p, see)) p.posts = NEAR.row;
    if (lasts > 0 && (!best || worth(p, full) > worth(best, full))) best = p;
    if (worth(p, full) - shows >= FREE) break;
  }
  return best;
}
const apart = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b)));
/** The way it travels: over what is known of it, else as it did, else the way it stands (a thing's front is its +z, and `yaw` turns against the angles here). */
function heading({ at }: Way, was: number | null, yaw: number): number {
  for (let i = at.length - 4; i > 0; i -= 4) { const x = at[i + 1] - at[1], z = at[i + 3] - at[3]; if (Math.hypot(x, z) > .4) return Math.atan2(z, x); }
  return was ?? Math.PI / 2 + yaw;
}
/** Whether it goes, in what is known of its way. */
const goes = ({ at, known }: Way) => { for (let i = 4; i < at.length && at[i] <= known + 1e-6; i += 4) if (Math.hypot(at[i + 1] - at[1], at[i + 3] - at[3]) > .4) return true; return false; };
/** The shot of a ride that has its place. */
export function nearShot(r: NearRide, at: readonly number[]) { const pose = nearPose(at, r.size, r.place!); return r.stands ? { ...pose, position: [...r.stands] as [number, number, number] } : pose; }
/** A ride that has no place yet; `n`: another picture of it was shown before (its first place is a cut then). */
export const unplaced = (size: Size, now: number, n = 0): NearRide => ({ size, place: null, tried: null, since: now, checked: now, again: -Infinity, n, cut: false, travel: null, bad: null, stands: null, away: null, search: null });
/** The same ride, somewhere else from one picture to the next (the page stood still for a moment): its place is looked at anew, before anything else. */
export const movedOn = (r: NearRide): NearRide => ({ ...r, tried: null, bad: null, stands: null, away: null, search: null, checked: -Infinity, cut: false });
/** Whether this picture asks for what is drawn. */
export const looksNow = (r: NearRide | null, now: number) => !r?.place || !!r.search || now - r.checked >= NEAR.look || now < r.checked;
/** This picture's place by a small ride. `now`: the page's clock, `clock`: the world's (s). `turn`: which side is tried first, the other each time a ride is shown.
 *  `faces`: the ways they look whom the picture is of, where several are aboard: a side that shows one of them comes first, whichever way the ride goes.
 *  `whole`: there is no picture to stand while the first place is looked for, so it is found on this one. */
export function rideNear(was: NearRide | null, size: Size, way: Way, yaw: number, now: number, clock: number, staying: boolean, turn: number, see: Checks, whole = false, faces?: readonly number[]): NearRide {
  const travel = heading(way, was?.travel ?? null, yaw), going = goes(way), p = way.at.slice(1, 4);
  const shown = (a: number) => !faces || faces.some((f) => apart(a, f) < NEAR.face);
  const order = (k: number) => [...FACE.map((x) => k * x), ...FACE.map((x) => -k * x), ...REST.flatMap((x) => [k * x, -k * x]), 0].map((x) => travel + Math.PI + x);
  // (to either side of a face first, and those further round that show one; then the others)
  const sides = (k: number) => faces ? [...faces.flatMap((f) => [f + k * .65, f - k * .65]), ...order(k).sort((a, b) => +shown(b) - +shown(a))] : order(k);
  const full = nearBy(size)!, better = (a: Found | null, b: Found | null) => !a || b && worth(b, full) > worth(a, full) + .05 ? b : a, good = (q: Found | null) => !!q && worth(q, full) - q.shows >= FREE;
  const begun = (q: Place | null, n: number): NearRide => {
    const place = q ? { azimuth: q.azimuth, far: q.far } : { azimuth: travel + Math.PI, far: NEAR.tight };
    return { size, place, tried: null, since: now, checked: now, again: -Infinity, n, cut: n > 0, travel, bad: null, stands: going ? null : nearPose(p, size, place).position, away: null, search: null };
  };
  if (!was?.place) {
    const r = was ?? unplaced(size, now), q = r.search ??= { left: sides(turn % 2 ? -1 : 1), best: null, other: false };
    do q.best = better(q.best, placeAt(way, size, q.left.shift()!, travel, see, clock)); while (whole && q.left.length && !good(q.best));
    return !q.left.length || good(q.best) || q.best && now - r.since >= NEAR.first ? begun(q.best, r.n) : r;
  }
  const r = was, here = was.place; r.cut = false; r.travel = travel;
  const eye = r.stands ?? nearPose(p, size, here).position, from = Math.atan2(eye[2] - p[2], eye[0] - p[0]), behind = Math.atan2(Math.sin(from - travel - Math.PI), Math.cos(from - travel - Math.PI));
  const old = now - r.since >= (staying ? NEAR.anew : faces ? NEAR.talk : Infinity), hid = () => r.bad !== null && now - r.bad >= NEAR.bad;
  // (a camera that stands: the ride has gone past)
  const past = !!r.stands && now - r.since >= NEAR.shot && Math.hypot(eye[0] - p[0], eye[2] - p[2]) > here.far * NEAR.past;
  const left = () => hid() || past ? 0 : (r.tried?.ends?.at ?? Infinity) - clock;
  if (now - r.checked >= NEAR.look || now < r.checked) {
    // (a ray of its own: what was seen a while ago is no answer; one that stands has no way ahead tried, so a building is asked for here)
    const head = riderAt(p, eye, size), blind = see.reach(eye, head) !== Infinity || !!r.stands && !open(head, eye, see);
    // (it went on without a picture: a place that is no good there isn't shown)
    if (blind && r.checked === -Infinity) return { ...unplaced(size, now, r.n + 1), travel };
    r.bad = blind ? r.bad ?? now : null; r.checked = now;
    // (what hid the rider is passed: the way is tried from here again; so it is when the time shown went back)
    if (r.tried && (left() < -NEAR.each || r.tried.to - clock > 2 * NEAR.ahead)) r.tried = null;
    if (!r.stands) r.tried = tryPlace(way, size, here, see, clock, Math.min(way.known, NEAR.soon), r.tried);
    r.away = !faces && !r.stands && going && Math.abs(behind) < Math.PI - 1.8 ? r.away ?? now : null;
    const ends = past || !!r.tried?.ends?.wall || (!!r.tried?.ends || hid()) && now - r.since >= (r.stands ? NEAR.shot : NEAR.cut);
    const back = r.away !== null && now - r.away >= NEAR.away && now - r.since >= NEAR.cut;
    if (!ends && !old && !back) r.search = null;
    // (on the side it is on first; its own direction last: nearer, where there is no other)
    else if ((!r.search || ends && r.search.other) && now >= r.again) r.search = { left: [...sides(behind < 0 ? -1 : 1), ...r.stands ? [] : [here.azimuth]], best: null, other: !ends };
  }
  const q = r.search; if (!q) return r;
  for (let k = left() < NEAR.soon / 2 ? 3 : 1; k > 0 && q.left.length && !good(q.best); k--) {
    const a = q.left.shift()!, by = apart(a, from);
    if (r.stands && !q.other || (q.other ? r.away !== null ? apart(a, travel) < 1.4 : by > 1 && shown(a) : by > .3 || !q.left.length)) q.best = better(q.best, placeAt(way, size, a, travel, see, clock));
  }
  if (q.left.length && !good(q.best)) return r;
  if (q.best && (q.other ? q.best.lasts === Infinity : q.best.lasts > left() + .3)) return begun(q.best, r.n + 1);
  r.search = null; r.again = now + (q.other ? 3 : NEAR.again); r.over = !!faces && q.other;
  return r;
}
/** The way of a ride: what the page knows of its rider's (`future`: flat `[s, x, y, z]`), then straight on as it goes at the end of that. */
export function wayOf(p: readonly number[], rider: readonly number[], future: readonly number[]): Way {
  const at = [0, p[0], p[1], p[2]];
  for (let i = 0; i < future.length; i += 4) at.push(future[i], p[0] + future[i + 1] - rider[0], p[1] + future[i + 2] - rider[1], p[2] + future[i + 3] - rider[2]);
  const n = at.length, a = Math.max(0, n - 24), s = at[n - 4] - at[a], [t, ...end] = at.slice(n - 4);
  const v = s > 0 ? [1, 2, 3].map((k) => (at[n - 4 + k] - at[a + k]) / s) : [0, 0, 0];
  if (Math.hypot(v[0], v[2]) > .2) for (let k = t + .2; k <= NEAR.ahead + 1e-9; k += .2) at.push(k, end[0] + v[0] * (k - t), end[1] + v[1] * (k - t), end[2] + v[2] * (k - t));
  return { at, known: s > 0 ? t : NEAR.soon };
}
