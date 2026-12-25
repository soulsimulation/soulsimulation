// #8116: a body's clips begun anew on its clip reference, without letting go of the bones and taking them up again.
import * as THREE from 'three';

/** What three's mixer keeps of one bone's property (PropertyMixer, r187): [incoming | accu 0 | accu 1 | original | additive | …]. */
type Kept = { binding: { resolvedProperty?: unknown }; buffer: Float64Array; valueSize: number; _origIndex: number; _setIdentity(): void; cumulativeWeight: number; cumulativeWeightAdditive: number };
type Inner = { _actions: THREE.AnimationAction[]; _nActiveActions: number; _bindings: Kept[]; _nActiveBindings: number };
type Reference = readonly { o: THREE.Object3D; p: THREE.Vector3; q: THREE.Quaternion; s: THREE.Vector3 }[];
type Lent = { reference: Reference; of: { kept: Kept; from: THREE.Vector3 | THREE.Quaternion }[] };
const lent = new WeakMap<THREE.AnimationMixer, Lent>();

/** The bones' properties that `idle` and `walk` drive, each with its value in the reference; null: one is none of the reference's. */
function lentOf(mixer: THREE.AnimationMixer, m: Inner, reference: Reference): Lent | null {
  const had = lent.get(mixer);
  if (had && had.reference === reference && had.of.length === m._nActiveBindings && had.of.every((x, i) => x.kept === m._bindings[i])) return had;
  const from = new Map<unknown, THREE.Vector3 | THREE.Quaternion>();
  for (const s of reference) { from.set(s.o.position, s.p); from.set(s.o.quaternion, s.q); from.set(s.o.scale, s.s); }
  const of: Lent['of'] = [];
  for (let i = 0; i < m._nActiveBindings; i++) { const kept = m._bindings[i], value = from.get(kept.binding.resolvedProperty); if (!value) return null; of.push({ kept, from: value }); }
  const made = { reference, of }; lent.set(mixer, made); return made;
}

/** Leaves a body as this does, to the bit: `mixer.stopAllAction()`, every bone put on `reference`, `idle.play()`, `walk.play()`.
 *  Where these two run already, that lets go of each bone they drive (its value written back, its rotation worked out) only to
 *  take it up again at once (its value read into three places): here the reference is written to those places and the two clips
 *  are set to their start. Any other clip is stopped as before. Where the two do not run in front, it is done the long way. */
export function clipsAnew(mixer: THREE.AnimationMixer, idle: THREE.AnimationAction, walk: THREE.AnimationAction, reference: Reference): void {
  const m = mixer as unknown as Inner, running = !(globalThis as any).__old && m._nActiveActions >= 2 && m._actions[0] === idle && m._actions[1] === walk;
  if (running) for (let i = m._nActiveActions - 1; i >= 2; i--) m._actions[i].stop();
  const l = running ? lentOf(mixer, m, reference) : null;
  const C = ((globalThis as any).__anew ??= { short: 0, long: 0 }); if (l) C.short++; else C.long++;
  if (!l) mixer.stopAllAction();
  for (const s of reference) { s.o.position.copy(s.p); s.o.quaternion.copy(s.q); s.o.scale.copy(s.s); }
  if (!l) { idle.play(); walk.play(); return; }
  for (const { kept: k, from } of l.of) {
    const b = k.buffer, n = k.valueSize, orig = n * k._origIndex;
    from.toArray(b as unknown as number[], orig);
    for (let i = 0; i < n; i++) b[n + i] = b[2 * n + i] = b[orig + i];
    k._setIdentity(); k.cumulativeWeight = 0; k.cumulativeWeightAdditive = 0;
  }
  idle.reset(); walk.reset();
}
