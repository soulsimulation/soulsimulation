/** Plants grown by the page in place of the shapes a kind is published with (#9941).
 *
 *  Give a kind its growth in the world's look record (worlds.ts):
 *    plants: { kinds: [{ of: 'fern', part: 'kit:paint:0*', variants: 8, lean: 3, stray: 0.05, size: 0.15, rules: [
 *      { from: { kind: 'sweep' }, as: 'stem', ribs: 6 }, { from: { kind: 'sphere', r: [0.5, 9] }, as: 'crown' } ] }] }
 *  `of` names the kind, `part` the parts of its drawing that are replaced, a rule says which published shape grows as which
 *  form (growth/plan.ts), and the values it adds are that form's own (growth/forms.ts has them all, with their defaults).
 *
 *  Things the world scatters are no pool of the page's: `also: [{ of: 'scatter:*', size: 0.6 }]` puts plants of this kind in
 *  their place too, each where one stands, at `size` of its own and in its own shade, all in the same draw.
 *
 *  A plant that is only scattered, and no kind, brings its shapes in the rule: `shapes: [{ kind: 'sphere', at, r }, ...]`.
 *
 *  What does not change: where a thing stands, how large it is and what it is; picking, camera and cover rays, which still
 *  meet the published shapes (they stay in the scene, with no copies); and the world's own physical shape.
 *
 *  A kind is grown as `variants` different plants, by a worker as soon as the world is read, so that it is ready when the
 *  arrival card goes; without a worker a few forms a frame. The published plants are drawn until all are ready. A kind with `woods` is
 *  begun only once the first picture stands, and then changes before everybody's eyes, a few plants a frame (grown-swap.ts). A placed plant is one of them by its id, with a lean, a turn of size and a shade of
 *  its own, the same for every viewer. All of a kind is one draw (BatchedMesh); crown and stems pick their level by how far
 *  the flat faces stray from the curve, in pixels, and shadows are cast by a coarse level whatever is drawn. Of a kind with
 *  `woods` every plant whose parts have all come to the coarsest level leaves that draw: such
 *  plants are drawn as copies, one draw a form. Only the nearest ones of such kinds have finer levels (`leafy` in the look's plants),
 *  which are the ones with leaves; the coarsest is one bumpy body with the leaves' outline and colours. */
import * as THREE from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';
import type { EntityInstancer } from '../../drawing/EntityInstancer.ts';
import { pickLevel } from './detail-levels.ts';
import { compileObject } from '../../gen-mesh/texture-budget.ts';
import { settlesWith } from '../../gen-mesh/gltf-assets.ts';
import { lookMatches } from './groups/subjects.ts';
import { arrivalOver, whenMarked } from '../../start/arrival-marks.ts';
import { loadAlone } from '../../start/quietly.ts';
import { BAKE_REVISION_MS, type TownShadow } from '../SunShadowCache.ts';
import { BEHIND_MS, behindCard } from './behind-card.ts';
import { GrowAway } from './growth/away.ts';
import type { GrownKind, Packed } from './growth/plan.ts';
import { balls, dice, painted, shapesOf, unitOf, unpacked } from './growth/shapes.ts';
import { Ahead, grownAs, Leaving, shapedAbout, Turns, type Changing } from './grown-swap.ts';
import { GROWN, GROWN_PLAIN, surfaceUniforms } from './plant-surface.ts';
import { lookProbe, type LookFrame, type LookFrameContext } from './registry.ts';

/** What grows a plant on the page itself: a file of its own, for a page without workers, one whose worker failed, and a `?shot` page,
 *  which waits for it (settlesWith) and then has all its plants in its first picture. */
let garden: typeof import('./growth/plan.ts') | null = null;
export const growHere = async () => garden ??= await loadAlone(() => import('./growth/plan.ts'));   // when it does not come, the published plants stay
if (new URLSearchParams(globalThis.location?.search ?? '').has('shot')) settlesWith(growHere());

type Pool = ReturnType<EntityInstancer['placed']> extends Iterable<infer P> ? P : never;
type Def = { name?: unknown; palette?: Record<string, unknown>; make?: { kind?: unknown; args?: unknown } };
/** The levels: how fine, and how far each strays against the finest. The one that casts the shadows. */
const LEVELS = [0.8, 0.52, 0.34, 0.22, 0.13] as const, SHADOW = 3, COARSEST = LEVELS.length - 1, STRAYS = LEVELS.map((f) => 1 / (f * f));
const HYSTERESIS = 0.1;
/** A crown's balls get and lose their leaves one after the other, so that a whole tree isn't seen to jump; here all within a few steps, for one that stays half done looks broken. */
const NARROW = 0.3;
/** Drawn before the page's other solid things (0). Those of one order are drawn by the age of their material, and this one is young: whatever
 *  stands behind a crown was painted in full and then covered. On an Apple M1 Pro that was 4.9 ms of the 6.8 that Eden's trees cost. The far ones come after the near ones, which hide them. */
const BEFORE = -0.5, FAR = -0.4;
type Grown = { error: number; sooner: number; levels: number[] };
type Placed = { ids: number[]; variant: number; spheres: THREE.Sphere[]; level: number[]; scale: number; /** Drawn as a copy; where, and its shade. */ far: boolean; at: THREE.Matrix4; shade: THREE.Color; /** All of it. */ around: THREE.Sphere; /** How much of its change is over: 0 the published one stands, 1 this one. */ come: number };

/** A scattered thing a plant stands in for: where, and its own tint. */
type Stand = { at: THREE.Matrix4; tint: THREE.Color | null };
/** The colours a pool's things were given: the kind's own, and over them those in the pool's key (the drawing's own key, EntityInstancer.ts). */
function coloursOf(def: Def | null, key = ''): Record<string, unknown> {
  let given: Record<string, unknown> = {}; const from = key.indexOf('{'), to = key.indexOf('}'); if (from >= 0 && to > from) try { given = JSON.parse(key.slice(from, to + 1)) as Record<string, unknown>; } catch { /* its key says none */ }
  return { ...def?.palette, ...Object.fromEntries(Object.entries(given).filter(([, v]) => typeof v === 'string' && v.startsWith('#'))) };
}
/** What the scene scatters, by the thing it belongs to; looked through once each, and again when parts of it came or went, which each
 *  thing says itself: asked in every picture, all things of a town cost more than all else here. */
class Scattered {
  private readonly known = new Map<THREE.Object3D, THREE.InstancedMesh[]>();
  /** Nothing came or went since it last looked. */
  still = false;
  readonly world: THREE.Object3D;
  constructor(world: THREE.Object3D) { this.world = world; this.listen(world, true); }
  private listen(o: THREE.Object3D, on: boolean) { for (const said of ['childadded', 'childremoved'] as const) if (on) o.addEventListener(said, this.told); else o.removeEventListener(said, this.told); }
  private readonly told = ({ target, child }: { target: THREE.Object3D; child: THREE.Object3D }) => {
    this.still = false; for (const o of [target, target.parent, child]) if (o && this.known.has(o)) this.forget(o);
  };
  private forget(thing: THREE.Object3D) { this.known.delete(thing); for (const o of [thing, ...thing.children]) this.listen(o, false); }
  meshes(): THREE.InstancedMesh[] {
    const out: THREE.InstancedMesh[] = []; this.still = true;
    for (const thing of this.world.children) {
      let had = this.known.get(thing);
      if (!had) {
        had = [thing, ...thing.children, ...thing.children.flatMap((c) => c.children)].filter((o): o is THREE.InstancedMesh => (o as THREE.InstancedMesh).isInstancedMesh && o.userData.scatter === true);
        this.known.set(thing, had); for (const o of [thing, ...thing.children]) this.listen(o, true);
      }
      for (const m of had) out.push(m);
    }
    return out;
  }
  dispose() { this.listen(this.world, false); for (const thing of [...this.known.keys()]) this.forget(thing); }
}

/** Draws nothing of a mesh, and leaves it to rays, bounds and whoever else reads the scene: its count is 0 for the length
 *  of each draw. A pass may run one hook of a pair without the other (inside-mirror.ts does), so the count is given back
 *  only where it was taken. `shadows`: those it still throws. (A material that is not visible will not do: the camera's sight lines pass through those.) */
export function undrawn(mesh: THREE.InstancedMesh, shadows = false): () => void {
  let taken = -1;
  const hooks = (['onBeforeRender', 'onAfterRender', 'onBeforeShadow', 'onAfterShadow'] as const).slice(0, shadows ? 2 : 4), had = hooks.map((k) => Object.getOwnPropertyDescriptor(mesh, k)), own = hooks.map((k) => mesh[k] as (...a: unknown[]) => void);
  const take = () => { if (taken < 0) { taken = mesh.count; mesh.count = 0; } }, give = () => { if (taken >= 0) { mesh.count = taken; taken = -1; } };
  hooks.forEach((k, i) => { mesh[k] = (i % 2 ? (...a: unknown[]) => { give(); own[i].apply(mesh, a); } : (...a: unknown[]) => { own[i].apply(mesh, a); take(); }) as never; });
  mesh.userData.undrawn = true;   // who draws copies of it on his own account (in-view.ts) stops
  return () => { give(); delete mesh.userData.undrawn; hooks.forEach((k, i) => { if (had[i]) Object.defineProperty(mesh, k, had[i]); else delete (mesh as Partial<THREE.InstancedMesh>)[k]; }); };
}

/** What the page's own camera sees, to the sides, above and below; nearer and farther are no matter here. */
class Sight {
  private readonly sides = new THREE.Frustum(); private readonly from = new THREE.Matrix4(); private wide: number[] = [];
  private static readonly m = new THREE.Matrix4();
  /** Near and far may still change before the picture is drawn, these may not. */
  private static wideOf({ projectionMatrix: { elements: e } }: THREE.Camera) { return [e[0], e[5], e[8], e[9]]; }
  aim(camera: THREE.Camera) { camera.updateMatrixWorld(); this.from.copy(camera.matrixWorldInverse); this.wide = Sight.wideOf(camera); this.sides.setFromProjectionMatrix(Sight.m.multiplyMatrices(camera.projectionMatrix, this.from)); }
  is(camera: THREE.Camera) { return this.from.equals(camera.matrixWorldInverse) && Sight.wideOf(camera).every((x, i) => x === this.wide[i]); }
  meets({ center, radius }: THREE.Sphere, more: number) { for (let i = 0; i < 4; i++) if (this.sides.planes[i].distanceToPoint(center) < -radius - more) return false; return true; }
}
/** Metres: how far outside the picture a far plant still counts as in it (its shape and the wind reach a little past its
 *  sphere), and how far outside they are kept ready, so that a turn of the head does not sort them in every picture. */
const REACH = 0.5, READY = 8;

/** The pool of a plant that brings its own shapes: none stands in it, all are stood in for. */
const ownKey = (rule: GrownKind) => `look:${rule.of}`;
const ownPool = (rule: GrownKind) => ({ key: ownKey(rule), slots: new Map<string, never>(), meshes: [] as THREE.InstancedMesh[], def: { name: rule.of, make: { args: { shapes: rule.shapes } } } });

/** One kind, from the moment its pool is seen. */
class Kind {
  readonly pool: Pool;
  readonly rule: GrownKind;
  private steps: Generator<void, THREE.BatchedMesh | null> | null = null;
  private grown: Grown[][] = [];
  mesh: THREE.BatchedMesh | null = null;
  /** The far ones, a mesh a form; what each form's coarsest level is made of, until then. */
  readonly afar: THREE.InstancedMesh[] = [];
  private coarse: THREE.BufferGeometry[][] = [];
  /** Of each form the far plants as they lie in its mesh, and how many of them, the first ones, the page's own camera draws. */
  private lying: Placed[][] = []; private front: number[] = [];
  /** New counts are coming: a draw that ended half way must not give its old one back. */
  private counted: (() => void)[] = [];
  private readonly plain: THREE.Material | null;
  /** The eye the levels were last taken for. */
  private readonly eye = new THREE.Vector3(Infinity, 0, 0); private ppu = 0; private stray = 0; private within = Infinity;
  /** All levels of all its plants are there, and it is drawn. */
  ready = false;
  /** For the probe: ms it took to grow, and the longest it kept a frame. */
  took = 0; longest = 0;
  private unit = 1;
  private readonly placed = new Map<string, Placed>();
  private hidden = new Map<THREE.InstancedMesh, () => void>();
  /** Balls drawn round, and the published shape each had. */
  private rounded = new Map<THREE.InstancedMesh, THREE.BufferGeometry>();
  /** A worker grows it. */
  private away = false;
  /** The kind's shapes, in the colours these were given. */
  private readonly args: unknown;
  private stands = new Map<string, Stand>();
  private over: readonly THREE.InstancedMesh[] = []; private overAt: THREE.Matrix4[] = [];
  constructor(pool: Pool, rule: GrownKind, surfaces: Surfaces, afar: GrowAway | null, private readonly sight: Sight, before: boolean) {
    this.state = before ? 'before' : 'here';
    this.pool = pool; this.rule = rule; this.plain = rule.woods ? surfaces.far : null; const material = rule.woods ? surfaces.near : surfaces.patterned, def = pool.def as Def, args = this.args = painted(def.make?.args, coloursOf(def, pool.key));
    if (!shapesOf(args)) return; if (!afar) { this.here(material); return; }
    this.away = true; void afar.grow(args, rule, LEVELS).then((plants) => { this.away = false; if (this.gone) return; if (plants) this.steps = this.gather(plants, material); else this.here(material); });
  }
  /** Grown by the page. If the file for it doesn't come, the published plants stay. */
  private here(material: THREE.Material) {
    if (garden) { this.steps = this.growAll(garden, material); return; }
    this.away = true; growHere().then((g) => { this.away = false; if (!this.gone) this.steps = this.growAll(g, material); }, () => { this.away = false; });
  }
  private gone = false;
  /** In front of everybody: the published plants stand ('before'), change one by one, and throw the shadows until this kind's are drawn too. */
  state: 'before' | 'changing' | 'shading' | 'here';
  private readonly leaving = new Map<THREE.InstancedMesh, Leaving>(); private readonly moved = new Set<string>();
  /** Takes over what a worker has grown, a geometry a step. */
  private *gather(plants: Packed[][], material: THREE.Material): Generator<void, THREE.BatchedMesh | null> {
    this.unit = unitOf(shapesOf(this.args)!); let points = 0, corners = 0;
    for (const { parts, index } of plants.flatMap((p) => p.flatMap((g) => g.levels))) { points += parts.position.array.length / parts.position.size; corners += index.length; }
    const mesh = this.start(points, corners, material);
    for (const groups of plants) {
      const row: Grown[] = [];
      for (const { error, sooner, levels } of groups) { const ids: number[] = []; for (const l of levels) { const g = unpacked(l); ids.push(mesh.addGeometry(g)); this.last(g, ids.length); yield; } row.push({ error, sooner, levels: ids }); }
      this.grown.push(row); this.gathered();
    }
    return mesh;
  }

  private *growAll({ grow, measure, plan }: typeof import('./growth/plan.ts'), material: THREE.Material): Generator<void, THREE.BatchedMesh | null> {
    const shapes = shapesOf(this.args); if (!shapes) return null;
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
          levels.push(mesh.addGeometry(g)); this.last(g, levels.length); yield;
        }
        row.push({ error: group.error, sooner: group.sooner, levels });
      }
      this.grown.push(row); this.gathered();
    }
    return mesh;
  }
  private parts: THREE.BufferGeometry[] = [];
  /** A level is in the draw; the coarsest is wanted once more, for the far ones. */
  private last(g: THREE.BufferGeometry, n: number) { if (this.plain && n === LEVELS.length) this.parts.push(g); else g.dispose(); }
  /** What a far one is drawn from, before there are any. */
  get far(): THREE.BufferGeometry | undefined { return this.coarse[0]?.[0]; }
  private gathered() { if (this.plain) this.coarse.push(this.parts); this.parts = []; }
  /** The far ones' meshes, with room for all. Their places are filled in by `drawFar`. */
  private roomAfar(many: number) {
    const { plain } = this; if (!plain || (this.afar.length && this.afar[0].instanceMatrix.count >= many)) return;
    const room = Math.max(16, Math.ceil(many * 1.25)), had = this.afar.splice(0), parent = this.mesh!.parent; this.counted = [];
    this.grown.forEach((_, v) => {
      let g = had[v]?.geometry as THREE.BufferGeometry | undefined;
      if (!g) { const parts = this.coarse[v]; g = parts.length > 1 ? mergeGeometries(parts) : parts[0]; if (parts.length > 1) for (const p of parts) p.dispose(); }
      const m = new THREE.InstancedMesh(g, plain, room); m.name = 'grown forms, far'; m.renderOrder = FAR; m.setColorAt(0, new THREE.Color()); m.count = 0; m.receiveShadow = true; m.frustumCulled = false; m.visible = this.mesh!.visible;   // their shadows are the big draw's (start)
      Object.assign(m.userData, { keepDetail: true, cameraTransparent: true, levelCopies: true }); m.raycast = () => {};
      // all of them for every other eye (the sun's, a mirror's, the light from the ground), and for one that takes no hooks
      let all = -1; const give = () => { if (all >= 0) { m.count = all; all = -1; } }; this.counted.push(() => { all = -1; });
      m.onBeforeRender = (_r, _s, camera) => { give(); if (this.sight.is(camera)) { all = m.count; m.count = Math.min(all, this.front[v] ?? all); } }; m.onAfterRender = give;
      had[v]?.removeFromParent(); had[v]?.dispose(); this.afar.push(m); parent?.add(m);
    });
    this.coarse = [];
  }
  private copies = false;
  /** Once the arrival card is gone: the far ones become copies. Until then all are in the big draw, for copies need a program of their own, and behind
   *  the card each takes a tenth of a second and more. It is linked beside the page, and no plant changes its look with the change. */
  letCopies() {
    if (this.state !== 'here' || this.copies || !this.plain || !this.ready || !this.mesh?.visible || !this.placed.size) return;
    this.copies = true; this.waits = true; this.roomAfar(this.placed.size); void compileObject(this.afar[0]).finally(() => { this.waits = false; this.eye.x = Infinity; });
  }
  private waits = false;
  /** Which plants are drawn as copies, after places or levels have changed. */
  private drawFar() {
    const { mesh, afar } = this; if (!mesh || !afar.length || this.waits) return;
    this.lying = afar.map(() => []); this.front = []; for (const forget of this.counted) forget();
    for (const p of this.placed.values()) {
      const far = p.level.every((l) => l === COARSEST); if (far !== p.far) { p.far = far; for (const i of p.ids) mesh.setVisibleAt(i, !far && p.scale > 1e-4); }
      if (far && p.scale > 1e-4) this.lying[p.variant].push(p);
    }
    afar.forEach((m, v) => { m.count = this.lying[v].length; this.lay(v); m.frustumCulled = m.count > 0; if (m.count) m.computeBoundingSphere(); });
  }
  private lay(v: number) {
    const m = this.afar[v]; this.lying[v].forEach((p, i) => { m.setMatrixAt(i, p.at); m.setColorAt(i, p.shade); });
    m.instanceMatrix.needsUpdate = true; m.instanceColor!.needsUpdate = true;
  }
  /** The far plants in view first, in each form's mesh: it is one draw for the whole world, so without this each picture would
   *  draw every one of them, also those behind the eye. Laid anew only when one comes into view that is not among the first, or half of the first are not needed. */
  look() {
    const { sight, lying, front } = this;
    lying.forEach((all, v) => {
      const had = front[v]; let near = 0, still = had !== undefined;
      for (let i = 0; i < all.length; i++) { if (sight.meets(all[i].around, READY)) near++; if (still && i >= had && sight.meets(all[i].around, REACH)) still = false; }
      if (still && near * 2 >= had) return;
      const first = all.filter((p) => sight.meets(p.around, READY)), rest = all.filter((p) => !sight.meets(p.around, READY));
      lying[v] = [...first, ...rest]; front[v] = first.length; this.lay(v);
    });
  }
  /** Its program is linked first: until then the published plants stand. */
  linkFirst(mesh: THREE.BatchedMesh) { mesh.visible = false; void compileObject(mesh).finally(() => { mesh.visible = true; }); }
  private start(points: number, corners: number, material: THREE.Material) {
    const mesh = new THREE.BatchedMesh(Math.max(16, (this.pool.slots.size + this.stands.size) * 2), points, corners, material);
    (mesh as unknown as { _initColorsTexture(): void })._initColorsTexture();   // each plant has its shade: with it from the first, only one program is linked
    mesh.name = 'grown forms'; mesh.renderOrder = BEFORE; mesh.castShadow = mesh.receiveShadow = true; mesh.frustumCulled = false;   // each plant is tested on its own
    mesh.userData.keepDetail = true; mesh.userData.cameraTransparent = true; mesh.raycast = () => {};
    if (this.state !== 'here') { mesh.castShadow = false; mesh.userData.lookLater = true; }   // nobody waits for its programs (first-picture.ts)
    // for a shadow map every plant is in this one draw, the far ones too: it stands still, while the copies change places as one turns, and a map of still things would take those for moving
    const as = (shadow: boolean, of: (p: Placed, k: number) => number) => { for (const p of this.placed.values()) p.ids.forEach((i, k) => { if (p.far) mesh.setVisibleAt(i, shadow && p.scale > 1e-4); mesh.setGeometryIdAt(i, this.grown[p.variant][k].levels[of(p, k)]); }); };
    const before = mesh.onBeforeShadow as (...a: unknown[]) => void;
    mesh.onBeforeShadow = ((...a: unknown[]) => { as(true, this.rule.woods ? (p, k) => Math.max(SHADOW, p.level[k]) : () => SHADOW); before.apply(mesh, a); }) as never; mesh.onAfterShadow = () => as(false, (p, k) => p.level[k]);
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

  /** The scattered things it stands in for now. True: others than before, or one of them has moved (a new wood drops in). */
  standIn(meshes: readonly THREE.InstancedMesh[]): boolean {
    const mine = (this.rule.also ?? []).map(({ of, size }) => ({ size, meshes: meshes.filter((m) => lookMatches([of], null, m)) })), all = mine.flatMap((x) => x.meshes);
    for (const m of all) m.updateWorldMatrix(true, false);
    if (all.length === this.over.length && all.every((m, i) => m === this.over[i] && m.matrixWorld.equals(this.overAt[i]))) return false;
    this.over = all; this.overAt = all.map((m) => m.matrixWorld.clone()); this.stands = new Map(); const own = new THREE.Matrix4();
    for (const { size, meshes: list } of mine) for (const m of list) {
      let thing = ''; for (let o: THREE.Object3D | null = m.parent; o && !thing; o = o.parent) thing = o.name;
      for (let i = 0; i < m.count; i++) { const at = new THREE.Matrix4(), tint = m.instanceColor ? new THREE.Color() : null; m.getMatrixAt(i, at); if (tint) m.getColorAt(i, tint); let id = `${thing}/${m.name}/${i}`; while (this.stands.has(id)) id += '+';   // a thing may scatter one drawing in several meshes
        this.stands.set(id, { at: at.premultiply(m.matrixWorld).multiply(own.makeScale(size, size, size)), tint }); }
    }
    return true;
  }
  /** Is this one of the shared meshes (ScatterPools.ts) that draw what it stands in for? A scattered thing that has come
   *  to rest hands its copies to one, by its geometry and material, and hides its own mesh. */
  private shares(m: THREE.InstancedMesh) { return this.over.some((o) => o.geometry === m.geometry && o.material === m.material); }
  /** The published parts: not drawn while this is (it waits for its shader). A pool that grew has new meshes. True: this kind shows from now on. */
  cover(shared: readonly THREE.InstancedMesh[]): boolean {
    if (!this.ready || !this.mesh?.visible || this.state === 'before') return false;
    const had = this.hidden.size, here = this.state === 'here', undrawn = (m: THREE.InstancedMesh) => this.undraw(m);
    for (const m of this.pool.meshes) if (!this.hidden.has(m) && this.replaces(m)) this.hidden.set(m, undrawn(m));
    for (const m of this.over) if (!this.hidden.has(m)) this.hidden.set(m, undrawn(m));
    for (const m of shared) if (!this.hidden.has(m) && this.shares(m)) this.hidden.set(m, undrawn(m));
    const { round } = this.rule, shapes = round && this.pool.meshes.some((m) => !this.rounded.has(m)) ? shapesOf(this.args) : null;
    if (round && shapes) for (const m of this.pool.meshes) {
      if (this.rounded.has(m)) continue;
      const old = m.geometry, g = lookMatches([`instances:${round}`], null, m) ? balls(shapes, round, old) : null; this.rounded.set(m, old); if (g) m.geometry = g;
    }
    for (const m of this.rounded.keys()) if (!this.pool.meshes.includes(m)) { this.square(m); }
    for (const [m, undo] of this.hidden) if (!this.pool.meshes.includes(m) && !this.over.includes(m) && !(shared.includes(m) && this.shares(m))) { undo(); this.hidden.delete(m); }
    for (const [m, l] of this.leaving) if (!this.hidden.has(m)) { l.dispose(); this.leaving.delete(m); }
    return here && !had && this.hidden.size > 0;
  }
  private undraw(m: THREE.InstancedMesh) {
    if (this.state === 'here') return undrawn(m);
    // what throws shadows only is in no picture
    if (this.state === 'changing' && m.userData.shadowProxy !== true) this.leaving.set(m, new Leaving(m, this.whose(m), this.mesh!.parent!)); return undrawn(m, true);
  }
  /** Which plant each copy of a published mesh belongs to. */
  private whose(m: THREE.InstancedMesh): (string | undefined)[] {
    const out: (string | undefined)[] = Array.from({ length: m.instanceMatrix.count }), slots = (this.pool.meshes as readonly THREE.InstancedMesh[]).includes(m);
    if (slots) { for (const [id, i] of this.pool.slots) out[i] = id; return out; }
    const foot = (e: THREE.Matrix4) => `${Math.round(e.elements[12] * 50)},${Math.round(e.elements[13] * 50)},${Math.round(e.elements[14] * 50)}`, at = new THREE.Matrix4(), there = new Map<string, string>();
    for (const [id, s] of this.stands) there.set(foot(s.at), id);
    m.updateWorldMatrix(true, false); for (let i = 0; i < m.count; i++) { m.getMatrixAt(i, at); out[i] = there.get(foot(at.premultiply(m.matrixWorld))); }
    return out;
  }
  /** All is there for the change to begin. */
  get able() { return this.state === 'before' && this.ready && !!this.mesh?.visible; }
  /** From now on its plants change, each when its turn comes: how far each is from `eye`. */
  change(eye: THREE.Vector3): { away: number; one: Changing }[] {
    this.state = 'changing';
    return [...this.placed].map(([id, p]) => ({ away: p.around.center.distanceTo(eye) - p.around.radius, one: { come: 0, gone: () => this.gone || this.placed.get(id) !== p, move: (come) => { p.come = come; this.moved.add(id); this.stand(p); } } }));
  }
  /** Before a picture, while they change. */
  follow() {
    if (!this.leaving.size) return;
    for (const l of this.leaving.values()) l.follow(this.moved, (id) => this.placed.get(id)?.spheres.reduce((a, b) => b.center.y > a.center.y ? b : a).center, (id) => this.placed.get(id)?.come ?? 1); this.moved.clear();
  }
  /** All have changed. Its shadows are asked for, and the published ones stay until they can be there; then `settle`. */
  shade() { this.state = 'shading'; for (const p of this.placed.values()) { p.come = 1; this.stand(p); } for (const l of this.leaving.values()) l.dispose(); this.leaving.clear(); if (this.mesh) this.mesh.castShadow = true; }
  settle() { this.state = 'here'; for (const undo of this.hidden.values()) undo(); this.hidden.clear(); }
  /** Puts a plant where it stands, as wide as it is by now. */
  private stand(p: Placed) { const at = p.come < 1 ? shapedAbout(p.at, Kind.foot.setFromMatrixPosition(p.at), grownAs(p.come), Kind.as) : p.at; for (const i of p.ids) { this.mesh!.setMatrixAt(i, at); this.mesh!.setVisibleAt(i, !p.far && p.come > 0 && p.scale > 1e-4); } }
  private static readonly as = new THREE.Matrix4(); private static readonly foot = new THREE.Vector3();
  private square(m: THREE.InstancedMesh) { const old = this.rounded.get(m); if (old && m.geometry !== old) { m.geometry.dispose(); m.geometry = old; } this.rounded.delete(m); }
  private replaces(m: THREE.InstancedMesh) { return m.userData.shadowProxy === true || lookMatches([`instances:${this.rule.part}`], null, m); }

  /** Every placed plant where the pool has it. */
  place(instancer: EntityInstancer, atOnce: boolean) {
    const { mesh, pool, rule, unit, stands } = this; if (!mesh || !this.ready) return;
    for (const [id, p] of this.placed) if (!pool.slots.has(id) && !stands.has(id)) { for (const i of p.ids) mesh.deleteInstance(i); this.placed.delete(id); }
    const need = (pool.slots.size + stands.size) * Math.max(...this.grown.map((g) => g.length)); if (need > mesh.maxInstanceCount) mesh.setInstanceCount(Math.ceil(need * 1.5));
    const at = new THREE.Matrix4(), own = new THREE.Matrix4(), turn = new THREE.Quaternion(), size = new THREE.Vector3(), axis = new THREE.Vector3(), shade = new THREE.Vector4();
    for (const id of [...pool.slots.keys(), ...stands.keys()]) {
      const stand = stands.get(id); if (stand) at.copy(stand.at); else if (!instancer.matrixOf(pool.key, id, at)) continue;
      const d = dice(id); let p = this.placed.get(id);
      if (!p) {
        const variant = Math.min(rule.variants - 1, Math.floor(d.fork('variant')() * rule.variants)), row = this.grown[variant];
        p = { variant, ids: row.map((g) => mesh.addInstance(g.levels[COARSEST])), spheres: row.map(() => new THREE.Sphere()), level: row.map(() => COARSEST), scale: 1, far: false, at: new THREE.Matrix4(), shade: new THREE.Color(), around: new THREE.Sphere(), come: this.state === 'here' || this.state === 'shading' ? 1 : 0 };
        this.placed.set(id, p);
        const tones = rule.tones ?? 1, light = 1 + tones * d.between(-0.14, 0.1), warm = tones * d.between(-0.07, 0.07); shade.set(Math.sqrt(light * (1 + warm)), Math.sqrt(light * (1 - Math.abs(warm) * 0.3)), Math.sqrt(light * (1 - warm)), 1); if (stand?.tint) { shade.x *= Math.sqrt(stand.tint.r); shade.y *= Math.sqrt(stand.tint.g); shade.z *= Math.sqrt(stand.tint.b); }   // as the plants' own colours are kept
        p.shade.setRGB(shade.x, shade.y, shade.z); for (const i of p.ids) mesh.setColorAt(i, shade as unknown as THREE.Color);
      }
      const e = d.fork('stand'), to = e() * Math.PI * 2, scale = e.between(1 - rule.size * 0.5, 1);
      at.multiply(own.compose(new THREE.Vector3(), turn.setFromAxisAngle(axis.set(Math.cos(to), 0, Math.sin(to)), THREE.MathUtils.degToRad(rule.lean) * Math.sqrt(e())), size.setScalar(scale)));
      p.scale = at.getMaxScaleOnAxis(); at.multiply(own.makeScale(unit, unit, unit)); p.at.copy(at);
      this.stand(p); p.ids.forEach((_, k) => { mesh.getBoundingSphereAt(this.grown[p.variant][k].levels[0], p.spheres[k])!.applyMatrix4(at); });
      p.around.copy(p.spheres[0]); for (const s of p.spheres) p.around.union(s);
    }
    // where the plants stand, for whoever asks the geometry (what the glass mirrors)
    const all = (mesh.geometry.boundingSphere = new THREE.Sphere()); for (const p of this.placed.values()) for (const s of p.spheres) all.union(s);
    if (atOnce) this.copies = true; if (this.copies) this.roomAfar(this.placed.size);
    this.eye.x = Infinity;   // their levels, and who of them is far, anew
  }
  /** Each group's level for this eye, the coarsest at one distance for all of a plant, as only then it is drawn as a copy; `ppu`: pixels a metre fills
   *  one metre away; `within`: how far its plants have leaves, a ball of a crown sooner or later than the next. */
  levels(eye: THREE.Vector3, ppu: number, strayPx: number, within: number) {
    const { mesh } = this; if (!mesh || !this.ready) return;
    if (!this.rule.woods) within = Infinity;
    if (this.eye.distanceToSquared(eye) < 0.04 && ppu === this.ppu && strayPx === this.stray && within === this.within) return;   // 20 cm change no level anybody could see
    let changed = this.eye.x === Infinity; this.eye.copy(eye); this.ppu = ppu; this.stray = strayPx; this.within = within;
    for (const p of this.placed.values()) this.grown[p.variant].forEach(({ error, sooner, levels }, k) => {
      const near = Math.max(0.2, p.spheres[k].center.distanceTo(eye) - p.spheres[k].radius), want = near > within * sooner ** NARROW * (p.level[k] === COARSEST ? 1 : 1 + HYSTERESIS) ? COARSEST : pickLevel(STRAYS.map((s, i) => (error * (i < COARSEST ? sooner : 1) * s * p.scale * ppu) / near), p.level[k], { edgePx: strayPx, hysteresis: HYSTERESIS });
      if (want !== p.level[k]) { p.level[k] = want; mesh.setGeometryIdAt(p.ids[k], levels[want]); changed = true; }
    });
    if (changed) this.drawFar();
  }
  /** How far each of its plants is, when it is one of those that stand in woods. */
  distances(eye: THREE.Vector3, into: number[]) { if (this.ready && this.rule.woods) for (const { around } of this.placed.values()) into.push(around.center.distanceTo(eye) - around.radius); }
  /** For the probe: triangles by level, of the plants in view, and what is stored. */
  tally(view: THREE.Frustum) {
    const plants = LEVELS.map(() => 0), triangles = LEVELS.map(() => 0), { mesh } = this;
    if (mesh && this.ready) for (const p of this.placed.values()) p.ids.forEach((_, k) => { if (!view.intersectsSphere(p.spheres[k])) return; const l = p.level[k]; plants[l]++; triangles[l] += mesh.getGeometryRangeAt(this.grown[p.variant][k].levels[l])!.count / 3; });
    const g = mesh?.geometry;
    return { kind: this.rule.of, ready: this.ready, placed: this.placed.size, groups: plants, triangles, stored: (g?.index?.count ?? 0) / 3, bytes: g?.index ? Object.values(g.attributes).reduce((n, a) => n + (a as THREE.BufferAttribute).array.byteLength, g.index.array.byteLength) : 0, took: this.took, longest: this.longest };
  }
  dispose() {
    for (const l of this.leaving.values()) l.dispose(); this.leaving.clear(); for (const undo of this.hidden.values()) undo(); this.hidden.clear(); for (const m of [...this.rounded.keys()]) this.square(m);
    this.gone = true; this.steps = null; for (const m of this.afar.splice(0)) { m.removeFromParent(); m.geometry.dispose(); m.dispose(); } for (const g of [...this.coarse.flat(), ...this.parts]) g.dispose(); this.mesh?.removeFromParent(); this.mesh?.dispose(); this.mesh = null; this.ready = false;
  }
}

/** Metres within which a plant that stands in woods wears real leaves: as far as the `many`th nearest, of all such kinds together. It is asked for
 *  anew with each 20 cm the eye moves, as the levels are, and whether a plant is in view does not count: nothing changes as one turns. */
class Nearest {
  private readonly eye = new THREE.Vector3(Infinity, 0, 0); private many = 0; private within = Infinity; private readonly far: number[] = [];
  reach(kinds: Iterable<Kind>, eye: THREE.Vector3, many: number, anew: boolean) {
    if (!anew && many === this.many && this.eye.distanceToSquared(eye) < 0.04) return this.within;
    this.eye.copy(eye); this.many = many; this.far.length = 0; for (const k of kinds) k.distances(eye, this.far);
    return (this.within = this.far.length <= many ? Infinity : many < 1 ? 0 : this.far.sort((a, b) => a - b)[Math.floor(many) - 1]);
  }
}

/** What growing may take of a frame, ms; behind the arrival card more. A `?shot` page grows at once. */
const GROW_MS = 4;
/** So long the shadows of both are drawn, while the programs for the new ones are linked. */
const SHADES_MS = 1500;
/** Then the crowns go by the kept shadow maps, over so many seconds, once these hold them and not the published ones; no longer than this after the change, ms. */
const BY_MAPS = 1.5, MAPS_MS = 20_000;

/** What woods wear is made once the page has done its own first work: so long after the ground holds its light, or, where none does, after the first picture. */
const CALM_MS = 1200, CALM_MOST_MS = 9000;
/** When the ground held its light, and when the first picture stood, ms. */
let lit = 0, stood = 0; void whenMarked('ground-light-whole').then(() => { lit = performance.now(); });
const calm = () => { if (!arrivalOver()) return false; const now = performance.now(); stood ||= now; return lit > 0 && now - lit > CALM_MS || now - stood > CALM_MOST_MS; };

/** One material each: near ones are drawn in one batch, far ones as copies, and a material that serves both changes its program at every draw. */
type Surfaces = Record<'patterned' | 'near' | 'far', THREE.MeshStandardMaterial>;
const surface = (name: string, plain = false) => Object.assign(new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.55, metalness: 0 }), { name, userData: { [GROWN]: true, ...(plain && { [GROWN_PLAIN]: true }) } });

export function grownPlants(): LookFrame {
  let kinds = new Map<string, Kind>(), seen = -1, wanted: readonly GrownKind[] | null = null, surfaces: Surfaces | null = null, seer: THREE.Camera | null = null, away: GrowAway | null = null; const sight = new Sight(), nearest = new Nearest();
  /** What is scattered is asked for again now and then, and at once when parts came or went: a wood that comes to rest in the
   *  next picture is drawn from a shared mesh, which is covered already. */
  let scattered: Scattered | null = null, due = 0, shared: THREE.Object3D | undefined;
  /** The change that is under way, the kinds in it, and since when their shadows are awaited. */
  let ahead: Ahead | null = null, turns: Turns | null = null, changing: Kind[] = [], shading = 0, settled = 0, began = false, /** One that came throws shadows at once. */ throws = false;
  const clear = () => { ahead?.dispose(); ahead = null; turns = null; changing = []; shading = settled = 0; surfaceUniforms.uPlantNew.value = 0; began = false; away?.dispose(); away = null; for (const k of kinds.values()) k.dispose(); kinds = new Map(); if (surfaces) for (const m of Object.values(surfaces)) m.dispose(); surfaces = null; seen = -1; wanted = null; foreseen = false; scattered?.dispose(); scattered = null; due = 0; shared = undefined; };
  /** Looked for through the whole scene once, not in every frame; again when it has left the scene. */
  let pools: THREE.Object3D | undefined;
  const instancerIn = (scene: THREE.Scene) => { let top: THREE.Object3D | null = pools ?? null; while (top && top !== scene) top = top.parent; if (!top) pools = scene.getObjectByName('entity-instances'); return pools?.userData.instancer as EntityInstancer | undefined; };
  const ruleOf = (def: Def | null) => typeof def?.name === 'string' ? wanted!.find((k) => lookMatches([k.of], { name: def.name } as THREE.Material, null)) : undefined;
  /** The kinds the world is about to place: workers begin on them now. */
  let foreseen = false;
  const foresee = (instancer: EntityInstancer) => {
    if (foreseen || !instancer.coming || !GrowAway.able) return; foreseen = true;
    for (const def of instancer.coming() as (Def | null)[]) { const rule = ruleOf(def), args = rule && !rule.woods && painted(def!.make?.args, coloursOf(def)); if (rule && shapesOf(args)) (away ??= new GrowAway()).begin(args, rule, LEVELS); }
    for (const rule of wanted!) if (rule.shapes && !rule.woods) (away ??= new GrowAway()).begin(ownPool(rule).def.make.args, rule, LEVELS);
  };
  /** Every pool of a kind that is to be grown, from the moment it holds a plant; and a while of growing. True: there is more to draw. */
  const tend = (instancer: EntityInstancer, shot: boolean, until: number) => {
    // those of woods are many and large: nothing of them is made before the page is calm
    const over = shot || calm(), may = (rule: GrownKind) => over || !rule.woods; if (over && !began) { began = true; seen = -1; }
    surfaces ??= { patterned: surface('grown'), near: surface('grown, plain', true), far: surface('grown, far', true) };
    if (seen !== instancer.revision) for (const pool of instancer.placed()) {
      if (kinds.has(pool.key) || !pool.slots.size) continue;
      const rule = ruleOf(pool.def as Def | null); if (rule && may(rule)) kinds.set(pool.key, new Kind(pool, rule, surfaces, shot || !GrowAway.able ? null : (away ??= new GrowAway()), sight, !shot && !!rule.woods));
    }
    if (seen !== instancer.revision) for (const rule of wanted!) if (rule.shapes && may(rule) && !kinds.has(ownKey(rule))) kinds.set(ownKey(rule), new Kind(ownPool(rule), rule, surfaces, shot || !GrowAway.able ? null : (away ??= new GrowAway()), sight, !shot && !!rule.woods));
    let fresh = false;
    // the largest first: it is the one a visitor would see change
    for (const k of [...kinds.values()].filter((k) => k.growing).sort((a, b) => instancer.radius(b.pool.key) - instancer.radius(a.pool.key))) { const had = k.mesh; if (k.step(until)) { fresh = true; throws ||= k.state === 'here'; } const { mesh } = k; if (mesh && !had) { instancer.group.add(mesh); if (!shot) k.linkFirst(mesh); } if (performance.now() >= until) break; }
    return fresh;
  };
  return {
    id: 'grown-plants', order: -20,
    start({ scene, record, shot, tier }) {
      const unask = lookProbe('__grownPlants', () => { const view = new THREE.Frustum(); if (seer) view.setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(seer.projectionMatrix, seer.matrixWorldInverse)); return [...kinds.values()].map((k) => k.tally(view)); });
      wanted = record.plants.kinds;
      const stop = shot || !wanted.length ? () => {} : behindCard('start', (until) => { const instancer = instancerIn(scene); if (!instancer || !wanted?.length) return; if (tier !== 'phone') foresee(instancer); if (tend(instancer, false, until)) seen = -1; });
      return () => { stop(); unask(); clear(); seer = null; const i = instancerIn(scene); if (i) i.revision++; };   // the kept sun shadow is drawn again
    },
    frame(ctx: LookFrameContext) {
      const { record: { plants }, scene, camera, renderer, light, shot, dt } = ctx;
      if (ctx.changed && wanted !== plants.kinds) { if (JSON.stringify(wanted) !== JSON.stringify(plants.kinds)) clear(); wanted = plants.kinds; }
      if (!plants.kinds.length) return;
      seer = camera;
      if (!shot && !began && !calm() && plants.kinds.every((k) => k.woods)) return;   // it costs nothing until then
      const instancer = instancerIn(scene); if (!instancer) return;
      const fresh = tend(instancer, shot, performance.now() + (shot ? Infinity : arrivalOver() ? GROW_MS : BEHIND_MS));
      if (--due < 0 || fresh || seen !== instancer.revision || (scattered && !scattered.still)) {
        due = 20; const world = scene.getObjectByName('entity-world'), taken = new Set<GrownKind>();
        shared = world?.children.find((o) => o.name === 'scatter pools');
        if (scattered && scattered.world !== world) { scattered.dispose(); scattered = null; }
        if (world) for (const k of kinds.values()) if (k.rule.also && !taken.has(k.rule)) { taken.add(k.rule); if (k.standIn((scattered ??= new Scattered(world)).meshes())) { instancer.revision++; due = 0; } }   // it may be moving still: looked at again in the next picture
      }
      const moved = seen !== instancer.revision;
      const ppu = renderer.domElement.clientHeight / (2 * Math.tan((camera.fov * Math.PI) / 360)) * (camera.zoom || 1);
      sight.aim(camera);
      let shown = false;
      // placed first: that may begin a wait for a program, and the published ones go only when there is none
      for (const k of kinds.values()) { if (moved || fresh) k.place(instancer, shot); if (k.cover((shared?.children ?? []) as THREE.InstancedMesh[])) shown = true; }
      const within = nearest.reach(kinds.values(), camera.position, plants.leafy, moved || fresh || shown);
      for (const k of kinds.values()) { if (arrivalOver()) k.letCopies(); k.levels(camera.position, ppu, plants.strayPx, within); k.look(); }
      if (!shot) {
        const now = performance.now();
        if (!turns && !changing.length) { const before = [...kinds.values()].filter((k) => k.state === 'before'); if (before.length && before.every((k) => k.ready) && !ahead) { const shape = before.find((k) => k.far)?.far; if (shape) ahead = new Ahead(shape, surfaces!.far, instancer.group, compileObject, now); }
          if (before.length && before.every((k) => k.able) && (!ahead || ahead.over(now))) { ahead?.dispose(); ahead = null; changing = before; surfaceUniforms.uPlantNew.value = 1; turns = new Turns(before.flatMap((k) => k.change(camera.position)).sort((a, b) => a.away - b.away).map((x) => x.one), now); for (const k of before) k.cover((shared?.children ?? []) as THREE.InstancedMesh[]); } }
        if (turns && !turns.step(now)) { turns = null; shading = now; for (const k of changing) k.shade(); instancer.revision++; }
        for (const k of changing) k.follow();
        if (shading && now - shading > SHADES_MS) { shading = 0; for (const k of changing) { k.settle(); k.cover((shared?.children ?? []) as THREE.InstancedMesh[]); } changing = []; settled = now; instancer.revision++; }
        // the page's near square is drawn anew within a moment, a town's map some seconds later
        const town = light.baked?.userData.townShadow as TownShadow | undefined, { uPlantNew } = surfaceUniforms;
        if (settled && (town ? town.since > settled : now - settled > 2 * BAKE_REVISION_MS) || settled && now - settled > MAPS_MS) { uPlantNew.value = Math.max(0, uPlantNew.value - Math.min(0.05, dt) / BY_MAPS); if (!uPlantNew.value) settled = 0; }
      }
      if (throws || shown) instancer.revision++; throws = false;   // shown: they were placed while their program was linked, so the kept shadows are still the published plants'
      if (arrivalOver()) away?.forget();
      seen = instancer.revision;
      const u = surfaceUniforms;
      u.uPlantSun.value.subVectors(light.sun.position, light.sun.target.position).normalize();
      u.uPlant.value.set(plants.through, plants.relief, plants.wax, plants.dust); u.uPlantDust.value.set(plants.dustColour); u.uPlantDustHigh.value = plants.dustHigh;
    },
  };
}
