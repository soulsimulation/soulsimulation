// Where a thing is in the world, and whether it stands in something solid: worked out from the page's own node records
// (apps/web/src/v2-engine/source/source.ts `NodeRec`), as the public stream gives them. Nothing of the engine's walking is
// asked: a wall is a box of the record (`solids`), a body a round of a given radius.

const UNIT = 2 ** 30;
/** `p` turned by the record's quaternion `[w, x, y, z]`. */
export function turn([w, x, y, z], [px, py, pz]) {
  const n = w * w + x * x + y * y + z * z || 1, s = 2 / n;
  const tx = y * pz - z * py, ty = z * px - x * pz, tz = x * py - y * px;
  return [px + s * (w * tx + y * tz - z * ty), py + s * (w * ty + z * tx - x * tz), pz + s * (w * tz + x * ty - y * tx)];
}
/** `p` µm in the frame of node `frame` → µm in the world, or null when a frame on the way is not known. */
export function inWorld(nodes, frame, p) {
  let at = p;
  for (let id = frame, k = 0; id !== null; k++) {
    const n = nodes.get(id);
    if (!n || k > 32) return null;
    const q = turn(n.rot, at);
    at = [q[0] + n.pos[0], q[1] + n.pos[1], q[2] + n.pos[2]];
    id = n.parent;
  }
  return at;
}

const CELL = 1000; // mm
/** Every box of every node (mm in the world), by the square metres it covers; `skip(id)`: whose are left out. */
export function boxesOf(nodes, skip = () => false) {
  const cells = new Map(), all = [];
  for (const n of nodes.values()) {
    if (!n.solids?.length || skip(n.id)) continue;
    for (const [cx, cz, hx, hz, yaw, y0, y1] of n.solids) {
      const at = inWorld(nodes, n.id, [cx * 1000, y0 * 1000, cz * 1000]), a = (yaw / 1000) * Math.PI / 180;
      // the box's own x axis in the world (a turn by `yaw` about the vertical takes +z towards +x)
      const ax = at && inWorld(nodes, n.id, [(cx + 1000 * Math.cos(a)) * 1000, y0 * 1000, (cz - 1000 * Math.sin(a)) * 1000]);
      if (!at || !ax) continue;
      const ux = (ax[0] - at[0]) / 1e6, uz = (ax[2] - at[2]) / 1e6, l = Math.hypot(ux, uz) || 1;
      const b = { id: n.id, kind: n.kind, name: n.placeName ?? null, x: at[0] / 1000, z: at[2] / 1000, ux: ux / l, uz: uz / l, hx, hz, y0: at[1] / 1000, y1: at[1] / 1000 + (y1 - y0) };
      const r = Math.hypot(hx, hz);
      all.push(b);
      for (let i = Math.floor((b.x - r) / CELL); i <= Math.floor((b.x + r) / CELL); i++) for (let k = Math.floor((b.z - r) / CELL); k <= Math.floor((b.z + r) / CELL); k++) {
        const key = `${i},${k}`; let c = cells.get(key); if (!c) cells.set(key, c = []); c.push(b);
      }
    }
  }
  return { all, near: (x, z) => cells.get(`${Math.floor(x / CELL)},${Math.floor(z / CELL)}`) ?? [] };
}

/** How far (mm) the point (x, z) is inside `b`'s outline: over 0 inside, below 0 that far outside. */
export function inside(b, x, z) {
  const dx = x - b.x, dz = z - b.z, u = Math.abs(dx * b.ux + dz * b.uz) - b.hx, v = Math.abs(-dx * b.uz + dz * b.ux) - b.hz;
  return u <= 0 && v <= 0 ? Math.min(-u, -v) : -Math.hypot(Math.max(u, 0), Math.max(v, 0));
}

/** The box a body's middle is deepest in between two places a moment apart (mm; the straight line between them is looked at
 *  every 10 mm), of those that stand between `low` and `high` mm over its feet; null when it is in none. */
export function hit(boxes, from, to, low, high) {
  const d = Math.hypot(to[0] - from[0], to[2] - from[2]), steps = Math.max(1, Math.ceil(d / 10));
  let worst = null;
  for (let s = 0; s <= steps; s++) {
    const f = s / steps, x = from[0] + (to[0] - from[0]) * f, y = from[1] + (to[1] - from[1]) * f, z = from[2] + (to[2] - from[2]) * f;
    for (const b of boxes.near(x, z)) {
      if (b.y1 <= y + low || b.y0 >= y + high) continue;
      const deep = inside(b, x, z);
      if (deep > 0 && deep > (worst?.deep ?? 0)) worst = { deep, box: b };
    }
  }
  return worst;
}

/** Whether (x, z) mm lies in `ring` ([x, z] mm). */
export function within(ring, x, z) {
  let odd = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [xi, zi] = ring[i], [xj, zj] = ring[j];
    if (zi > z !== zj > z && x < ((xj - xi) * (z - zi)) / (zj - zi) + xi) odd = !odd;
  }
  return odd;
}
