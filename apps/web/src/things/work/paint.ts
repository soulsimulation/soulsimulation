// The paintable faces of a panel (catalog `paintable`), in world metres.
import { type Vec3 } from '../../../../../packages/protocol/src/math.ts';
import type { Diagnostic } from '../actions/types.ts';
import type { Entity } from '../catalog/types.ts';
import { def, type PaintFace } from '../catalog/catalog.ts';
import { toWorld } from '../../people/carry/formation.ts';

// ---------------------------------------------------------------- face geometry

/** A vertical paintable face in world coordinates: bottom-left corner B, right U (horizontal), up V, outward normal N. */
export type Face = { face: PaintFace; B: Vec3; U: Vec3; V: Vec3; N: Vec3; width: number; height: number };
const sub3 = (a: Vec3, b: Vec3): Vec3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const mul3 = (a: Vec3, s: number): Vec3 => [a[0] * s, a[1] * s, a[2] * s];

export function faceOf(e: Entity, face: PaintFace): Face | Diagnostic {
  const [sx, sy, sz] = def(e.def).size;
  const o = toWorld(e.pose, [0, 0, 0]);
  const dir = (v: Vec3) => sub3(toWorld(e.pose, v), o);
  const N = dir([0, face === 'front' ? 1 : -1, 0]);
  if (Math.abs(N[1]) > 0.2)
    return { code: 'paint.face-not-vertical', message: `the ${face} face of ${e.id} faces ${N[1] > 0 ? 'up' : 'down'}; only upright faces (walls, standing panels) are painted so far`, subjects: [e.id] };
  const ax = dir([1, 0, 0]), az = dir([0, 0, 1]);
  const [up, upLen, side, sideLen] = Math.abs(ax[1]) >= Math.abs(az[1]) ? [ax, sx, az, sz] : [az, sz, ax, sx];
  const V = up[1] >= 0 ? up : mul3(up, -1);
  // right-hand for someone facing the face (looking along −N): (−N) × V
  const f = mul3(N, -1);
  const right: Vec3 = [f[1] * V[2] - f[2] * V[1], f[2] * V[0] - f[0] * V[2], f[0] * V[1] - f[1] * V[0]];
  const U = right[0] * side[0] + right[1] * side[1] + right[2] * side[2] >= 0 ? side : mul3(side, -1);
  const C = toWorld(e.pose, [0, face === 'front' ? sy : 0, 0]);
  const B = sub3(sub3(C, mul3(V, upLen / 2)), mul3(U, sideLen / 2));
  return { face, B, U, V, N, width: sideLen, height: upLen };
}
