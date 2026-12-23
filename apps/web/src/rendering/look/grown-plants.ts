/** Plants grown by the page in place of the shapes a kind is published with (#9941).
 *
 *  Give a kind its growth in the world's look record (worlds.ts):
 *    plants: { kinds: [{ of: 'fern', part: 'kit:paint:0*', variants: 8, lean: 3, stray: 0.05, size: 0.15, rules: [
 *      { from: { kind: 'sweep' }, as: 'stem', ribs: 6 }, { from: { kind: 'sphere', r: [0.5, 9] }, as: 'crown' } ] }] }
 *  `of` names the kind, `part` the parts of its drawing that are replaced, a rule says which published shape grows as which
 *  form (growth/plan.ts), and the values it adds are that form's own (growth/forms.ts has them all, with their defaults).
 *
 *  What does not change: where a thing stands, how large it is and what it is; picking, camera and cover rays, which still
 *  meet the published shapes (they stay in the scene, with no copies); and the world's own physical shape.
 *
 *  A kind is grown as `variants` different plants, a few forms a frame, and drawn once all are ready; a placed plant is one
 *  of them by its id, with a lean, a turn of size and a shade of its own, the same for every viewer. All of a kind is one
 *  draw (BatchedMesh); crown and stems pick their level by how far the flat faces stray from the curve, in pixels. */
import * as THREE from 'three';
import type { EntityInstancer } from '../../EntityInstancer.ts';
import { pickLevel } from './detail-levels.ts';
import { lookMatches } from './groups/subjects.ts';
import { grow, plan, shapesOf, type GrownKind } from './growth/plan.ts';
import { dice } from './growth/sheet.ts';
import { GROWN, surfaceUniforms } from './plant-surface.ts';
import type { LookFrame, LookFrameContext } from './registry.ts';

type Pool = ReturnType<EntityInstancer['placed']> extends Iterable<infer P> ? P : never;
type Def = { name?: unknown; make?: { kind?: unknown; args?: unknown } };
/** The three levels: how fine, and how far each strays against the finest. */
const LEVELS = [1, 0.5, 0.25] as const, STRAYS = LEVELS.map((f) => 1 / (f * f));
const HYSTERESIS = 0.15;
type Grown = { error: number; levels: number[] };
type Placed = { ids: number[]; variant: number; spheres: THREE.Sphere[]; level: number[]; scale: number };

/** Draws nothing of a mesh, and leaves it to rays, bounds and whoever else reads the scene: its count is 0 for the length
 *  of each draw. A pass may run one hook of a pair without the other (inside-mirror.ts does), so the count is given back
 *  only where it was taken. (A material that is not visible will not do: the camera's sight lines pass through those.) */
function undrawn(mesh: THREE.InstancedMesh): () => void {
  let taken = -1;
  const hooks = ['onBeforeRender', 'onAfterRender', 'onBeforeShadow', 'onAfterShadow'] as const, had = hooks.map((k) => Object.getOwnPropertyDescriptor(mesh, k)), own = hooks.map((k) => mesh[k] as (...a: unknown[]) => void);
  const take = () => { if (taken < 0) { taken = mesh.count; mesh.count = 0; } }, give = () => { if (taken >= 0) { mesh.count = taken; taken = -1; } };
  hooks.forEach((k, i) => { mesh[k] = (i % 2 ? (...a: unknown[]) => { give(); own[i].apply(mesh, a); } : (...a: unknown[]) => { own[i].apply(mesh, a); take(); }) as never; });
  mesh.userData.undrawn = true;
  return () => { give(); delete mesh.userData.undrawn; hooks.forEach((k, i) => { if (had[i]) Object.defineProperty(mesh, k, had[i]); else delete (mesh as Partial<THREE.InstancedMesh>)[k]; }); };
}

/** One kind, from the moment its pool is seen. */
class Kind {
  readonly pool: Pool;
  readonly rule: GrownKind;
  private steps: Generator<void, THREE.BatchedMesh | null> | null;
  private grown: Grown[][] = [];
  mesh: THREE.BatchedMesh | null = null;
  private readonly placed = new Map<string, Placed>();
  private hidden = new Map<THREE.InstancedMesh, () => void>();
  constructor(pool: Pool, rule: GrownKind, material: THREE.Material) { this.pool = pool; this.rule = rule; this.steps = this.growAll(material); }

  private *growAll(material: THREE.Material): Generator<void, THREE.BatchedMesh | null> {
    const shapes = shapesOf((this.pool.def as Def).make?.args); if (!shapes) return null;
    const made: { groups: { error: number; geometries: THREE.BufferGeometry[] }[] }[] = [];
    let points = 0, corners = 0, count = 0;
    for (let v = 0; v < this.rule.variants; v++) {
      const groups = [];
      for (const group of plan(shapes, this.rule, v)) {
        const geometries: THREE.BufferGeometry[] = [];
        for (const fine of LEVELS) { const g = yield* grow(group, fine); geometries.push(g); points += g.attributes.position.count; corners += g.index!.count; count++; }
        groups.push({ error: group.error, geometries });
      }
      if (!groups.length) return null;
      made.push({ groups });
    }
    const mesh = new THREE.BatchedMesh(Math.max(16, this.pool.slots.size * 2), points, corners, material);
    mesh.name = 'grown forms'; mesh.castShadow = mesh.receiveShadow = true; mesh.frustumCulled = false;   // each plant is tested on its own
    mesh.userData.keepDetail = true; mesh.userData.cameraTransparent = true; mesh.raycast = () => {};
    for (const { groups } of made) {
      const row: Grown[] = [];
      for (const { error, geometries } of groups) { row.push({ error, levels: geometries.map((g) => { const id = mesh.addGeometry(g); g.dispose(); return id; }) }); yield; }
      this.grown.push(row);
    }
    return mesh;
  }
  /** Grows until `until` (ms). True when there is something new to draw. */
  step(until: number): boolean {
    if (!this.steps) return false;
    do { const n = this.steps.next(); if (n.done) { this.steps = null; this.mesh = n.value; return !!n.value; } } while (performance.now() < until);
    return false;
  }
  get growing() { return this.steps !== null; }

  /** The published parts: not drawn while this is. A pool that grew has new meshes. */
  cover() {
    if (!this.mesh) return;
    for (const m of this.pool.meshes) if (!this.hidden.has(m) && this.replaces(m)) this.hidden.set(m, undrawn(m));
    for (const m of this.hidden.keys()) if (!this.pool.meshes.includes(m)) this.hidden.delete(m);
  }
  private replaces(m: THREE.InstancedMesh) { return m.userData.shadowProxy === true || lookMatches([`instances:${this.rule.part}`], null, m); }

  /** Every placed plant where the pool has it. */
  place(instancer: EntityInstancer) {
    const { mesh, pool, rule } = this; if (!mesh) return;
    for (const [id, p] of this.placed) if (!pool.slots.has(id)) { for (const i of p.ids) mesh.deleteInstance(i); this.placed.delete(id); }
    const need = pool.slots.size * Math.max(...this.grown.map((g) => g.length)); if (need > mesh.maxInstanceCount) mesh.setInstanceCount(Math.ceil(need * 1.5));
    const at = new THREE.Matrix4(), own = new THREE.Matrix4(), turn = new THREE.Quaternion(), size = new THREE.Vector3(), axis = new THREE.Vector3(), shade = new THREE.Vector4();
    for (const id of pool.slots.keys()) {
      if (!instancer.matrixOf(pool.key, id, at)) continue;
      const d = dice(id); let p = this.placed.get(id);
      if (!p) {
        const variant = Math.min(rule.variants - 1, Math.floor(d.fork('variant')() * rule.variants)), row = this.grown[variant];
        p = { variant, ids: row.map((g) => mesh.addInstance(g.levels[2])), spheres: row.map(() => new THREE.Sphere()), level: row.map(() => 2), scale: 1 };
        this.placed.set(id, p);
        const light = d.between(0.86, 1.1), warm = d.between(-0.07, 0.07); shade.set(light * (1 + warm), light * (1 - Math.abs(warm) * 0.3), light * (1 - warm), 1);
        for (const i of p.ids) mesh.setColorAt(i, shade as unknown as THREE.Color);
      }
      const e = d.fork('stand'), to = e() * Math.PI * 2, scale = e.between(1 - rule.size * 0.5, 1);
      at.multiply(own.compose(new THREE.Vector3(), turn.setFromAxisAngle(axis.set(Math.cos(to), 0, Math.sin(to)), THREE.MathUtils.degToRad(rule.lean) * Math.sqrt(e())), size.setScalar(scale)));
      p.scale = at.getMaxScaleOnAxis();
      p.ids.forEach((i, k) => { mesh.setMatrixAt(i, at); mesh.setVisibleAt(i, p.scale > 1e-4); mesh.getBoundingSphereAt(this.grown[p.variant][k].levels[0], p.spheres[k])!.applyMatrix4(at); });
    }
    // where the plants stand, for whoever asks the geometry (what the glass mirrors)
    const all = (mesh.geometry.boundingSphere = new THREE.Sphere()); for (const p of this.placed.values()) for (const s of p.spheres) all.union(s);
  }
  /** Each group's level for this eye; `ppu`: pixels a metre fills one metre away. */
  levels(eye: THREE.Vector3, ppu: number, strayPx: number) {
    const { mesh } = this; if (!mesh) return;
    for (const p of this.placed.values()) this.grown[p.variant].forEach(({ error, levels }, k) => {
      const near = Math.max(0.2, p.spheres[k].center.distanceTo(eye) - p.spheres[k].radius), want = pickLevel(STRAYS.map((s) => (error * s * p.scale * ppu) / near), p.level[k], { edgePx: strayPx, hysteresis: HYSTERESIS });
      if (want !== p.level[k]) { p.level[k] = want; mesh.setGeometryIdAt(p.ids[k], levels[want]); }
    });
  }
  /** For the probe: plants and triangles by level. */
  get tally() {
    const plants = [0, 0, 0], triangles = [0, 0, 0], { mesh } = this;
    if (mesh) for (const p of this.placed.values()) p.ids.forEach((_, k) => { const l = p.level[k]; plants[l]++; triangles[l] += (mesh.getGeometryRangeAt(this.grown[p.variant][k].levels[l])?.count ?? 0) / 3; });
    return { kind: this.rule.of, placed: this.placed.size, groups: plants, triangles, stored: (mesh?.geometry.index?.count ?? 0) / 3, bytes: mesh ? Object.values(mesh.geometry.attributes).reduce((n, a) => n + (a as THREE.BufferAttribute).array.byteLength, mesh.geometry.index!.array.byteLength) : 0 };
  }
  dispose() {
    for (const undo of this.hidden.values()) undo(); this.hidden.clear();
    this.steps = null; this.mesh?.removeFromParent(); this.mesh?.dispose(); this.mesh = null;
  }
}

/** What growing may take of a frame, ms. A `?shot` page grows at once. */
const GROW_MS = 4;

export function grownPlants(): LookFrame {
  let kinds = new Map<string, Kind>(), seen = -1, wanted: readonly GrownKind[] | null = null, material: THREE.MeshStandardMaterial | null = null;
  const clear = () => { for (const k of kinds.values()) k.dispose(); kinds = new Map(); material?.dispose(); material = null; seen = -1; wanted = null; };
  const instancerIn = (scene: THREE.Scene) => scene.getObjectByName('entity-instances')?.userData.instancer as EntityInstancer | undefined;
  return {
    id: 'grown-plants', order: -20,
    start({ scene }) {
      (globalThis as { __grownPlants?: unknown }).__grownPlants = () => [...kinds.values()].map((k) => k.tally);   // probe
      return () => { clear(); const i = instancerIn(scene); if (i) i.revision++; };   // the kept sun shadow is drawn again
    },
    frame(ctx: LookFrameContext) {
      const { record: { plants }, scene, camera, renderer, light, shot } = ctx;
      if (ctx.changed && wanted !== plants.kinds) { clear(); wanted = plants.kinds; }
      if (!plants.kinds.length) return;
      const instancer = instancerIn(scene); if (!instancer) return;
      material ??= Object.assign(new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.55, metalness: 0 }), { name: 'grown', userData: { [GROWN]: true } });
      const moved = seen !== instancer.revision;
      if (moved) for (const pool of instancer.placed()) {
        const name = (pool.def as Def | null)?.name; if (kinds.has(pool.key) || typeof name !== 'string' || !pool.slots.size) continue;
        const rule = plants.kinds.find((k) => lookMatches([k.of], { name } as THREE.Material, null)); if (rule) kinds.set(pool.key, new Kind(pool, rule, material));
      }
      let fresh = false; const until = performance.now() + (shot ? Infinity : GROW_MS);
      for (const k of kinds.values()) { if (!k.growing) continue; if (k.step(until)) { instancer.group.add(k.mesh!); fresh = true; } if (performance.now() >= until) break; }
      const ppu = renderer.domElement.clientHeight / (2 * Math.tan((camera.fov * Math.PI) / 360)) * (camera.zoom || 1);
      for (const k of kinds.values()) { k.cover(); if (moved || fresh) k.place(instancer); k.levels(camera.position, ppu, plants.strayPx); }
      if (fresh) instancer.revision++;
      seen = instancer.revision;
      const u = surfaceUniforms;
      u.uPlantSun.value.subVectors(light.sun.position, light.sun.target.position).normalize();
      u.uPlant.value.set(plants.through, plants.relief, plants.wax, plants.dust); u.uPlantDust.value.set(plants.dustColour); u.uPlantDustHigh.value = plants.dustHigh;
    },
  };
}
