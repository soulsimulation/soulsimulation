// #9942: rocks the world has strewn about, as real stone. The page lays them (a field of rocks is one thing to the world; it
// keeps no list of its stones, and nobody bumps into one), so each stays where it was, as large as it was, and turned as it
// was: only its shape and its material are others.
import * as THREE from 'three';
import { hash, stoneGeometry, stoneMaterial } from './stones.ts';

/** `rock`: beds of one outcrop share a number, and are of one stone. */
type Part = { box: THREE.Box3; turn: number; middle: THREE.Vector2; rock?: number };
/** The separate bodies in one shape, each with the way it lies and its box in that frame. */
export function bodiesOf(geometry: THREE.BufferGeometry): Part[] {
  const p = geometry.attributes.position, index = geometry.index, at = new Map<string, number>(), up: number[] = [], id = new Int32Array(p.count), root = (a: number): number => { while (up[a] !== a) a = up[a] = up[up[a]]; return a; };
  for (let i = 0; i < p.count; i++) { const k = `${Math.round(p.getX(i) * 2000)},${Math.round(p.getY(i) * 2000)},${Math.round(p.getZ(i) * 2000)}`; let v = at.get(k); if (v === undefined) { v = up.length; up.push(v); at.set(k, v); } id[i] = v; }
  const corner = (k: number) => id[index ? index.getX(k) : k];
  for (let k = 0, n = index ? index.count : p.count; k + 2 < n; k += 3) { const a = root(corner(k)); up[root(corner(k + 1))] = a; up[root(corner(k + 2))] = a; }
  const parts = new Map<number, number[]>(); for (let i = 0; i < p.count; i++) { const r = root(id[i]); let l = parts.get(r); if (!l) parts.set(r, l = []); l.push(i); }
  const v = new THREE.Vector3();
  return [...parts.values()].filter((l) => l.length > 3).map((l) => {
    let x = 0, z = 0; for (const i of l) { x += p.getX(i); z += p.getZ(i); } x /= l.length; z /= l.length;
    let xx = 0, zz = 0, xz = 0; for (const i of l) { const a = p.getX(i) - x, b = p.getZ(i) - z; xx += a * a; zz += b * b; xz += a * b; }
    const turn = 0.5 * Math.atan2(2 * xz, xx - zz), c = Math.cos(turn), s = Math.sin(turn), box = new THREE.Box3();
    for (const i of l) { const a = p.getX(i) - x, b = p.getZ(i) - z; box.expandByPoint(v.set(a * c + b * s, p.getY(i), b * c - a * s)); }
    return { box, turn, middle: new THREE.Vector2(x, z) };
  });
}
/** About the triangles a stone takes with so many chips, with worn edges and without. */
const facets = (chips: number, plain: boolean) => plain ? 38 + 4 * chips : 100 + 14 * chips;
/** A thick slab is a pile of beds, each a little smaller than the one under it or pushed aside. */
function beds(parts: readonly Part[]): Part[] {
  return parts.flatMap((part, k) => {
    const b = part.box, h = b.max.y - b.min.y, w = b.max.x - b.min.x, d = b.max.z - b.min.z, n = h < 0.62 * Math.min(w, d) ? Math.min(3, Math.round(h / Math.max(0.1, 0.11 * Math.max(w, d)))) : 1;
    if (n < 2) return [part];
    const cuts = Array.from({ length: n + 1 }, (_, i) => i === 0 ? 0 : i === n ? 1 : (i + 0.7 * (hash(k, i, 21) - 0.5)) / n);
    return Array.from({ length: n }, (_, i) => { // each bed reaches down into the one below, so that no light shows between them
      const in_ = (s: number) => i * 0.05 + 0.16 * hash(k, i, s) ** 2, box = new THREE.Box3(new THREE.Vector3(b.min.x + w * in_(22), b.min.y + h * Math.max(0, cuts[i] - 0.06), b.min.z + d * in_(23)), new THREE.Vector3(b.max.x - w * in_(24), b.min.y + h * cuts[i + 1], b.max.z - d * in_(25)));
      return { box, turn: part.turn + (hash(k, i, 26) - 0.5) * 0.5, middle: part.middle, rock: k };
    });
  });
}
/** The same bodies, broken from rock. `most`: triangles to spend; the larger a body, the finer. */
export function restone(geometry: THREE.BufferGeometry, palette: readonly THREE.Color[], most: number): THREE.BufferGeometry {
  // as wide at the ground as anywhere, and deeper than it was, so that it lies in the sand and not on it
  const parts = beds(bodiesOf(geometry).map((p) => { p.box.min.y -= 0.45 * (p.box.max.y - p.box.min.y); return p; })), size = new THREE.Vector3(), long = parts.map((p) => { p.box.getSize(size); return Math.max(size.x, size.y, size.z); }), levels: number[] = long.map((l) => l > 0.8 ? 12 : l > 0.35 ? 8 : l > 0.15 ? 4 : 1);
  const plain = parts.length * facets(0, false) > most, cost = () => levels.reduce((n, l) => n + facets(l, plain), 0);
  while (cost() > most && levels.some((l) => l > 0)) { const top = Math.max(...levels); levels[levels.lastIndexOf(top)]--; }
  const pos: number[] = [], normal: number[] = [], own: number[] = [], kind: number[] = [], colour: number[] = [], mid = new THREE.Vector3(), scale = new THREE.Vector3(), n = new THREE.Vector3(), c = new THREE.Color(), from = new THREE.Vector3(), step = new THREE.Vector3();
  parts.forEach((part, k) => {
    part.box.getSize(size); part.box.getCenter(mid); const flat = size.y < 0.62 * Math.min(size.x, size.z), g = stoneGeometry(100 + k * 7 + parts.length, levels[k], flat, plain); g.computeBoundingBox();
    g.boundingBox!.getCenter(from); g.boundingBox!.getSize(scale); scale.set(size.x / scale.x, size.y / scale.y, size.z / scale.z);
    const co = Math.cos(part.turn), si = Math.sin(part.turn), p = g.attributes.position, q = g.attributes.normal, rock = part.rock ?? k + 50, r = hash(rock, 3, 5), t = 0.8 * hash(rock, 3, 6) + 0.2 * hash(k, 3, 7), even = Math.min(0.16, Math.cbrt(size.x * size.y * size.z)); // its skin is as fine on a boulder as on a stone
    if (palette.length) c.copy(palette[Math.min(palette.length - 1, Math.floor(r ** 1.4 * palette.length))]).multiplyScalar(0.85 + 0.45 * t); else c.setRGB(0.2, 0.16, 0.13);
    for (let i = 0; i < p.count; i++) {
      step.fromBufferAttribute(p, i).sub(from).multiply(scale); n.fromBufferAttribute(q, i).divide(scale).normalize();
      pos.push(part.middle.x + (step.x + mid.x) * co - (step.z + mid.z) * si, step.y + mid.y, part.middle.y + (step.x + mid.x) * si + (step.z + mid.z) * co);
      normal.push(n.x * co - n.z * si, n.y, n.x * si + n.z * co); own.push(step.x / even, step.y / even, step.z / even); kind.push(r, t); colour.push(c.r, c.g, c.b);
    }
    g.dispose();
  });
  const out = new THREE.BufferGeometry(), set = (name: string, of: number[], by: number) => out.setAttribute(name, new THREE.Float32BufferAttribute(of, by));
  set('position', pos, 3); set('normal', normal, 3); set('stoneOwn', own, 3); set('stoneKind', kind, 2); set('color', colour, 3);
  out.computeBoundingBox(); out.computeBoundingSphere(); return out;
}

type Swapped = { mesh: THREE.Mesh; geometry: THREE.BufferGeometry; material: THREE.Material | THREE.Material[] };
/** Gives strewn rocks their stone, and takes it back. Works on what a mesh wears, so pools and single fields are alike. */
export class Strewn {
  private swapped: Swapped[] = [];
  private shapes = new Map<THREE.BufferGeometry, THREE.BufferGeometry>();
  private readonly stone = stoneMaterial(0);
  private readonly unseen = new THREE.MeshBasicMaterial({ visible: false });
  private made = '';
  constructor() { this.stone.vertexColors = true; this.stone.name = 'look ground strewn'; this.unseen.name = 'look ground left out'; }
  private wear(mesh: THREE.Mesh, geometry: THREE.BufferGeometry, material: THREE.Material) { this.swapped.push({ mesh, geometry: mesh.geometry, material: mesh.material }); mesh.geometry = geometry; mesh.material = material; }
  /** `key`: another one starts afresh. `rocks`: to be stone; `leave`: drawings of what the ground now makes by itself. */
  dress(rocks: readonly THREE.Mesh[], leave: readonly THREE.Mesh[], colours: readonly string[], key = '') {
    if (this.made !== `${key}|${colours}`) { this.undress(); this.made = `${key}|${colours}`; }
    this.swapped = this.swapped.filter((s) => s.mesh.parent && (s.mesh.material === this.stone || s.mesh.material === this.unseen));
    const palette = colours.map((c) => new THREE.Color(c));
    for (const mesh of rocks) {
      if (mesh.material === this.stone) continue;
      const g = mesh.geometry, count = (mesh as THREE.InstancedMesh).isInstancedMesh ? (mesh as THREE.InstancedMesh).count : 1, was = (g.index ? g.index.count : g.attributes.position.count) / 3;
      let now = this.shapes.get(g); if (!now) this.shapes.set(g, now = restone(g, palette, Math.max(was, Math.min(6000, 60000 / Math.max(1, count)))));
      this.wear(mesh, now, this.stone);
    }
    for (const mesh of leave) if (mesh.material !== this.unseen) this.wear(mesh, mesh.geometry, this.unseen);
  }
  /** A pool made meanwhile from a dressed field wears the stone too: `scene` finds those. */
  undress(scene?: THREE.Object3D) {
    const back = new Map(this.swapped.map((s) => [`${s.mesh.geometry.uuid}`, s]));
    for (const { mesh, geometry, material } of this.swapped) if (mesh.material === this.stone || mesh.material === this.unseen) { mesh.geometry = geometry; mesh.material = material; }
    scene?.traverse((o) => { const m = o as THREE.Mesh; if (m.isMesh && (m.material === this.stone || m.material === this.unseen)) { const s = back.get(m.geometry.uuid); if (s) { m.geometry = s.geometry; m.material = s.material; } } });
    this.swapped = []; for (const g of this.shapes.values()) g.dispose(); this.shapes.clear();
  }
  dispose(scene?: THREE.Object3D) { this.undress(scene); this.stone.dispose(); this.unseen.dispose(); }
}
