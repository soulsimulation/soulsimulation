// How deep a floating thing lies, read from its own shape: a third of its hull is under water, less what its shape already
// has below its origin (the world's place for it is on the water's level). A listed stand-in: the world has no draught.
// And a lid over the hull, written to the depth alone, so that the water's surface is not seen inside it.
import * as THREE from 'three';

export type Hull = { /** Its lowest point and its rim, in the thing's own frame (m). */ bottom: number; rim: number; /** How far it goes down. */ sinks: number };
/** The part of a hull under water. */
const UNDER = 1 / 3;
const STEP = 0.02, v = new THREE.Vector3(), m = new THREE.Matrix4(), inverse = new THREE.Matrix4();
const LID = 'hull-lid';
const lidMaterial = new THREE.MeshBasicMaterial({ colorWrite: false, depthWrite: true, transparent: true, side: THREE.DoubleSide });

function corners(meshes: readonly THREE.Mesh[], obj: THREE.Object3D): THREE.Vector3[] {
  const out: THREE.Vector3[] = [];
  obj.updateWorldMatrix(true, true); inverse.copy(obj.matrixWorld).invert();
  for (const o of meshes) {
    const at = o.geometry.getAttribute('position') as THREE.BufferAttribute; m.multiplyMatrices(inverse, o.matrixWorld);
    for (let i = 0; i < at.count; i++) out.push(v.fromBufferAttribute(at, i).applyMatrix4(m).clone());
  }
  return out;
}

/** A shape's hull goes from its lowest point up to where it is longest: over that stand masts and cabins. Null without a shape. */
export function hullOf(points: readonly THREE.Vector3[]): Hull | null {
  const rows = new Map<number, [number, number, number, number]>(); let bottom = Infinity;
  for (const p of points) {
    bottom = Math.min(bottom, p.y); const k = Math.round(p.y / STEP), r = rows.get(k);
    if (!r) rows.set(k, [p.x, p.x, p.z, p.z]); else { r[0] = Math.min(r[0], p.x); r[1] = Math.max(r[1], p.x); r[2] = Math.min(r[2], p.z); r[3] = Math.max(r[3], p.z); }
  }
  if (!rows.size) return null;
  const long = (r: readonly number[]) => Math.max(r[1] - r[0], r[3] - r[2]), most = Math.max(...[...rows.values()].map(long));
  const rim = Math.max(...[...rows].filter(([, r]) => long(r) >= most * 0.97).map(([k]) => k)) * STEP;
  return { bottom, rim, sinks: Math.max(0, (rim - bottom) * UNDER + bottom) };
}

/** The corners of the hull alone: of the pieces whose faces hang together, the one that reaches the lowest (of equals the
 *  longest), and with it those that stand up from as low and touch it: a floor and its walls. Never the other hull of two,
 *  nor a rudder or a post (a quarter of its length or less). A rail, an oar, a mast or a bench is a piece of its own and keeps no water out. */
function hullPiece(meshes: readonly THREE.Mesh[], points: readonly THREE.Vector3[]): THREE.Vector3[] {
  const parent = points.map((_, i) => i), at = new Map<string, number>(); let from = 0;
  const root = (i: number) => { while (parent[i] !== i) i = parent[i] = parent[parent[i]]; return i; }, join = (a: number, b: number) => { parent[root(a)] = root(b); };
  points.forEach((p, i) => { const k = `${Math.round(p.x * 1000)},${Math.round(p.y * 1000)},${Math.round(p.z * 1000)}`, had = at.get(k); if (had === undefined) at.set(k, i); else join(i, had); });
  for (const { geometry: g } of meshes) {
    const n = g.getAttribute('position').count, count = g.index?.count ?? n, corner = (i: number) => from + (g.index ? g.index.getX(i) : i);
    for (let i = 0; i + 2 < count; i += 3) { join(corner(i), corner(i + 1)); join(corner(i), corner(i + 2)); }
    from += n;
  }
  const pieces = new Map<number, THREE.Vector3[]>(); points.forEach((p, i) => { const k = root(i), l = pieces.get(k); if (l) l.push(p); else pieces.set(k, [p]); });
  const all = [...pieces.values()].map((l) => { const box = new THREE.Box3().setFromPoints(l), { min, max } = box; return { l, box, long: Math.max(max.x - min.x, max.z - min.z) }; }).sort((a, b) => b.long - a.long), deepest = Math.min(...all.map((p) => p.box.min.y));
  const hull = all.splice(all.findIndex((p) => p.box.min.y < deepest + 0.01), 1), rest = all.filter(({ long, box: { min, max } }) => long > hull[0].long / 4 && min.y - deepest < 0.01 + (max.y - deepest) / 4);
  for (const { box } of hull) for (let i = rest.length; i--;) if (box.clone().expandByScalar(0.01).intersectsBox(rest[i].box)) hull.push(...rest.splice(i, 1)); // grows while it is walked
  return hull.flatMap((h) => h.l);
}

/** The outline round `points` seen from above (monotone chain). */
function outline(points: readonly THREE.Vector3[]): THREE.Vector2[] {
  const p = points.map((q) => new THREE.Vector2(q.x, q.z)).sort((a, b) => a.x - b.x || a.y - b.y), half = (list: THREE.Vector2[]) => {
    const h: THREE.Vector2[] = [];
    for (const q of list) { while (h.length > 1 && (h.at(-1)!.x - h.at(-2)!.x) * (q.y - h.at(-2)!.y) - (h.at(-1)!.y - h.at(-2)!.y) * (q.x - h.at(-2)!.x) <= 0) h.pop(); h.push(q); }
    return h.slice(0, -1);
  };
  return [...half(p), ...half([...p].reverse())];
}

function lid(points: readonly THREE.Vector3[], hull: Hull): THREE.Mesh | null {
  const rim = outline(points.filter((p) => Math.abs(p.y - hull.rim) < STEP * 2)); if (rim.length < 3) return null;
  const mid = rim.reduce((a, q) => a.add(q), new THREE.Vector2()).divideScalar(rim.length); for (const q of rim) q.sub(mid).multiplyScalar(0.96).add(mid);
  return lidOf(new THREE.ShapeGeometry(new THREE.Shape(rim)).rotateX(Math.PI / 2), hull.rim - STEP);
}
function lidOf(geometry: THREE.BufferGeometry, y: number): THREE.Mesh {
  const mesh = new THREE.Mesh(geometry, lidMaterial);
  mesh.name = LID; mesh.position.y = y;
  mesh.renderOrder = 1; // after everything solid, before the water (2)
  mesh.castShadow = mesh.receiveShadow = false; mesh.raycast = () => {}; mesh.userData.cameraTransparent = true;
  mesh.onBeforeRender = () => {}; // its own mesh: not one of a pool
  return mesh;
}

type Read = { key: string; hull: Hull | null; lid: THREE.Mesh | null };
/** What was read, by the first geometry of the shape: equal things that share their geometry are read once and share the lid's. */
const read = new WeakMap<THREE.BufferGeometry, Read>();

/** The same parts in the same places. */
function keyOf(meshes: readonly THREE.Mesh[], obj: THREE.Object3D): string {
  obj.updateWorldMatrix(true, true); inverse.copy(obj.matrixWorld).invert();
  return meshes.map((o) => `${o.geometry.uuid}:${m.multiplyMatrices(inverse, o.matrixWorld).elements.map((n) => Math.round(n * 1000)).join()}`).join('|');
}

/** A drawn thing's hull, read once from its shape (again when its parts change), with its lid put on; null while it has no shape. */
export function floatOf(obj: THREE.Object3D): Hull | null {
  const ud = obj.userData as { hull?: { of: number; hull: Hull | null } }; let of = 0; for (const c of obj.children) if (c.name !== LID) of += c.id;
  if (ud.hull?.of === of) return ud.hull.hull;
  const meshes: THREE.Mesh[] = []; obj.traverse((o) => { if ((o as THREE.Mesh).isMesh && o.name !== LID && (o as THREE.Mesh).geometry.getAttribute('position')) meshes.push(o as THREE.Mesh); });
  obj.getObjectByName(LID)?.removeFromParent();
  let hull: Hull | null = null;
  if (meshes.length) {
    const first = meshes[0].geometry, key = keyOf(meshes, obj); let had = read.get(first);
    if (had?.key !== key) { const points = hullPiece(meshes, corners(meshes, obj)), h = hullOf(points); had = { key, hull: h, lid: h && h.sinks > 0 ? lid(points, h) : null }; read.set(first, had); }
    hull = had.hull;
    if (had.lid) obj.add(lidOf(had.lid.geometry, had.lid.position.y));
  }
  ud.hull = { of, hull };
  return hull;
}

/** How far a boat whose exact place is given (an own kind's, by its record) is let go to the water: `k` 0 it is held as given, 1 it is
 *  afloat, at the height `y` where it last was at the water. It comes and goes over `OVER` s, so that a boat put down or lifted is not
 *  seen to jump; one first seen is at once what it is. */
export type LetGo = { on: number; k: number; y: number };
export function letGo(by: Map<string, LetGo>, id: string, atWater: boolean, y: number, dt: number): LetGo {
  let g = by.get(id); if (!g) by.set(id, g = { on: atWater ? 1 : 0, k: 0, y }); if (atWater) g.y = y;
  g.on = Math.max(0, Math.min(1, g.on + (atWater ? dt : -dt) / OVER)); g.k = g.on * g.on * (3 - 2 * g.on); return g;
}
const OVER = 1.2;
