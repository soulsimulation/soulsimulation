// Which of a pane's two faces is outside (#9597). The middle of the body tells it at one point (./pane-glass.ts), but a large
// pane can bend so far round, or stand so askew, that one face looks away from that middle at one end and towards it at the
// other: it was drawn as two kinds of glass, with a line between them. So each face is asked as a whole. A pane is a slab: the
// two largest sheets of triangles with its number are its faces, and they look opposite ways. The answer is kept in the
// number itself, a quarter above it outside and a quarter below it inside; the strip round the rim, and any pane that is not
// such a slab, keep the plain number and are told corner by corner.
import * as THREE from 'three';

/** The faces that are told, by which mesh and by which middle: a shell that comes in parts has another one with each part. Of
 *  meshes that share a geometry the first one tells them, and none but that one asks again. */
const done = new WeakMap<THREE.BufferAttribute | THREE.InterleavedBufferAttribute, { mesh: WeakRef<THREE.Mesh>; to: THREE.Vector3 }>();
/** Metres that middle may move before the faces are asked again. */
const MOVED = 1;
/** Triangles, or corners, between two looks at the clock. */
const PORTION = 16_000;
/** Marks the faces, once for each geometry and middle, in portions: a shell can have half a million triangles. `middle`: the
 *  middle of the body its box stands in, in the world. */
export function* markPaneSides(mesh: THREE.Mesh, middle: THREE.Vector3): Generator<void, void, void> {
  const { index, attributes: { position, normal, _pane: pane } } = mesh.geometry;
  if (!index || !position || !normal || !pane || !position.array.length || !pane.array.length) return;
  const to = middle.clone().applyMatrix4(mesh.matrixWorld.clone().invert()), told = done.get(pane); if (told && (told.mesh.deref() !== mesh || told.to.distanceTo(to) < MOVED)) return;
  const n = position.count, sheet = new Uint32Array(n);
  for (let i = 0; i < n; i++) sheet[i] = i;
  const root = (i: number) => { while (sheet[i] !== i) i = sheet[i] = sheet[sheet[i]]; return i; };
  const at = index.array;
  for (let i = 0; i + 2 < index.count; i += 3) {
    if (i % (3 * PORTION) === 0) yield;
    const p = at[i], q = at[i + 1], r = at[i + 2]; if (sheet[p] === sheet[q] && sheet[q] === sheet[r]) continue;
    const a = root(p), b = root(q), c = root(r), least = Math.min(a, b, c); sheet[a] = sheet[b] = sheet[c] = sheet[p] = sheet[q] = sheet[r] = least;
  }
  // the sheets in turn, and for each: its area, which way it looks on the whole, and how much of it looks away from the middle
  let sheets = 0; const turn = new Uint32Array(n);
  yield;
  for (let i = 0; i < n; i++) { const r = sheet[i] = root(i); turn[i] = r === i ? sheets++ : turn[r]; }
  const area = new Float64Array(sheets), x = new Float64Array(sheets), y = new Float64Array(sheets), z = new Float64Array(sheets), away = new Float64Array(sheets);
  const P = position.array instanceof Float32Array && !(position as unknown as THREE.InterleavedBufferAttribute).isInterleavedBufferAttribute ? position.array : Float32Array.from({ length: n * 3 }, (_, i) => position.getComponent(Math.floor(i / 3), i % 3));
  for (let i = 0; i + 2 < index.count; i += 3) {
    if (i % (3 * PORTION) === 0) yield;
    const a = at[i] * 3, b = at[i + 1] * 3, c = at[i + 2] * 3, s = turn[at[i]];
    const ax = P[a], ay = P[a + 1], az = P[a + 2], ux = P[b] - ax, uy = P[b + 1] - ay, uz = P[b + 2] - az, vx = P[c] - ax, vy = P[c + 1] - ay, vz = P[c + 2] - az;
    const nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx, fx = ax - to.x, fy = ay - to.y, fz = az - to.z;
    area[s] += Math.sqrt(nx * nx + ny * ny + nz * nz); x[s] += nx; y[s] += ny; z[s] += nz; away[s] += (nx * fx + ny * fy + nz * fz) / (Math.sqrt(fx * fx + fy * fy + fz * fz) || 1);
  }
  yield;
  const panes = new Map<number, [number, number]>(); // its largest sheet and the next
  for (let i = 0; i < n; i++) {
    if (sheet[i] !== i) continue;
    const number = Math.floor(pane.getY(i) + 0.5), s = turn[i], two = panes.get(number);
    if (!two) panes.set(number, [s, -1]);
    else if (area[s] > area[two[0]]) { two[1] = two[0]; two[0] = s; } else if (two[1] < 0 || area[s] > area[two[1]]) two[1] = s;
  }
  const side = new Float32Array(sheets);
  for (const [a, b] of panes.values()) {
    if (b < 0 || area[b] < 0.5 * area[a] || x[a] * x[b] + y[a] * y[b] + z[a] * z[b] > -0.5 * Math.hypot(x[a], y[a], z[a]) * Math.hypot(x[b], y[b], z[b])) continue;
    side[a] = away[a] > away[b] ? 0.25 : -0.25; side[b] = -side[a];
  }
  yield;
  for (let i = 0; i < n; i++) if (side[turn[i]]) pane.setY(i, Math.floor(pane.getY(i) + 0.5) + side[turn[i]]);
  pane.needsUpdate = true; done.set(pane, { mesh: new WeakRef(mesh), to });
}
