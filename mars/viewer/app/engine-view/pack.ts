// #11303: a backpack is off while its body lies on its back: it stands upright on the ground at their feet, and is on their back again
// once they are up. The pack is part of the look only (the world knows of none), so where it stands is a listed stand-in
// (docs/architecture/camera-and-page.md). It hangs on a bone of its own (apps/web/src/humanoid/compose.ts), so it costs no draw.
import * as THREE from 'three';

export const PACK_BONE = 'Pack';
/** What the bone carries: the middle of the pack's sides and its bottom, and the chest's bind pose, both in the bind pose's own frame. */
export type PackRest = { at: [number, number, number]; bind: number[] };
/** Where it stands: this far from the middle of who lies in something raised, or on the ground, towards their feet and to their one side (past the
 *  end of what a cloth hangs by), m. How long it takes off and on, s, and how long after somebody begins to get up it goes back, s: they turn until then. The way, as parts of it:
 *  until OFF back off them to ARM (m), from ROUND to ACROSS round them and out, then down; lifted by LIFT, m. */
const FEET_OFF = 1.3, SIDE_OFF = 0.55, FEET_OFF_GROUND = 1.2, TAKES = 1.1, TAKES_ON = 1.4, ON_AFTER = 0.85, OFF = 0.25, ROUND = 0.12, ACROSS = 0.7, ARM = 0.5, LIFT = 0.15;
/** How far off it is (0 on the back, 1 on the ground), and when that was. */
export type PackOff = { k: number; t: number; lies: boolean; spot?: Spot };
/** `y`: the ground they came from; `by`: where they got in from, which side of them (1 or -1). */
type Spot = { x: number; y: number; z: number; feet: number; raised: boolean; by?: 1 | -1 };
/** Which side of a body that lies at `p` with its feet towards `feet` the point `from` is on. */
export const sideFrom = (p: readonly number[], feet: number, from: readonly number[]): 1 | -1 => (from[2] - p[2]) * Math.cos(feet) - (from[0] - p[0]) * Math.sin(feet) < 0 ? -1 : 1;

const smooth = (k: number) => { const u = Math.min(1, Math.max(0, k)); return u * u * (3 - 2 * u); };
const worn = new THREE.Matrix4(), stood = new THREE.Matrix4(), bind = new THREE.Matrix4(), inv = new THREE.Matrix4(), a = new THREE.Vector3(), b = new THREE.Vector3(), c = new THREE.Vector3(), qa = new THREE.Quaternion(), qb = new THREE.Quaternion(), s = new THREE.Vector3(), one = new THREE.Vector3(), UP = new THREE.Vector3(0, 1, 0);

const bones = new WeakMap<THREE.Object3D, THREE.Object3D | null>();
/** The bone of a drawn body's pack, looked for once; null for one without. */
export function packOf(root: THREE.Object3D): THREE.Object3D | null {
  let p = bones.get(root); if (p === undefined) { p = root.getObjectByName(PACK_BONE) ?? null; bones.set(root, p = p?.userData.rest ? p : null); }
  return p;
}

/** How far off it is at `t` (s), from how far it was: `lies`: where they lie on their back now, `since` for so long; null: they got up that long ago,
 *  and `climbs`: are still on their way down by holds, with no hand free for it.
 *  Of one just seen, or after a jump in time, it is where it belongs. */
export function packOff(was: PackOff | undefined, t: number, lies: Spot | null, since: number, climbs = false): PackOff {
  const spot = lies ? { ...lies, by: lies.by ?? (was?.lies ? was.spot?.by : undefined) } : was?.spot;
  const to = lies ? 1 : was && was.k > 0 && (since < ON_AFTER || climbs) ? was.k : 0, dt = was ? t - was.t : -1;
  if (dt < 0 || dt > 0.5) return { k: lies ? smooth(since / TAKES) >= 1 ? 1 : since / TAKES : 0, t, lies: !!lies, spot };
  return { k: was!.k + Math.min(Math.abs(to - was!.k), dt / (lies ? TAKES : TAKES_ON)) * Math.sign(to - was!.k), t, lies: !!lies, spot };
}

/** The shorter way round by `way`, or the other one where the shorter goes right past `not`, PAST from both its ends: over
 *  what they lie in (with their back to it, it ends there either way). All from where it begins, radians. */
const PAST = 0.5;
function roundBy(way: number, not?: number): number {
  const short = Math.atan2(Math.sin(way), Math.cos(way)), to = not === undefined ? 0 : Math.atan2(Math.sin(not), Math.cos(not));
  return to * short > 0 && Math.abs(to) > PAST && Math.abs(to) < Math.abs(short) - PAST ? short - 2 * Math.PI * Math.sign(short) : short;
}

/** Puts the pack where it is, `k` of the way from the back to the ground beside where they lie (`spot`: the middle of them, world m, and the way
 *  their feet point, world yaw). `ground`: its height at a point. Every matrix over the pack is up to date before. */
export function placePack(pack: THREE.Object3D, { k, lies, spot }: PackOff, ground: (x: number, z: number, y: number) => number): void {
  if (k <= 0 || !spot) { pack.userData.off = 0; pack.userData.way = pack.userData.worn = undefined; pack.position.set(0, 0, 0); pack.quaternion.identity(); pack.scale.set(1, 1, 1); pack.updateMatrixWorld(true); return; }
  const rest = pack.userData.rest as PackRest, chest = pack.parent!; bind.fromArray(rest.bind);
  worn.copy(chest.matrixWorld).multiply(inv.copy(bind).invert()).decompose(a, qa, s); const size = s.y, { x: px, z: pz, feet } = spot, off = spot.raised ? FEET_OFF : FEET_OFF_GROUND, side = spot.raised ? SIDE_OFF * (spot.by ?? 1) : 0;
  // its straps to the side: towards them or away they would reach into what they lie in, or into what it hangs by
  qb.setFromAxisAngle(UP, -feet);
  pack.userData.off = k;
  const x = px + Math.cos(feet) * off - Math.sin(feet) * side, z = pz + Math.sin(feet) * off + Math.cos(feet) * side;
  // the pack's own middle goes round who takes it off, however they turn: back off them, round them at arm's length and out, over the edge of
  // what they lie in, and then down; the way round it began with is kept
  // (taken off, it goes from where it was let go of, as they turn and lie back; put on, to where their back is now)
  a.set(...rest.at).applyMatrix4(worn); b.set(x, ground(x, z, spot.y), z); one.setFromMatrixPosition(chest.matrixWorld);
  if (lies) { const w = (pack.userData.worn ??= { a: a.clone(), one: one.clone(), qa: qa.clone() }) as { a: THREE.Vector3; one: THREE.Vector3; qa: THREE.Quaternion }; a.copy(w.a); one.copy(w.one); qa.copy(w.qa); }
  const r0 = Math.hypot(a.x - one.x, a.z - one.z), r1 = Math.hypot(b.x - one.x, b.z - one.z), from = Math.atan2(a.z - one.z, a.x - one.x), way = Math.atan2(b.z - one.z, b.x - one.x) - from, last = pack.userData.way as number | undefined;
  const round = last === undefined ? roundBy(way, spot.by ? Math.atan2(pz - one.z, px - one.x) - from : undefined) : way + 2 * Math.PI * Math.round((last - way) / (2 * Math.PI)); pack.userData.way = k > ROUND && k < ACROSS ? round : undefined; // (chosen as it begins to go round: before, they may still turn)
  const r = r0 + (ARM - r0) * smooth(k / OFF) + (r1 - ARM) * smooth((k - ROUND) / (ACROSS - ROUND)), th = from + round * smooth((k - ROUND) / (ACROSS - ROUND));
  c.set(one.x + r * Math.cos(th), a.y + (b.y - a.y) * smooth((k - ACROSS) / (1 - ACROSS)) + LIFT * Math.sin(Math.PI * k), one.z + r * Math.sin(th));
  qa.slerp(qb, smooth((k - ROUND) / (1 - ROUND))); stood.compose(one.set(0, 0, 0), qa, s.setScalar(size)); one.set(...rest.at).applyMatrix4(stood); stood.setPosition(c.sub(one));
  stood.multiply(bind); inv.copy(chest.matrixWorld).invert().multiply(stood).decompose(pack.position, pack.quaternion, pack.scale); pack.updateMatrixWorld(true);
}

/** After a body was moved with what it lies in: a pack that is off goes by `whole`, the move of the whole thing (null: it stays), as `before` (its world matrix then) has it. */
export function packStays(pack: THREE.Object3D, before: THREE.Matrix4, whole: THREE.Matrix4 | null): void {
  const u = smooth(pack.userData.off as number); if (whole) stood.copy(whole).multiply(before); else stood.copy(before);
  stood.decompose(b, qb, s); pack.matrixWorld.decompose(a, qa, one); stood.compose(a.lerp(b, u), qa.slerp(qb, u), s);
  inv.copy(pack.parent!.matrixWorld).invert().multiply(stood).decompose(pack.position, pack.quaternion, pack.scale); pack.updateMatrixWorld(true);
}
