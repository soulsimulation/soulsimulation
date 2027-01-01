// #11303: a backpack is off while its body lies on its back: it stands upright on the ground beside them, where they got in and get up, within
// an arm's reach of who sits on the edge there; the near hand sets it down and takes it up again. The pack is part of the look only (the world knows of none), so where it stands is a listed stand-in
// (docs/architecture/people.md#stand-ins). It hangs on a bone of its own (apps/web/src/humanoid/compose.ts), so it costs no draw.
import * as THREE from 'three';

export const PACK_BONE = 'Pack', STRAPS_BONE = 'PackStraps';
/** What the bone carries: the middle of the pack's sides and its bottom, how tall it is, where its front is, and the chest's bind pose, all in the bind pose's own frame. */
export type PackRest = { at: [number, number, number]; tall: number; front: number; bind: number[] };
/** Where it stands, m: BESIDE where they sit down on the edge, towards their head, for their legs come in over the other side (of a place climbed into past the
 *  holds, and BEFORE them, where one stands); beside something low PAST_STAND past where they stand, or OUT to one side of who lay down on the spot. Of who was found lying in something raised, with nobody having seen from
 *  which side they got in: past the foot of it (FEET_OFF, SIDE_OFF), until they get up. How long it takes off and on, s, and how long after somebody begins to get up it goes back
 *  (from something raised, from the ground), s: they sit on the edge by then. The way, as parts of it: until OFF back off them to ARM (m), from ROUND to ACROSS
 *  round them, from DOWN on also down; lifted by LIFT, m. The hand goes with it from the first (there in TOUCH_OFF s), as far down as it reaches (until LET_GO), and on the way up until it goes round behind them (ROUND_HAND), takes TOUCH s to get there and LETS to let go, and its palm is PALM over the pack's top. */
const BESIDE = 0.48, BEFORE = 0.32, BESIDE_LOW = -0.2, PAST_STAND = 0.5, OUT = 0.62, FEET_OFF = 1.3, SIDE_OFF = 0.55, TAKES = 0.8, TAKES_ON = 0.75, ON_AFTER = 0.7, ON_AFTER_GROUND = 0.85, OFF = 0.25, ROUND = 0.1, ACROSS = 0.75, DOWN = 0.25, ARM = 0.5, LIFT = 0.1, ROUND_HAND = 0.6, LET_GO = 0.8, TOUCH = 0.3, TOUCH_OFF = 0.4, LETS = 0.6, PALM = 0.06;
/** How far off it is (0 on the back, 1 on the ground), and when that was; `up`: since when they no longer lie, s; `hand`: how far the near hand is on it. */
export type PackOff = { k: number; t: number; lies: boolean; spot?: Spot; up?: number; hand?: number };
/** Who lies at x, z with their feet towards `feet`; `y`: the ground they came from; `at`: where the pack stands, m along them towards the feet and to their side (as `besideThem`), as they got in, or (`seen`) as their place has it. */
type Spot = { x: number; y: number; z: number; feet: number; raised: boolean; at?: readonly [number, number]; seen?: readonly [number, number] };
/** Where the pack stands of a body that lies at `p` with its feet towards `feet` and got in from `by`: over the edge of something raised, from the top hold
 *  of what it climbed (`high`), or onto something `low`: past where they stand up, for the world moves them there while they still lie. */
export function besideThem(p: readonly number[], feet: number, by: readonly number[], how?: 'high' | 'low'): readonly [number, number] {
  const x = by[0] - p[0], z = by[2] - p[2], c = Math.cos(feet), s = Math.sin(feet), side = z * c - x * s;
  return packBeside(x * c + z * s, side + (how === 'high' ? BEFORE * Math.sign(side) : 0), how);
}
/** The same, of where one stands beside them: `along` them towards the feet and to their `side`, m. */
export function packBeside(along: number, side: number, how?: 'high' | 'low'): readonly [number, number] {
  return [along + (how === 'low' ? BESIDE_LOW : BESIDE * (how && along > 0 ? 1 : -1)), side + (how === 'low' ? PAST_STAND * Math.sign(side) : 0)];
}

type Worn = { a: THREE.Vector3; one: THREE.Vector3; qa: THREE.Quaternion; k: number };
const smooth = (k: number) => { const u = Math.min(1, Math.max(0, k)); return u * u * (3 - 2 * u); };
const worn = new THREE.Matrix4(), stood = new THREE.Matrix4(), bind = new THREE.Matrix4(), inv = new THREE.Matrix4(), a = new THREE.Vector3(), b = new THREE.Vector3(), c = new THREE.Vector3(), qa = new THREE.Quaternion(), qb = new THREE.Quaternion(), s = new THREE.Vector3(), one = new THREE.Vector3(), UP = new THREE.Vector3(0, 1, 0);

const bones = new WeakMap<THREE.Object3D, THREE.Object3D | null>();
/** The bone of a drawn body's pack, looked for once; null for one without. */
export function packOf(root: THREE.Object3D): THREE.Object3D | null {
  let p = bones.get(root); if (p === undefined) { p = root.getObjectByName(PACK_BONE) ?? null; bones.set(root, p = p?.userData.rest ? p : null); }
  return p;
}

/** How far off it is at `t` (s), from how far it was: `lies`: where they lie on their back now, `since` for so long; null: they got up that long ago,
 *  over `out` (as `besideThem` has it), and `climbs`: are still on their way down by holds, with no hand free for it.
 *  Of one just seen, or after a jump in time, it is where it belongs. */
export function packOff(was: PackOff | undefined, t: number, lies: Spot | null, since: number, climbs = false, out?: readonly [number, number]): PackOff {
  const dt = was ? t - was.t : -1, seen = dt >= 0 && dt <= 0.5;
  let spot = lies ? { ...lies } : was?.spot;
  if (lies && !lies.at) spot!.at = was?.lies && was.spot?.at || lies.seen || (lies.raised ? undefined : [BESIDE_LOW, OUT]);
  if (!lies && out && spot && !spot.at) spot = { ...spot, at: out }; // (found lying: now it is seen on which side they get up)
  const up = lies ? undefined : was?.lies ? t - Math.min(since, Math.max(0, t - was.t)) : was?.up; // since when they no longer lie: whatever they do next (walk off, turn) does not begin it anew
  const after = up === undefined ? since : t - up, wait = spot?.raised ? ON_AFTER : ON_AFTER_GROUND, to = lies ? 1 : was && was.k > 0 && (after < wait || climbs) ? was.k : 0;
  if (!seen) return { k: lies ? smooth(since / TAKES) >= 1 ? 1 : since / TAKES : 0, t, lies: !!lies, spot };
  const k = was!.k + Math.min(Math.abs(to - was!.k), dt / (lies ? TAKES : TAKES_ON)) * Math.sign(to - was!.k), holds = !climbs && (lies ? k > 0 && k < LET_GO : k > ROUND_HAND && after > wait - TOUCH) ? 1 : 0, hand = was!.hand ?? 0;
  return { k, t, lies: !!lies, spot, up, hand: hand + Math.min(Math.abs(holds - hand), dt / (holds ? lies ? TOUCH_OFF : TOUCH : LETS)) * Math.sign(holds - hand) };
}

/** The shorter way round by `way`, or the other one where the shorter goes right past `not`, PAST from both its ends: over
 *  what they lie in (with their back to it, it ends there either way). All from where it begins, radians. */
const PAST = 0.5;
function roundBy(way: number, not?: number): number {
  const short = Math.atan2(Math.sin(way), Math.cos(way)), to = not === undefined ? 0 : Math.atan2(Math.sin(not), Math.cos(not));
  return to * short > 0 && Math.abs(to) > PAST && Math.abs(to) < Math.abs(short) - PAST ? short - 2 * Math.PI * Math.sign(short) : short;
}

/** `qa` turned towards `qb` by `u`, round the side it began with: whoever walks off with the pack on its way passes the heading right against it, and the
 *  shorter side is then the other one from one picture to the next. */
type Turn = { was: THREE.Quaternion; side: number };
function turned(keep: { turn?: Turn }, u: number): void {
  const w = keep.turn ??= { was: qa.clone(), side: qa.dot(qb) < 0 ? -1 : 1 }; if (qa.dot(w.was) < 0) qa.set(-qa.x, -qa.y, -qa.z, -qa.w); w.was.copy(qa);
  const dot = Math.min(1, Math.max(-1, qa.dot(qb) * w.side)), half = Math.acos(dot), sin = Math.sin(half); if (sin < 1e-4) { if (u >= 1) qa.copy(qb); return; }
  const f = Math.sin((1 - u) * half) / sin, g = Math.sin(u * half) / sin * w.side; qa.set(qa.x * f + qb.x * g, qa.y * f + qb.y * g, qa.z * f + qb.z * g, qa.w * f + qb.w * g).normalize();
}

/** Puts the pack where it is, `k` of the way from the back to the ground beside where they lie (`spot`: the middle of them, world m, and the way
 *  their feet point, world yaw). `ground`: its height at a point. Every matrix over the pack is up to date before. */
export function placePack(pack: THREE.Object3D, { k, lies, spot }: PackOff, ground: (x: number, z: number, y: number) => number): void {
  limp(pack, spot ? k : 0);
  if (k <= 0 || !spot) { pack.userData.off = 0; pack.userData.way = pack.userData.worn = pack.userData.turn = undefined; pack.position.set(0, 0, 0); pack.quaternion.identity(); pack.scale.set(1, 1, 1); pack.updateMatrixWorld(true); return; }
  const rest = pack.userData.rest as PackRest, chest = pack.parent!; bind.fromArray(rest.bind);
  worn.copy(chest.matrixWorld).multiply(inv.copy(bind).invert()).decompose(a, qa, s); const size = s.y, { x: px, z: pz, feet } = spot, [off, side] = spot.at ?? [FEET_OFF, SIDE_OFF];
  // its straps away from them: the other way they would reach into what they lie in
  qb.setFromAxisAngle(UP, side < 0 ? Math.PI - feet : -feet);
  pack.userData.off = k;
  const x = px + Math.cos(feet) * off - Math.sin(feet) * side, z = pz + Math.sin(feet) * off + Math.cos(feet) * side;
  // the pack's own middle goes round who takes it off, however they turn: back off them, round them at arm's length and down
  // beside them; the way round it began with is kept
  // (taken off, it goes from where it was let go of, as they turn and lie back; put on, to where their back is now)
  a.set(...rest.at).applyMatrix4(worn); b.set(x, ground(x, z, spot.y), z); one.setFromMatrixPosition(chest.matrixWorld);
  if (lies) { const w = (pack.userData.worn ??= { a: a.clone(), one: one.clone(), qa: qa.clone(), k }) as Worn; a.copy(w.a); one.copy(w.one); qa.copy(w.qa); w.k = k; }
  // (given up before it stood there: from the way it was on, to where their back is by then)
  else { const w = pack.userData.worn as Worn | undefined; if (w && w.k < 1) { const u = 1 - smooth(k / w.k); a.lerpVectors(w.a, a, u); one.lerpVectors(w.one, one, u); qa.slerpQuaternions(w.qa, qa, u); } }
  const r0 = Math.hypot(a.x - one.x, a.z - one.z), r1 = Math.hypot(b.x - one.x, b.z - one.z), from = Math.atan2(a.z - one.z, a.x - one.x), way = Math.atan2(b.z - one.z, b.x - one.x) - from, last = pack.userData.way as number | undefined;
  const round = last === undefined ? roundBy(way, spot.at ? Math.atan2(pz - one.z, px - one.x) - from : undefined) : way + 2 * Math.PI * Math.round((last - way) / (2 * Math.PI)); pack.userData.way = k > ROUND && k < ACROSS ? round : undefined; // (chosen as it begins to go round: before, they may still turn)
  const r = r0 + (ARM - r0) * smooth(k / OFF) + (r1 - ARM) * smooth((k - ROUND) / (ACROSS - ROUND)), th = from + round * smooth((k - ROUND) / (ACROSS - ROUND));
  c.set(one.x + r * Math.cos(th), a.y + (b.y - a.y) * smooth((k - DOWN) / (1 - DOWN)) + LIFT * Math.sin(Math.PI * k), one.z + r * Math.sin(th));
  if (k >= 1) pack.userData.turn = undefined; // (they lay down and turned over since)
  turned(pack.userData as { turn?: Turn }, smooth((k - ROUND) / (1 - ROUND))); stood.compose(one.set(0, 0, 0), qa, s.setScalar(size)); one.set(...rest.at).applyMatrix4(stood); stood.setPosition(c.sub(one));
  stood.multiply(bind); inv.copy(chest.matrixWorld).invert().multiply(stood).decompose(pack.position, pack.quaternion, pack.scale); pack.updateMatrixWorld(true);
}

/** With nobody's shoulders in them the straps lie down against its front, at LIMP of how far they stood out: `k` as in `placePack`. */
const LIMP = 0.15;
function limp(pack: THREE.Object3D, k: number): void {
  const straps = pack.children.find((o) => o.name === STRAPS_BONE); if (!straps) return;
  const { bind: b, front } = pack.userData.rest as PackRest, z = 1 - (1 - LIMP) * smooth(k);
  // (in the bind pose's frame, where the front looks along z)
  straps.matrix.fromArray(b).invert(); inv.makeScale(1, 1, z).setPosition(0, 0, front * (1 - z)); straps.matrix.multiply(inv).multiply(bind.fromArray(b));
}

/** Where a hand has the pack by its top, where it is now, world m. */
export function packTop(pack: THREE.Object3D, out: THREE.Vector3): THREE.Vector3 {
  const rest = pack.userData.rest as PackRest; return out.set(rest.at[0], rest.at[1] + rest.tall, rest.at[2]).applyMatrix4(worn.copy(pack.matrixWorld).multiply(inv.fromArray(rest.bind).invert())).addScaledVector(UP, PALM);
}

/** After a body was moved with what it lies in: a pack that is off goes by `whole`, the move of the whole thing (null: it stays), as `before` (its world matrix then) has it. */
export function packStays(pack: THREE.Object3D, before: THREE.Matrix4, whole: THREE.Matrix4 | null): void {
  const u = smooth(pack.userData.off as number); if (whole) stood.copy(whole).multiply(before); else stood.copy(before);
  stood.decompose(b, qb, s); pack.matrixWorld.decompose(a, qa, one); stood.compose(a.lerp(b, u), qa.slerp(qb, u), s);
  inv.copy(pack.parent!.matrixWorld).invert().multiply(stood).decompose(pack.position, pack.quaternion, pack.scale); pack.updateMatrixWorld(true);
}
