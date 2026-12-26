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

function corners(obj: THREE.Object3D): THREE.Vector3[] {
  const out: THREE.Vector3[] = [];
  obj.updateWorldMatrix(true, true); inverse.copy(obj.matrixWorld).invert();
  obj.traverse((o) => {
    const mesh = o as THREE.Mesh, at = mesh.isMesh && o.name !== LID ? mesh.geometry.getAttribute('position') : null; if (!at) return;
    m.multiplyMatrices(inverse, o.matrixWorld);
    for (let i = 0; i < at.count; i++) out.push(v.fromBufferAttribute(at as THREE.BufferAttribute, i).applyMatrix4(m).clone());
  });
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
  const mesh = new THREE.Mesh(new THREE.ShapeGeometry(new THREE.Shape(rim)).rotateX(Math.PI / 2), lidMaterial);
  mesh.name = LID; mesh.position.y = hull.rim - STEP; mesh.scale.set(0.96, 1, 0.96);
  mesh.renderOrder = 1; // after everything solid, before the water (2)
  mesh.castShadow = mesh.receiveShadow = false; mesh.raycast = () => {}; mesh.userData.cameraTransparent = true;
  mesh.onBeforeRender = () => {}; // its own mesh: not one of a pool
  return mesh;
}

/** A drawn thing's hull, read once from its shape (again when its parts change), with its lid put on; null while it has no shape. */
export function floatOf(obj: THREE.Object3D): Hull | null {
  const ud = obj.userData as { hull?: { of: number; hull: Hull | null } }, of = obj.children.reduce((n, c) => n + (c.name === LID ? 0 : c.id), 0);
  if (ud.hull?.of === of) return ud.hull.hull;
  const points = corners(obj), hull = hullOf(points), old = obj.getObjectByName(LID) as THREE.Mesh | undefined;
  if (old) { old.removeFromParent(); old.geometry.dispose(); }
  if (hull && hull.sinks > 0) { const l = lid(points, hull); if (l) obj.add(l); }
  ud.hull = { of, hull };
  return hull;
}
