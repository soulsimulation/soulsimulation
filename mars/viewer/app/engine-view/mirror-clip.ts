// #10503: an animation made with one arm, for the other arm. The rigs have no left-handed copies of their animations, so a move
// the world recorded on the left hand was made by the empty right one. Mirrored across the body once per animation of a body
// model (the copy is kept with the animation, whoever plays it), track by track in closed form.
import * as THREE from 'three';

/** The bone on the other side (`WristL`, `WristR`); a bone in the middle is its own. */
const mateOf = (bone: string) => bone.endsWith('L') ? bone.slice(0, -1) + 'R' : bone.endsWith('R') ? bone.slice(0, -1) + 'L' : bone;
/** A turn seen in the mirror between left and right (the rigs' x). */
const mirrored = (q: THREE.Quaternion) => q.set(q.x, -q.y, -q.z, q.w);
const COPIES = new WeakMap<THREE.AnimationClip, THREE.AnimationClip>();
/** `clip` as the other arm makes it: every bone does what its mate did, the middle ones lean and turn the other way, and so does
 *  what the clip moves the whole body by (its `Root` and `Body` tracks). `rest` is the model as it was loaded, at rest. The
 *  timing is the same; a clip has no events of its own. */
export function mirrorClip(clip: THREE.AnimationClip, rest: THREE.Object3D): THREE.AnimationClip {
  const known = COPIES.get(clip); if (known) return known;
  const at = new Map<string, THREE.Object3D>(); rest.traverse((o) => { if (o.name && !at.has(o.name)) at.set(o.name, o); });
  // where a bone's turn at rest lies in the model, and what is left between the mirrored turn of its mate and its own
  const turn = (o: THREE.Object3D | null): THREE.Quaternion => !o || o === rest ? new THREE.Quaternion() : turn(o.parent).multiply(o.quaternion);
  const mate = (o: THREE.Object3D) => at.get(mateOf(o.name)) ?? o;
  const over = (o: THREE.Object3D | null) => !o || o === rest ? new THREE.Quaternion() : mirrored(turn(mate(o)).invert()).multiply(turn(o));
  const tracks = clip.tracks.flatMap((track) => {
    const dot = track.name.lastIndexOf('.'), from = track.name.slice(0, dot), kind = track.name.slice(dot + 1), o = at.get(mateOf(from)) ?? at.get(from);
    if (!o) return [];
    const out = track.clone(); out.name = `${o.name}.${kind}`;
    const own = over(o), parent = over(o.parent).invert(), q = new THREE.Quaternion(), p = new THREE.Vector3(), v = out.values;
    if (kind === 'quaternion') for (let i = 0; i < v.length; i += 4) mirrored(q.fromArray(v, i)).premultiply(parent).multiply(own).toArray(v, i);
    else if (kind === 'position') for (let i = 0; i < v.length; i += 3) { p.fromArray(v, i).setX(-p.x).applyQuaternion(parent).toArray(v, i); }
    return [out];
  });
  const copy = new THREE.AnimationClip(clip.name + MIRRORED, clip.duration, tracks, clip.blendMode); COPIES.set(clip, copy);
  return copy;
}
/** The mark of a mirrored copy in a clip's name. */
export const MIRRORED = ' (mirrored)';
