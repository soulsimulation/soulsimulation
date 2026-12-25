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
 *  A kind is grown as `variants` different plants, by a worker as soon as the world is read, so that it is ready when the
 *  arrival card goes; without a worker a few forms a frame. The published plants are drawn until all are ready. A placed plant is one of them by its id, with a lean, a turn of size and a shade of
 *  its own, the same for every viewer. All of a kind is one draw (BatchedMesh); crown and stems pick their level by how far
 *  the flat faces stray from the curve, in pixels, and shadows are cast by a coarse level whatever is drawn. */
import * as THREE from 'three';
import type { EntityInstancer } from '../../EntityInstancer.ts';
import { pickLevel } from './detail-levels.ts';
import { compileObject } from '../../gen-mesh/texture-budget.ts';
import { lookMatches } from './groups/subjects.ts';
import { arrivalOver } from '../../arrival-marks.ts';
import { BEHIND_MS, behindCard, frameShare, shotPage } from './behind-card.ts';
import { GrowAway } from './growth/away.ts';
import { balls, grow, measure, plan, shapesOf, unitOf, unpacked, type GrownKind, type Packed } from './growth/plan.ts';
import { dice } from './growth/sheet.ts';
import { GROWN, surfaceUniforms } from './plant-surface.ts';
import { lookProbe, type LookFrame, type LookFrameContext } from './registry.ts';

type Pool = ReturnType<EntityInstancer['placed']> extends Iterable<infer P> ? P : never;
type Def = { name?: unknown; make?: { kind?: unknown; args?: unknown } };
/** The levels: how fine, and how far each strays against the finest. The one that casts the shadows. */
const LEVELS = [0.8, 0.52, 0.34, 0.22, 0.13] as const, SHADOW = 3, COARSEST = LEVELS.length - 1, STRAYS = LEVELS.map((f) => 1 / (f * f));
const HYSTERESIS = 0.1;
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
  private steps: Generator<void, THREE.BatchedMesh | null> | null = null;
  private grown: Grown[][] = [];
  mesh: THREE.BatchedMesh | null = null;
  /** All levels of all its plants are there, and it is drawn. */
  ready = false;
  /** For the probe: ms it took to grow, and the longest it kept a frame. */
  took = 0; longest = 0;
  private unit = 1;
  private readonly placed = new Map<string, Placed>();
  private hidden = new Map<THREE.InstancedMesh, () => void>();
  /** Balls drawn round, and the published shape each had. */
  private rounded = new Map<THREE.InstancedMesh, THREE.BufferGeometry>();
  /** A worker grows it; it has: what is left is to take it over. */
  private away = false; came = false;
  constructor(pool: Pool, rule: GrownKind, material: THREE.Material, afar: GrowAway | null) {
    this.pool = pool; this.rule = rule; const { args } = (pool.def as Def).make ?? {};
    if (!afar || !shapesOf(args)) { this.steps = this.growAll(material); return; }
    const there = afar.there(args, rule, LEVELS); if (there) { this.came = true; this.steps = this.gather(there, material); return; }
    this.away = true; void afar.grow(args, rule, LEVELS).then((plants) => { this.away = false; if (!this.gone) { this.came = !!plants; this.steps = plants ? this.gather(plants, material) : this.growAll(material); } });
  }
  private gone = false;
  /** Takes over what a worker has grown, a geometry a step. */
  private *gather(plants: Packed[][], material: THREE.Material): Generator<void, THREE.BatchedMesh | null> {
    this.unit = unitOf(shapesOf((this.pool.def as Def).make?.args)!); let points = 0, corners = 0;
    for (const { parts, index } of plants.flatMap((p) => p.flatMap((g) => g.levels))) { points += parts.position.array.length / parts.position.size; corners += index.length; }
    const mesh = this.start(points, corners, material);
    for (const groups of plants) {
      const row: Grown[] = [];
      for (const { error, levels } of groups) { const ids: number[] = []; for (const l of levels) { const g = unpacked(l); ids.push(mesh.addGeometry(g)); g.dispose(); yield; } row.push({ error, levels: ids }); }
      this.grown.push(row);
    }
    return mesh;
  }

  private *growAll(material: THREE.Material): Generator<void, THREE.BatchedMesh | null> {
    const shapes = shapesOf((this.pool.def as Def).make?.args); if (!shapes) return null;
    this.unit = unitOf(shapes);
    const plants = []; let points = 0, corners = 0, mesh: THREE.BatchedMesh | null = null;
    for (let v = 0; v < this.rule.variants; v++) {
      const groups = [];
      for (const group of plan(shapes, this.rule, v)) {
        const rooms = []; for (const fine of LEVELS) { const room = yield* measure(group, fine); rooms.push(room); points += room.points; corners += room.corners; yield; }
        groups.push({ group, rooms });
      }
      if (!groups.length) return null;
      plants.push(groups);
    }
    for (const groups of plants) {
      const row: Grown[] = [];
      for (const { group, rooms } of groups) {
        const levels: number[] = [];
        for (const [n, fine] of LEVELS.entries()) {
          const g = unpacked(yield* grow(group, fine, this.unit, rooms[n])); yield;
          mesh ??= this.start(points, corners, material);
          levels.push(mesh.addGeometry(g)); g.dispose(); yield;
        }
        row.push({ error: group.error, levels });
      }
      this.grown.push(row);
    }
    return mesh;
  }
  private start(points: number, corners: number, material: THREE.Material) {
    const mesh = new THREE.BatchedMesh(Math.max(16, this.pool.slots.size * 2), points, corners, material);
    mesh.name = 'grown forms'; mesh.castShadow = mesh.receiveShadow = true; mesh.frustumCulled = false;   // each plant is tested on its own
    mesh.userData.keepDetail = true; mesh.userData.cameraTransparent = true; mesh.raycast = () => {};
    const as = (of: (p: Placed, k: number) => number) => { for (const p of this.placed.values()) p.ids.forEach((i, k) => mesh.setGeometryIdAt(i, this.grown[p.variant][k].levels[of(p, k)])); };
    const before = mesh.onBeforeShadow as (...a: unknown[]) => void;
    mesh.onBeforeShadow = ((...a: unknown[]) => { as(() => SHADOW); before.apply(mesh, a); }) as never; mesh.onAfterShadow = () => as((p, k) => p.level[k]);
    return (this.mesh = mesh);
  }
  /** Grows until `until` (ms). True when there is something new to draw. */
  step(until: number): boolean {
    if (!this.steps) return false;
    const from = performance.now(); let done = false;
    do { const n = this.steps.next(); if (n.done) { this.steps = null; done = this.ready = !!n.value; break; } } while (performance.now() < until);
    const ms = performance.now() - from; this.took += ms; this.longest = Math.max(this.longest, ms);
    return done;
  }
  get growing() { return this.away || this.steps !== null; }

  /** The published parts: not drawn while this is (it waits for its shader). A pool that grew has new meshes. */
  cover() {
    if (!this.ready || !this.mesh?.visible) return;
    for (const m of this.pool.meshes) if (!this.hidden.has(m) && this.replaces(m)) this.hidden.set(m, undrawn(m));
    const { round } = this.rule, shapes = round && this.pool.meshes.some((m) => !this.rounded.has(m)) ? shapesOf((this.pool.def as Def).make?.args) : null;
    if (round && shapes) for (const m of this.pool.meshes) {
      if (this.rounded.has(m)) continue;
      const old = m.geometry, g = lookMatches([`instances:${round}`], null, m) ? balls(shapes, round, old) : null; this.rounded.set(m, old); if (g) m.geometry = g;
    }
    for (const m of this.rounded.keys()) if (!this.pool.meshes.includes(m)) { this.square(m); }
    for (const m of this.hidden.keys()) if (!this.pool.meshes.includes(m)) this.hidden.delete(m);
  }
  private square(m: THREE.InstancedMesh) { const old = this.rounded.get(m); if (old && m.geometry !== old) { m.geometry.dispose(); m.geometry = old; } this.rounded.delete(m); }
  private replaces(m: THREE.InstancedMesh) { return m.userData.shadowProxy === true || lookMatches([`instances:${this.rule.part}`], null, m); }

  /** Every placed plant where the pool has it. */
  place(instancer: EntityInstancer) {
    const { mesh, pool, rule, unit } = this; if (!mesh || !this.ready) return;
    for (const [id, p] of this.placed) if (!pool.slots.has(id)) { for (const i of p.ids) mesh.deleteInstance(i); this.placed.delete(id); }
    const need = pool.slots.size * Math.max(...this.grown.map((g) => g.length)); if (need > mesh.maxInstanceCount) mesh.setInstanceCount(Math.ceil(need * 1.5));
    const at = new THREE.Matrix4(), own = new THREE.Matrix4(), turn = new THREE.Quaternion(), size = new THREE.Vector3(), axis = new THREE.Vector3(), shade = new THREE.Vector4();
    for (const id of pool.slots.keys()) {
      if (!instancer.matrixOf(pool.key, id, at)) continue;
      const d = dice(id); let p = this.placed.get(id);
      if (!p) {
        const variant = Math.min(rule.variants - 1, Math.floor(d.fork('variant')() * rule.variants)), row = this.grown[variant];
        p = { variant, ids: row.map((g) => mesh.addInstance(g.levels[COARSEST])), spheres: row.map(() => new THREE.Sphere()), level: row.map(() => COARSEST), scale: 1 };
        this.placed.set(id, p);
        const light = d.between(0.86, 1.1), warm = d.between(-0.07, 0.07); shade.set(Math.sqrt(light * (1 + warm)), Math.sqrt(light * (1 - Math.abs(warm) * 0.3)), Math.sqrt(light * (1 - warm)), 1);   // as the plants' own colours are kept
        for (const i of p.ids) mesh.setColorAt(i, shade as unknown as THREE.Color);
      }
      const e = d.fork('stand'), to = e() * Math.PI * 2, scale = e.between(1 - rule.size * 0.5, 1);
      at.multiply(own.compose(new THREE.Vector3(), turn.setFromAxisAngle(axis.set(Math.cos(to), 0, Math.sin(to)), THREE.MathUtils.degToRad(rule.lean) * Math.sqrt(e())), size.setScalar(scale)));
      p.scale = at.getMaxScaleOnAxis(); at.multiply(own.makeScale(unit, unit, unit));
      p.ids.forEach((i, k) => { mesh.setMatrixAt(i, at); mesh.setVisibleAt(i, p.scale > 1e-4); mesh.getBoundingSphereAt(this.grown[p.variant][k].levels[0], p.spheres[k])!.applyMatrix4(at); });
    }
    // where the plants stand, for whoever asks the geometry (what the glass mirrors)
    const all = (mesh.geometry.boundingSphere = new THREE.Sphere()); for (const p of this.placed.values()) for (const s of p.spheres) all.union(s);
  }
  /** Each group's level for this eye; `ppu`: pixels a metre fills one metre away. */
  levels(eye: THREE.Vector3, ppu: number, strayPx: number) {
    const { mesh } = this; if (!mesh || !this.ready) return;
    for (const p of this.placed.values()) this.grown[p.variant].forEach(({ error, levels }, k) => {
      const near = Math.max(0.2, p.spheres[k].center.distanceTo(eye) - p.spheres[k].radius), want = pickLevel(STRAYS.map((s) => (error * s * p.scale * ppu) / near), p.level[k], { edgePx: strayPx, hysteresis: HYSTERESIS });
      if (want !== p.level[k]) { p.level[k] = want; mesh.setGeometryIdAt(p.ids[k], levels[want]); }
    });
  }
  /** For the probe: triangles by level, of the plants in view, and what is stored. */
  tally(view: THREE.Frustum) {
    const plants = LEVELS.map(() => 0), triangles = LEVELS.map(() => 0), { mesh } = this;
    if (mesh && this.ready) for (const p of this.placed.values()) p.ids.forEach((_, k) => { if (!view.intersectsSphere(p.spheres[k])) return; const l = p.level[k]; plants[l]++; triangles[l] += mesh.getGeometryRangeAt(this.grown[p.variant][k].levels[l])!.count / 3; });
    const g = mesh?.geometry;
    return { kind: this.rule.of, ready: this.ready && !!mesh?.visible, placed: this.placed.size, groups: plants, triangles, stored: (g?.index?.count ?? 0) / 3, bytes: g?.index ? Object.values(g.attributes).reduce((n, a) => n + (a as THREE.BufferAttribute).array.byteLength, g.index.array.byteLength) : 0, took: this.took, longest: this.longest };
  }
  dispose() {
    for (const undo of this.hidden.values()) undo(); this.hidden.clear(); for (const m of [...this.rounded.keys()]) this.square(m);
    this.gone = true; this.steps = null; this.mesh?.removeFromParent(); this.mesh?.dispose(); this.mesh = null; this.ready = false;
  }
}

/** What growing may take of a usual frame, ms (behind-card.ts). A `?shot` page grows at once. */
const GROW_MS = 4;

export function grownPlants(): LookFrame {
  let kinds = new Map<string, Kind>(), seen = -1, wanted: readonly GrownKind[] | null = null, material: THREE.MeshStandardMaterial | null = null, seer: THREE.Camera | null = null, away: GrowAway | null = null, behind: (() => void) | null = null;
  const clear = () => { away?.dispose(); away = null; for (const k of kinds.values()) k.dispose(); kinds = new Map(); material?.dispose(); material = null; seen = -1; wanted = null; foreseen = false; };
  /** Looked for through the whole scene once, not in every frame; again when it has left the scene. */
  let pools: THREE.Object3D | undefined;
  const instancerIn = (scene: THREE.Scene) => { let top: THREE.Object3D | null = pools ?? null; while (top && top !== scene) top = top.parent; if (!top) pools = scene.getObjectByName('entity-instances'); return pools?.userData.instancer as EntityInstancer | undefined; };
  const ruleOf = (def: Def | null) => typeof def?.name === 'string' ? wanted!.find((k) => lookMatches([k.of], { name: def.name } as THREE.Material, null)) : undefined;
  /** The kinds the world is about to place: workers begin on them now. */
  let foreseen = false;
  const foresee = (instancer: EntityInstancer) => {
    if (foreseen || !instancer.coming || !GrowAway.able) return; foreseen = true;
    for (const def of instancer.coming() as (Def | null)[]) { const rule = ruleOf(def); if (rule && shapesOf(def!.make?.args)) (away ??= new GrowAway()).begin(def!.make!.args, rule, LEVELS); }
  };
  /** On a phone the card waits for none of it: the plants are begun with the first frame, a turn at a time, and are drawn once they are linked. */
  let phone = false; const grow = (scene: THREE.Scene) => behindCard('start', (until) => { const instancer = instancerIn(scene); if (!instancer || !wanted?.length) return; if (!phone) foresee(instancer); if (tend(instancer, false, until)) seen = -1; });
  /** Not drawn until its programs are linked, in the open. Behind the page's cover it is one of the things the first link and the first frame are
   *  for: hidden there, the published plants stood in the first picture and changed in front of whoever arrives (#10597). */
  const hold = (mesh: THREE.Object3D, shot: boolean) => { if (shot || !phone && !arrivalOver()) return; mesh.visible = false; void compileObject(mesh).finally(() => { mesh.visible = true; }); };
  /** Every pool of a kind that is to be grown, from the moment it holds a plant; and a while of growing. True: there is more to draw. */
  const tend = (instancer: EntityInstancer, shot: boolean, until: number) => {
    material ??= Object.assign(new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.55, metalness: 0 }), { name: 'grown', userData: { [GROWN]: true } });
    if (seen !== instancer.revision) for (const pool of instancer.placed()) {
      if (kinds.has(pool.key) || !pool.slots.size) continue;
      const rule = ruleOf(pool.def as Def | null); if (rule) kinds.set(pool.key, new Kind(pool, rule, material, shot || !GrowAway.able ? null : (away ??= new GrowAway())));
    }
    // behind the cover what a worker has grown is taken over whole: the frame there is the last before somebody looks
    let fresh = false, first = true; const whole = (k: Kind) => k.came && !phone && !arrivalOver();
    // the largest first: it is the one a visitor would see change
    for (const k of [...kinds.values()].filter((k) => k.growing).sort((a, b) => instancer.radius(b.pool.key) - instancer.radius(a.pool.key))) { if (!first && !whole(k) && performance.now() >= until) continue; first = false; const had = k.mesh; if (k.step(whole(k) ? Infinity : until)) fresh = true; const { mesh } = k; if (mesh && !had) { instancer.group.add(mesh); hold(mesh, shot); } }
    return fresh;
  };
  return {
    id: 'grown-plants', order: -20,
    // as soon as the world is read: the first frame may be drawn long after that, and the plants came after the card then (#10597)
    beforeLink({ scene, record, tier }) {
      if (behind || tier === 'phone' || !record.plants.kinds.length || shotPage()) return;
      wanted = record.plants.kinds; behind = grow(scene);
      return () => { behind?.(); behind = null; clear(); };
    },
    start({ scene, record, shot, tier }) {
      phone = tier === 'phone';
      const unask = lookProbe('__grownPlants', () => { const view = new THREE.Frustum(); if (seer) view.setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(seer.projectionMatrix, seer.matrixWorldInverse)); return [...kinds.values()].map((k) => k.tally(view)); });
      wanted ??= record.plants.kinds;   // what was begun for other values, the first frame clears away
      const stop = phone && !shot && wanted.length ? grow(scene) : () => {};
      return () => { stop(); unask(); clear(); seer = null; const i = instancerIn(scene); if (i) i.revision++; };   // the kept sun shadow is drawn again
    },
    frame(ctx: LookFrameContext) {
      const { record: { plants }, scene, camera, renderer, light, shot } = ctx;
      if (ctx.changed && wanted !== plants.kinds) { if (JSON.stringify(wanted) !== JSON.stringify(plants.kinds)) clear(); wanted = plants.kinds; }
      if (!plants.kinds.length) return;
      seer = camera;
      const instancer = instancerIn(scene); if (!instancer) return;
      const moved = seen !== instancer.revision, fresh = tend(instancer, shot, performance.now() + (shot ? Infinity : phone ? (arrivalOver() ? GROW_MS : BEHIND_MS) : frameShare(GROW_MS, ctx.dt, ctx.tier)));
      const ppu = renderer.domElement.clientHeight / (2 * Math.tan((camera.fov * Math.PI) / 360)) * (camera.zoom || 1);
      for (const k of kinds.values()) { k.cover(); if (moved || fresh) k.place(instancer); k.levels(camera.position, ppu, plants.strayPx); }
      if (fresh) instancer.revision++;
      if (arrivalOver()) away?.forget();
      seen = instancer.revision;
      const u = surfaceUniforms;
      u.uPlantSun.value.subVectors(light.sun.position, light.sun.target.position).normalize();
      u.uPlant.value.set(plants.through, plants.relief, plants.wax, plants.dust); u.uPlantDust.value.set(plants.dustColour); u.uPlantDustHigh.value = plants.dustHigh;
    },
  };
}
