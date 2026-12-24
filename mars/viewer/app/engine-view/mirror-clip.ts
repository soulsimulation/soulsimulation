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
 *  what the clip moves the whole body by (its `Root` and `Body` tracks). Where the legs stand all through it as in `stand` (the
 *  idle, one foot before the other), they and the hips keep that stance, and it is mirrored from the bone that carries both arms
 *  upwards: else the feet slid into the mirrored stance and back. `rest` is the model as it was loaded, at rest. The timing is
 *  the same; a clip has no events of its own. */
export function mirrorClip(clip: THREE.AnimationClip, rest: THREE.Object3D, stand?: THREE.AnimationClip | null): THREE.AnimationClip {
  const known = COPIES.get(clip); if (known) return known;
  const at = new Map<string, THREE.Object3D>(); rest.traverse((o) => { if (o.name && !at.has(o.name)) at.set(o.name, o); });
  // where a bone's turn at rest lies in the model, and what is left between the mirrored turn of its mate and its own
  const turn = (o: THREE.Object3D | null): THREE.Quaternion => !o || o === rest ? new THREE.Quaternion() : turn(o.parent).multiply(o.quaternion);
  const mate = (o: THREE.Object3D) => at.get(mateOf(o.name)) ?? o;
  const over = (o: THREE.Object3D | null) => !o || o === rest ? new THREE.Quaternion() : mirrored(turn(mate(o)).invert()).multiply(turn(o));
  const trunk = stand ? carrier(rest) : undefined, above = new Set<string>(); trunk?.traverse((o) => { above.add(o.name); });
  const posed = trunk && sampled(clip, rest), stood = trunk && sampled(stand!, rest), low = [...at.values()].filter((o) => (o as THREE.Bone).isBone && !above.has(o.name));
  const upper = !!posed && [0, .2, .4, .6, .8, 1].every((k) => low.every((o) => place(posed(o, clip.duration * k)).distanceTo(place(stood!(o, 0))) < .08)); // (the knees give 0.04 m; a stance of its own is 0.4 m off)
  const tracks = clip.tracks.flatMap((track) => {
    const dot = track.name.lastIndexOf('.'), from = track.name.slice(0, dot), kind = track.name.slice(dot + 1), o = at.get(mateOf(from)) ?? at.get(from);
    if (!o) return [];
    if (upper && !above.has(from)) return [track];
    if (upper && from === trunk!.name) return kind === 'quaternion' ? [] : [track];
    const out = track.clone(); out.name = `${o.name}.${kind}`;
    const own = over(o), parent = over(o.parent).invert(), q = new THREE.Quaternion(), p = new THREE.Vector3(), v = out.values;
    if (kind === 'quaternion') for (let i = 0; i < v.length; i += 4) mirrored(q.fromArray(v, i)).premultiply(parent).multiply(own).toArray(v, i);
    else if (kind === 'position') for (let i = 0; i < v.length; i += 3) { p.fromArray(v, i).setX(-p.x).applyQuaternion(parent).toArray(v, i); }
    return [out];
  });
  if (upper) { // turned in the model as the mirror shows it, on a body below that is not mirrored
    const line: string[] = []; for (let o: THREE.Object3D | null = trunk!; o && o !== rest; o = o.parent) line.push(`${o.name}.quaternion`);
    const times = [...new Set(clip.tracks.filter((t) => line.includes(t.name)).flatMap((t) => [...t.times]))].sort((a, b) => a - b), own = over(trunk!);
    const turnAt = (o: THREE.Object3D, t: number) => { const q = new THREE.Quaternion(); posed!(o, t).decompose(new THREE.Vector3(), q, new THREE.Vector3()); return q; };
    tracks.push(new THREE.QuaternionKeyframeTrack(`${trunk!.name}.quaternion`, times, times.flatMap((t) => turnAt(trunk!.parent!, t).invert().multiply(mirrored(turnAt(trunk!, t))).multiply(own).toArray())));
  }
  const copy = new THREE.AnimationClip(clip.name + MIRRORED, clip.duration, tracks, clip.blendMode); COPIES.set(clip, copy);
  return copy;
}
/** The bone both arms hang from: the last one above the left hand that is above the right one too. */
function carrier(rest: THREE.Object3D): THREE.Object3D | undefined {
  const up = new Set<THREE.Object3D>(); for (let o = rest.getObjectByName('WristL') ?? null; o && o !== rest; o = o.parent) up.add(o);
  for (let o = rest.getObjectByName('WristR') ?? null; o && o !== rest; o = o.parent) if (up.has(o)) return o;
}
/** Where a bone is in the model `t` seconds into a clip. */
function sampled(clip: THREE.AnimationClip, rest: THREE.Object3D) {
  const read = new Map(clip.tracks.map((t) => [t.name, (t as unknown as { createInterpolant(): THREE.Interpolant }).createInterpolant()]));
  const local = (o: THREE.Object3D, t: number) => {
    const of = (kind: string, still: number[]) => [...(read.get(`${o.name}.${kind}`)?.evaluate(t) ?? still)] as number[];
    return new THREE.Matrix4().compose(new THREE.Vector3().fromArray(of('position', o.position.toArray())), new THREE.Quaternion().fromArray(of('quaternion', o.quaternion.toArray())).normalize(), new THREE.Vector3().fromArray(of('scale', o.scale.toArray())));
  };
  const at = (o: THREE.Object3D | null, t: number): THREE.Matrix4 => !o || o === rest ? new THREE.Matrix4() : at(o.parent, t).multiply(local(o, t));
  return at;
}
const place = (m: THREE.Matrix4) => new THREE.Vector3().setFromMatrixPosition(m);
/** The mark of a mirrored copy in a clip's name. */
export const MIRRORED = ' (mirrored)';
