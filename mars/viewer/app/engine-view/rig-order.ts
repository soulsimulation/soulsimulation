import * as THREE from 'three';

export type RigViewer = { eye: THREE.Vector3; frustum: THREE.Frustum; followed?: string | null };
type Missing = { id: string; p: readonly number[] };
const _body = new THREE.Sphere(undefined, 1.3);

/** Which `n` of the bodies not built yet a frame builds (#8116). A crowd's bodies are built one a frame, and until then
 *  each stands as a plain figure: the one the viewer follows comes first, then those in view, nearest first, then the
 *  rest, nearest first. So nobody is left out for good: each frame takes `n` off the list. */
export function firstRigs(missing: readonly Missing[], viewer: RigViewer, n: number): ReadonlySet<string> {
  if (missing.length <= n) return new Set(missing.map((m) => m.id));
  const rank = (m: Missing) => {
    _body.center.set(m.p[0], m.p[1] + 0.9, m.p[2]);
    return { id: m.id, group: m.id === viewer.followed ? 0 : viewer.frustum.intersectsSphere(_body) ? 1 : 2, d: _body.center.distanceToSquared(viewer.eye) };
  };
  return new Set(missing.map(rank).sort((a, b) => a.group - b.group || a.d - b.d).slice(0, Math.max(0, n)).map((m) => m.id));
}
