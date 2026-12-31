/** Canonical held pictures: native identity/slot/local pose, declared resources and measured rig palms only. */
import * as THREE from 'three';
import type { HeldEntry, HeldSet } from './held-entry.ts';
import type { Hold } from './held-hold.ts';
/** Who says which slot is which hand: a catalogue body's hash-verified kind file (`kindHash`), or, for a body that
 *  wears none, the world itself (`kind`: the default body's exact pinned kind its node field 146 names, #5068). */
export type NativeHands = { body: string; kindHash?: string; kind?: string; resources: readonly (readonly [string, number, number?])[] };
const HASH = /^[a-f0-9]{64}$/, PINNED = /^[^\s:@]+:[^\s@]+@\S+$/;
const spoken = (b: NativeHands): boolean => b.kindHash !== undefined ? HASH.test(b.kindHash) : PINNED.test(b.kind ?? '');
/** `grip`, `pair`, `turn`: where hands hold it (held-hold.ts). `contacts`: its kind's other points that something touches, by name, m (a
 *  cup's `rim`). `current`: false once the page can draw it better (it came before its kind's look). */
export type HeldPicture = Hold & { object: THREE.Object3D; contacts?: Record<string, readonly [number, number, number]>; bounds?: {min: readonly [number,number,number]; max: readonly [number,number,number]}; current?(): boolean; dispose(): void };
export type HeldPictureFactory = (entry: HeldEntry, mode?:'probe') => HeldPicture | null;
export type HeldProjection = { entry: HeldEntry; hand: 'left' | 'right' };

/** Additive public body metadata is optional; malformed recorded fields never become a hand mapping. */
export function nativeHandsOf(value: unknown): NativeHands | undefined {
  if (!value || typeof value !== 'object') return undefined;
  const b = value as { nativeBody?: unknown; nativeKindHash?: unknown; nativeKind?: unknown; nativeResources?: unknown };
  const by = b.nativeKindHash !== undefined
    ? typeof b.nativeKindHash === 'string' && HASH.test(b.nativeKindHash) ? {kindHash: b.nativeKindHash} : null
    : typeof b.nativeKind === 'string' && PINNED.test(b.nativeKind) ? {kind: b.nativeKind} : null;
  if (typeof b.nativeBody !== 'string' || !b.nativeBody || !by
    || !Array.isArray(b.nativeResources) || b.nativeResources.some(r => !Array.isArray(r) || r.length < 2 || r.length > 3
      || typeof r[0] !== 'string' || !Number.isSafeInteger(r[1]) || r[2] !== undefined && (!Number.isSafeInteger(r[2]) || r[2] < 1))) return undefined;
  return {body:b.nativeBody,...by,resources:b.nativeResources};
}

/** Unknown metadata is not a default left hand: only the hands a kind file or the world names. Ambiguous
 *  slots/occupants are unsupported. */
export function heldProjections(set: HeldSet | undefined, body: NativeHands | undefined): HeldProjection[] {
  if (!set || !body || !spoken(body)) return [];
  const hands = body.resources.filter(r => r[1] === 2 && r[2] !== undefined);
  if (new Set(hands.map(r => r[0])).size !== hands.length || new Set(hands.map(r => r[2])).size !== hands.length) return [];
  const entries = set.entries.filter(e => e.parent === body.body && e.slot !== null && e.rot.some(n => n !== 0));
  return entries.flatMap(entry => {
    if (entries.filter(e => e.slot === entry.slot).length !== 1) return [];
    const resource = hands.find(r => r[2] === entry.slot)?.[0];
    const hand = resource === 'souls:hand-left' ? 'left' : resource === 'souls:hand-right' ? 'right' : null;
    return hand ? [{entry, hand}] : [];
  });
}

/** The one hand the world names for what the body holds, or undefined: nothing held, or more than one thing. */
export function soleHeldHand(set: HeldSet | undefined, body: NativeHands | undefined): 'left' | 'right' | undefined {
  const projections = heldProjections(set, body);
  return projections.length === 1 ? projections[0].hand : undefined;
}

/** A picture as the hand the world names holds it: a thing held on both sides by that hand's own side. */
export const inHand = (picture: HeldPicture, hand: 'left' | 'right'): HeldPicture => picture.pair ? { ...picture, grip: picture.pair[hand === 'left' ? 0 : 1] } : picture;

/** Actual visible mesh geometry, without shadow duplicates or decorative flame/steam/smoke branches. */
export function heldMeshBounds(object: THREE.Object3D): THREE.Box3 {
  object.updateMatrixWorld(true); const box = new THREE.Box3();
  object.traverse(child => {
    const mesh = child as THREE.Mesh; if (!mesh.isMesh || mesh.userData.shadowProxy || !mesh.geometry) return;
    for (let p: THREE.Object3D | null = mesh; p; p = p.parent) {
      if (!p.visible || ['flame','steam','smoke'].includes(String(p.userData.role))) return;
      if (p === object) break;
    }
    const materials = Array.isArray(mesh.material) ? mesh.material : [mesh.material];
    if (!materials.some(m => m.visible)) return;
    mesh.geometry.computeBoundingBox(); if (mesh.geometry.boundingBox) box.union(mesh.geometry.boundingBox.clone().applyMatrix4(mesh.matrixWorld));
  });
  return box;
}

/**
 * #9658: a thing as its hand holds it. The world puts a taken thing in the hand with no turn of its own, so its right side pointed
 * ahead, and one with its grip on that side (a handle) hung behind the hand, along the forearm. Such a thing is turned a quarter about
 * the vertical, its body to the holder's middle. By its shape alone (`heldBeside`). A listed stand-in: a turn the world gives is
 * kept. `share`: how much of it, 0 where the thing is taken or laid down, so that it does not turn there, and its grip is in the palm.
 * #11345: `lean`: how far the arm points off the way the body faces (radians about the vertical): the thing stands beside the arm, not
 * beside the way ahead, and its grip beside the palm (HELD_HANDLE, HELD_ROUND): with a handle in the middle of the palm the hand was
 * inside the cup. One held on both sides, or by its middle, is turned as held-hold.ts says, where it is taken too: so it stood before the
 * one who took it.
 */
export function asHeld(picture: HeldPicture, entry: HeldEntry, hand: 'left' | 'right', share = 1, lean = 0): HeldEntry {
  if (!entry.rot.slice(1).some(Boolean) && picture.turn !== undefined) return picture.turn ? { ...entry, rot: [Math.cos(picture.turn / 2), 0, Math.sin(picture.turn / 2), 0] } : entry;
  const side = hand === 'left' ? 1 : -1, k = heldBeside(picture, entry) * share, h = heldHandle(picture);
  if (!k) return entry;
  const half = (side * Math.PI / 4 + lean / 2) * k, c = Math.cos(lean), s = Math.sin(lean), [x, y, z] = entry.pos;
  const [out, back] = HELD_ROUND.map((mm, i) => (mm + (HELD_HANDLE[i] - mm) * h) * 1000 * k);
  return { ...entry, rot: [Math.cos(half), 0, Math.sin(half), 0], pos: [x + side * s * out - c * back, y, z + side * c * out + s * back] };
}
/** #11345: how far beside the palm, to the thing's own side, and how far back along the arm its grip is, mm (listed stand-ins: the world
 *  says which hand, not where in it): a handle at the closed fingers, a round thing held by its own side at the open palm. */
export const HELD_HANDLE = [45, -20];
const HELD_ROUND = [25, 0];
/** #11345: whether a thing that stands beside its hand is held by a handle, 0 to 1, by its shape: longer that way than across. */
export function heldHandle({ bounds: b }: HeldPicture): number {
  const wide = b ? b.max[0] - b.min[0] : 0;
  return b && wide ? Math.max(0, Math.min(1, ((wide - b.max[2] + b.min[2]) / wide - .05) / .1)) : 0;
}
/** How much of a quarter a thing is turned to stand beside its hand, by its shape, 0 to 1: all of it where it reaches nine times as far
 *  back from the grip as ahead, none up to three times, and none for one 0.3 m wide or more, which a wrist does not turn. */
export function heldBeside(picture: HeldPicture, entry: HeldEntry): number {
  const [, x, y, z] = entry.rot, b = picture.bounds, part = (n: number) => Math.max(0, Math.min(1, n));
  if (x || y || z || picture.turn !== undefined || !b) return 0;
  const back = picture.grip[0] - b.min[0], ahead = b.max[0] - picture.grip[0], wide = back + ahead;
  return part(((back - ahead) / wide - .5) / .3) * part((.3 - wide) / .03);
}

/** Rearward extent from the declared grip, in native body axes. Bounds come from the actual canonical mesh. */
export function heldGripBounds(picture: HeldPicture, entry: HeldEntry): THREE.Box3 | undefined {
  if (!picture.bounds) return undefined;
  const q = new THREE.Quaternion(entry.rot[1],entry.rot[2],entry.rot[3],entry.rot[0]).normalize();
  const grip = new THREE.Vector3(...picture.grip).applyQuaternion(q), box = new THREE.Box3();
  for (const x of [picture.bounds.min[0],picture.bounds.max[0]]) for (const y of [picture.bounds.min[1],picture.bounds.max[1]]) for (const z of [picture.bounds.min[2],picture.bounds.max[2]]) {
    box.expandByPoint(new THREE.Vector3(x,y,z).applyQuaternion(q).sub(grip).add(new THREE.Vector3(...entry.pos).multiplyScalar(1e-6)));
  }
  return box;
}
export const heldBackExtent = (picture: HeldPicture, entry: HeldEntry): number => Math.max(0,-(heldGripBounds(picture,entry)?.min.x ?? 0));

/** Native local orientation is relative to the body/slot frame, not a model's arbitrary wrist bone axes.
 * The canonical grip meets the drawn palm; native local position and quaternion are each applied once. */
export function placeHeld(picture: HeldPicture, entry: HeldEntry, palm: THREE.Vector3, bodyRotation: THREE.Quaternion, parent: THREE.Object3D): void {
  const q = new THREE.Quaternion(entry.rot[1], entry.rot[2], entry.rot[3], entry.rot[0]).normalize();
  q.premultiply(bodyRotation);
  const pos = new THREE.Vector3(...entry.pos).multiplyScalar(1e-6).applyQuaternion(bodyRotation).add(palm)
    .sub(new THREE.Vector3(...picture.grip).applyQuaternion(q));
  parent.updateWorldMatrix(true, false);
  picture.object.position.copy(parent.worldToLocal(pos));
  picture.object.quaternion.copy(parent.getWorldQuaternion(new THREE.Quaternion()).invert().multiply(q));
  picture.object.updateMatrixWorld(true);
}
