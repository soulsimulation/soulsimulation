// A creator sees where a thing will stand before it stands there: a see-through box of its size, with a mark at its front,
// under the pointer while a place is chosen, at the asked place from the press on, and gone in the picture that shows the
// thing itself. A picture only, never a second truth: it is drawn beside the world's things, no edit is made or judged by
// it, and what the world refuses takes its box away. `PREVIEW_BOXES` says for whom.
import * as THREE from 'three';
import { KIND_BOUNDS } from '../v2-engine/source/kind-bounds.ts';
import { setPreviewed } from '../v2-engine/previewed.ts';
import { isPlace, isThing, type BuildNode } from '../v2-engine/creator-build.ts';
import { placedOf } from '../v2-engine/world-state.ts';

/** Whether every creator's page shows the boxes: off until they are approved. The address decides for one page (`?boxes=1`, `?boxes=0`). */
export const PREVIEW_BOXES = false;
export const previewBoxes = (search = typeof location === 'undefined' ? '' : location.search): boolean => {
  const said = new URLSearchParams(search).get('boxes');
  return said === null ? PREVIEW_BOXES : said === '1';
};

/** A box on what it stands on: the middle of its foot, its turn about the vertical, its width, height and depth, metres. */
export type Box = { at: [number, number, number]; yaw: number; size: [number, number, number] };
type Size = Box['size'];

const plain = (k: string) => k.split('@')[0]!;
const sizeOf = (mm: unknown): Size | null => Array.isArray(mm) && mm.length === 3 && mm.every((v) => typeof v === 'number' && v > 0) ? mm.map((v) => v / 1000) as Size : null;
/** How large a thing of `kind` is: as the page's build knows it, else as the world's own entry says; null: nobody says. */
export function kindSize(kind: string, entries: readonly unknown[] | null = null, bounds: Readonly<Record<string, number[]>> = KIND_BOUNDS): Size | null {
  const k = plain(kind), e = entries?.find((x) => (x as { kind?: unknown } | null)?.kind === k) as { geometry?: { bounds_mm?: unknown } } | undefined;
  return sizeOf(bounds[k]) ?? sizeOf(e?.geometry?.bounds_mm);
}

/** How large thing `n` itself is: its kind's size (`of`), larger or smaller as this one is. */
export function thingSize(n: BuildNode, of: (kind: string) => Size | null): Size | null {
  const s = of(n.kind), k = (n.scale ?? 1e6) / 1e6;
  return s && [s[0] * k, s[1] * k, s[2] * k];
}
/** Who draws many things of one look as copies of it (EntityInstancer.ts). */
export type Copies = { copyAt(mesh: THREE.Object3D, place: number): { id: string } | null };
/** The entities a ray's hit is on, the innermost first: the copy it met (a book, a mug), or what the object hit hangs in. */
export function drawnFor(hit: THREE.Intersection, copies?: Copies): string[] {
  const copy = hit.instanceId === undefined ? null : copies?.copyAt(hit.object, hit.instanceId), out = copy ? [copy.id] : [];
  for (let o: THREE.Object3D | null = hit.object; o; o = o.parent) if (typeof o.userData.entity === 'string') out.push(o.userData.entity);
  return out;
}
/** Whether thing `id` is in `room`: on its floor, or on something that is. */
export function within(nodes: ReadonlyMap<string, BuildNode>, id: string, room: string): boolean {
  let n = nodes.get(id);
  for (let deep = 0; n?.parent && deep < 32; deep++) { if (n.parent === room) return true; n = nodes.get(n.parent); }
  return false;
}

type Room = { room: string; floor: number; yaw: number; holds(x: number, z: number): boolean };
/** The room `eye` is in: the one with the nearest floor below it. Null outside every room. */
export function roomRound(nodes: ReadonlyMap<string, BuildNode>, eye: THREE.Vector3): Room | null {
  let best: Room | null = null;
  for (const n of nodes.values()) {
    if (!n.outline?.length || n.parent === null || isPlace(nodes, n)) continue;
    const f = placedOf(nodes, n.id), up = f ? eye.y - f.p[1] : -1;
    if (!f || up <= 0 || up > STOREY_M || (best && best.floor >= f.p[1])) continue;
    const c = Math.cos(f.yaw), s = Math.sin(f.yaw);
    const holds = (x: number, z: number) => { const dx = x - f.p[0], dz = z - f.p[2]; return inside(n.outline!, (dx * c - dz * s) * 1000, (dx * s + dz * c) * 1000); };
    if (holds(eye.x, eye.z)) best = { room: n.id, floor: f.p[1], yaw: f.yaw, holds };
  }
  return best;
}
/** Where a thing would stand in the room `eye` is in, looking along `along`; null: not in a room, or no floor of it there. */
export function floorUnder(nodes: ReadonlyMap<string, BuildNode>, eye: THREE.Vector3, along: THREE.Vector3): { at: THREE.Vector3; yaw: number; room: string } | null {
  const r = along.y < -1e-4 ? roomRound(nodes, eye) : null; if (!r) return null;
  const at = eye.clone().addScaledVector(along, (eye.y - r.floor) / -along.y);
  return r.holds(at.x, at.z) ? { at, yaw: r.yaw, room: r.room } : null;
}
/** The first thing in `room` whose box the ray meets: in a room a click means what stands in it, never the house round it. */
export function thingIn(nodes: ReadonlyMap<string, BuildNode>, room: string, ray: THREE.Ray, size: (kind: string) => Size | null): string | null {
  let best: string | null = null, near = Infinity;
  const up = new THREE.Vector3(0, 1, 0), box = new THREE.Box3(), own = new THREE.Ray(), hit = new THREE.Vector3();
  for (const n of nodes.values()) {
    if (!isThing(n) || !within(nodes, n.id, room)) continue;
    const at = placedOf(nodes, n.id), s = at && thingSize(n, size); if (!s) continue;
    const foot = new THREE.Vector3(...at.p);
    own.origin.copy(ray.origin).sub(foot).applyAxisAngle(up, -at.yaw); own.direction.copy(ray.direction).applyAxisAngle(up, -at.yaw);
    box.min.set(-s[0] / 2, 0, -s[2] / 2); box.max.set(s[0] / 2, s[1], s[2] / 2);
    const d = own.intersectBox(box, hit)?.distanceTo(own.origin) ?? Infinity;
    if (d < near) { near = d; best = n.id; }
  }
  return best;
}
/** Higher over a floor than this is not in its room. */
const STOREY_M = 5;
function inside(o: readonly (readonly number[])[], x: number, z: number): boolean {
  let is = false;
  for (let i = 0, j = o.length - 1; i < o.length; j = i++) {
    const [xi, zi] = o[i] as [number, number], [xj, zj] = o[j] as [number, number];
    if ((zi > z) !== (zj > z) && x < ((xj - xi) * (z - zi)) / (zj - zi) + xi) is = !is;
  }
  return is;
}

/** What of the page's layer is read here (WorldEntityLayer `drawn`): never written. */
export type DrawnThing = { obj: THREE.Object3D; t0: number; dur: number; removing?: boolean };
export type Ports = { scene(): THREE.Object3D | undefined; drawn(entity: string): DrawnThing | undefined; frame?(f: () => void): number; stop?(n: number): void; now?(): number;
  /** Has the browser make the programs for what is in `o`, so that the first box does not hold up a picture. */
  warm?(o: THREE.Object3D): void };

/** Aimed at, asked for, about to go, refused. */
const COLOUR = { aim: 0xe8f7ff, asked: 0x74dcff, going: 0xffb02e, refused: 0xff5b4a } as const;
type State = keyof typeof COLOUR;
/** How long a box takes to leave once its thing stands there, or once it is refused, ms. */
const LEAVES_MS = 160, REFUSED_MS = 650;
/** Answered, and still not drawn after this long: the box goes; the world's stream shows what is there. */
const WAITS_MS = 4000;
/** The least side drawn, m: a letter or a coin is still found. */
const LEAST = 0.12;

const VERT = `varying vec2 vUv; varying float vUp;
void main() { vUv = uv; vUp = position.y; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`;
// its edges are as wide on the screen near and far, and its sides fade upwards, so what stands behind stays readable
const FRAG = `uniform vec3 uColour; uniform float uAlpha; uniform float uLine; uniform float uFill;
varying vec2 vUv; varying float vUp;
void main() {
  vec2 e = min(vUv, 1.0 - vUv) / max(fwidth(vUv), vec2(1e-6));
  float line = 1.0 - smoothstep(uLine - 0.5, uLine + 0.5, min(e.x, e.y));
  gl_FragColor = vec4(uColour, uAlpha * max(line, uFill * mix(1.0, 0.3, vUp)));
  #include <colorspace_fragment>
}`;

/** One box: what is seen of it, and, faint, what is behind something (a slope, a wall, a table). */
class BoxPicture {
  readonly group = new THREE.Group();
  private readonly mats: { m: THREE.ShaderMaterial; share: number }[];
  private readonly body = new THREE.Group();
  private readonly front: THREE.Mesh;
  constructor(geometry: THREE.BufferGeometry, mark: THREE.BufferGeometry) {
    const mat = (behind: boolean, fill: number, line: number, share: number) => {
      const m = new THREE.ShaderMaterial({ uniforms: { uColour: { value: new THREE.Color() }, uAlpha: { value: 0 }, uLine: { value: line }, uFill: { value: fill } }, vertexShader: VERT, fragmentShader: FRAG,
        transparent: true, depthWrite: false, side: THREE.DoubleSide, toneMapped: false, ...(behind ? { depthFunc: THREE.GreaterDepth } : {}) });
      return { m, share };
    };
    const seen = mat(false, 0.2, 1.6, 1), hidden = mat(true, 0.12, 1, 0.3), arrow = mat(false, 1, 0, 0.9); arrow.m.depthTest = false; // seen through grass and through the box itself
    this.mats = [seen, hidden, arrow];
    const mesh = (g: THREE.BufferGeometry, m: THREE.Material, order: number) => { const o = new THREE.Mesh(g, m); o.renderOrder = order; o.castShadow = o.receiveShadow = false; o.raycast = () => {}; return o; };
    this.body.add(mesh(geometry, hidden.m, 990), mesh(geometry, seen.m, 991));
    this.front = mesh(mark, arrow.m, 991);
    this.group.add(this.body, this.front);
    this.group.visible = false;
  }
  put(b: Box): void {
    const [w, h, d] = b.size.map((v) => Math.max(v, LEAST)) as Size, tip = Math.min(1.2, Math.max(0.22, Math.max(w, d) * 0.16));
    this.group.position.set(...b.at); this.group.rotation.set(0, b.yaw, 0);
    this.body.scale.set(w, h, d);
    this.front.position.set(0, 0.04, d / 2 + tip * 0.35); this.front.scale.set(tip, 1, tip);
  }
  look(s: State, alpha: number): void {
    this.group.visible = alpha > 0.004;
    for (const { m, share } of this.mats) { (m.uniforms.uColour!.value as THREE.Color).set(COLOUR[s]); m.uniforms.uAlpha!.value = alpha * share; }
  }
  dispose(): void { for (const { m } of this.mats) m.dispose(); }
}

type Asked = { box: Box; how: 'stands' | 'goes'; entity: string | null; answeredAt: number | null; leaves: { at: number; for: number; state: State } | null };

/** Build's boxes: one that follows the pointer, and the one of the edit that is out. */
export class EditPreview {
  readonly group = new THREE.Group();
  private readonly aimed: BoxPicture;
  private readonly out: BoxPicture;
  private readonly shapes: THREE.BufferGeometry[];
  private asked: Asked | null = null;
  private raf = 0;
  private readonly p: Ports;
  constructor(ports: Ports) {
    this.p = ports;
    const box = new THREE.BoxGeometry(1, 1, 1).translate(0, 0.5, 0);
    // a flat arrow head that points to +z, the front of every kind
    const mark = new THREE.BufferGeometry();
    mark.setAttribute('position', new THREE.Float32BufferAttribute([-0.6, 0, 0, 0, 0, 0.25, 0, 0, 0.8, 0.6, 0, 0], 3));
    mark.setAttribute('uv', new THREE.Float32BufferAttribute(new Array(8).fill(0.5), 2)); mark.setIndex([0, 1, 2, 1, 3, 2]);
    this.shapes = [box, mark];
    this.aimed = new BoxPicture(box, mark); this.out = new BoxPicture(box, mark);
    this.group.name = 'edit-preview'; this.group.add(this.aimed.group, this.out.group);
    this.said(); ports.warm?.(this.group);
    const turn = () => { this.frame(); this.raf = this.next(turn); };
    this.raf = this.next(turn);
  }
  private next(f: () => void): number { return this.p.frame ? this.p.frame(f) : requestAnimationFrame(f); }
  private now(): number { return this.p.now ? this.p.now() : performance.now(); }

  /** The box under the pointer; null: none. */
  aim(b: Box | null): void { if (b) this.aimed.put(b); this.aimed.look('aim', b ? 0.85 : 0); this.said(); }

  /** An edit is on its way: `b` will stand there, or (`goes`) what stands there will go. From this moment on, in the next picture. */
  ask(b: Box, how: 'stands' | 'goes' = 'stands'): void {
    this.aim(null);
    this.asked = { box: b, how, entity: null, answeredAt: null, leaves: null };
    if (how === 'stands') setPreviewed(b.at);
    this.out.put(b); this.out.look(how === 'goes' ? 'going' : 'asked', 1); this.said();
  }
  /** The world took it: the box stays until the page draws `entity` as it was asked for. */
  took(entity: string | null): void { if (this.asked && !this.asked.leaves) { this.asked.entity = entity; this.asked.answeredAt = this.now(); } }
  /** The world refused it: the box turns red and goes; the panel says why. */
  refused(): void { if (this.asked) { this.asked.leaves = { at: this.now(), for: REFUSED_MS, state: 'refused' }; setPreviewed(null); this.said(); } }

  /** Whether the page draws what was asked, whole: at its place, at rest, its model there. */
  private done(a: Asked): boolean {
    if (a.answeredAt === null) return false;
    if (this.now() - a.answeredAt > WAITS_MS || !a.entity) return true;
    const d = this.p.drawn(a.entity);
    if (a.how === 'goes') return !d || !!d.removing;
    if (!d || d.removing || d.obj.userData.fills || this.now() < d.t0 + d.dur * 1000) return false;
    const [x, , z] = a.box.at, q = d.obj.position, off = d.obj.rotation.y - a.box.yaw;
    return Math.hypot(q.x - x, q.z - z) < 0.05 && Math.abs(Math.atan2(Math.sin(off), Math.cos(off))) < 0.02;
  }

  frame(): void {
    const s = this.p.scene();
    if (s && this.group.parent !== s) s.add(this.group); // the page may have made its scene anew
    const a = this.asked; if (!a) return;
    const now = this.now();
    if (!a.leaves && this.done(a)) { a.leaves = { at: now, for: LEAVES_MS, state: a.how === 'goes' ? 'going' : 'asked' }; this.said(); return; }
    if (!a.leaves) return;
    const k = (now - a.leaves.at) / a.leaves.for;
    this.out.look(a.leaves.state, k >= 1 ? 0 : 1 - k * k);
    if (k >= 1) { this.asked = null; setPreviewed(null); this.said(); }
  }
  /** What it shows now, for a check on the page. */
  private said(): void { const a = this.asked; this.group.userData.state = a ? (a.leaves ? (a.leaves.state === 'refused' ? 'refused' : 'leaving') : 'asked') : this.aimed.group.visible ? 'aim' : 'none'; }

  dispose(): void {
    if (this.p.stop) this.p.stop(this.raf); else cancelAnimationFrame(this.raf);
    this.group.removeFromParent(); this.aimed.dispose(); this.out.dispose(); for (const g of this.shapes) g.dispose();
    if (this.asked) setPreviewed(null);
    this.asked = null;
  }
}
