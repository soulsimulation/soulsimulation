import type * as THREE from 'three';
import { Vector3 } from 'three';
import { compileObject, waitForPrograms } from '../../gen-mesh/texture-budget.ts';
import { sceneFinish } from '../WorldLook.ts';
import { lookNextWanted } from './first-load.ts';
import { lookFrames, lookPatches, lookRegistryVersion, type LookFrame, type LookFrameContext, type LookPatch } from './registry.ts';
import { lookHookCurrent, lookWarn, releaseMaterial, setMaterialPatches } from './material-hooks.ts';
import { resolveLook, type LookRecord, type LookValues, type WorldLookEntry } from './record.ts';
import { drawsHalfFloat, ScenePasses } from './scene-passes.ts';
import type { LookTier } from './tiered.ts';
import { arrivalOver, whenMarked } from '../../arrival-marks.ts';
import { Unhurried, type When } from './unhurried.ts';
import { WORLD_LOOKS } from './worlds.ts';

export type LookNextOptions = { worldId: string; tier: LookTier; search: string; renderer: THREE.WebGLRenderer; scene: THREE.Scene;
  /** False: this view has no look pass at all (`?look=flat`, an old world), and the look cannot be turned on. */
  available: boolean;
  worlds?: Readonly<Record<string, WorldLookEntry>> };
type Seen = { generation: number; undo: (() => void)[]; object: WeakRef<THREE.Object3D> | null };
type Running = { feature: LookFrame; undo: (() => void) | void; fresh: boolean };

/** The look of one live view. While `on` is false the page asks nothing else of it. */
export class LookNext {
  on = false;
  record: LookRecord;
  private readonly options: LookNextOptions;
  private readonly world: WorldLookEntry;
  private overrides: LookValues[] = [];
  private patches: readonly LookPatch[] = [];
  private features: readonly LookFrame[] = [];
  private registry = -1;
  private generation = 0;
  private readonly seen = new WeakMap<THREE.Material, Seen>();
  /** Every material looked at while on, so switching reaches those out of view; weak, for a view may outlive many. */
  private refs: WeakRef<THREE.Material>[] = [];
  private pruneAt = 1024;
  private running = new Map<string, Running>();
  /** The undo of what was done before the first link, by feature. */
  private readonly early = new Map<string, () => void>();
  private recordChanged = false;
  private readonly unhurried = new Unhurried();
  private readonly passes: ScenePasses;
  /** The first picture is not whole yet: programs it needs are still being linked beside the page. The page's cover stays till then. */
  waiting = false;
  private waitedFrom = 0; private rest = 0; /** All that was left to ask for is there; and when the first picture was. The look's own pictures begin later, so it goes on for a while. */ private rested = false; private shownAt = 0; private readonly eye = new Vector3();
  private halfFloat: boolean | null = null;
  private list: { list: DrawList; undo: () => void } | null = null;
  private gathered = false;

  constructor(options: LookNextOptions) {
    this.options = options;
    this.world = (options.worlds ?? WORLD_LOOKS)[options.worldId] ?? {};
    this.record = resolveLook(options.tier, this.world);
    this.passes = new ScenePasses(options.scene, this.unhurried);
    this.set(lookNextWanted(options.search, this.world.on === true));
  }

  /** Turn the look on or off in the running page. */
  set(on: boolean) {
    on = on && this.options.available;
    if (on === this.on) return;
    this.on = on;
    if (!on) { this.stopFeatures(); this.list?.undo(); this.list = null; this.hurry(); }
    this.reevaluate();
    if (on) this.scan(this.options.scene);
  }
  /** Lay values over the record (they add up; `null` drops them all) and apply them at once. */
  values(patch: LookValues | null): LookRecord {
    const overrides = patch ? [...this.overrides, patch] : [], record = resolveLook(this.options.tier, this.world, ...overrides);
    this.overrides = overrides; this.record = record; this.recordChanged = true;
    this.reevaluate();
    return record;
  }

  /** Every material under `root`, now: before its programs are linked, so they are linked once, patched. In the whole scene the
   *  features go first: what they put there is among them. */
  scan(root: THREE.Object3D) {
    if (!this.on) return;
    if (root === this.options.scene) this.beforeLink();
    root.traverse((o) => { const m = (o as THREE.Mesh).material; if (Array.isArray(m)) for (const one of m) this.visit(one, o); else if (m) this.visit(m, o); });
  }
  private beforeLink() {
    const { renderer, scene, tier, worldId } = this.options, ctx = { renderer, scene, tier, worldId, record: this.record };
    for (const f of this.features) if (f.beforeLink) try { const undo = f.beforeLink(ctx); if (undo) this.early.set(f.id, undo); } catch (e) { lookWarn(f.id, e); }
  }
  private readonly link = (root: THREE.Object3D) => { this.scan(root); return compileObject(root); };
  private readonly whole = (draw: () => void, when?: When) => this.unhurried.whole(draw, when);
  /** The renderer's own list of what it draws names every material in use, whether it was loaded, cloned, instanced or merged into
   *  a batch. three closes that list when it knows what is in view and before it draws any of it: there new ones are patched, so
   *  that a program is linked once, with the look's patches, and not first without them. The list is the scene's as long as the
   *  renderer keeps it. */
  private gatherFirst() {
    const list = this.options.renderer.renderLists.get(this.options.scene, 0) as DrawList;
    if (this.on && this.list?.list === list) return;
    this.list?.undo(); this.list = null; if (!this.on || !list.finish) return;
    const finish = list.finish, mine = () => { finish(); this.gathered = true; try { this.gather(list); } catch (e) { lookWarn('list', e); } };
    list.finish = mine; this.list = { list, undo: () => { if (list.finish === mine) list.finish = finish; } };
  }
  /** After a draw: what was not looked at before it (a draw without `frame`) is patched for the next one. */
  collect() { if (!this.gathered) this.gather(this.options.renderer.renderLists.get(this.options.scene, 0)); this.gathered = false; if (this.waiting) this.arrive(); else if (this.unhurried.on) { this.unhurried.count(); if (this.rested && performance.now() - this.shownAt > LONGEST_MS) this.unhurried.stop(); } }

  /** Before the page's first picture, its cover still up. True: the frames ask for the programs themselves, each draw for its own, and
   *  nothing is held up for one; nobody need link the whole scene first, and `waiting` ends with the first whole picture. What is
   *  not in it is asked for once the cover is gone. False: link the scene as ever. */
  asksItself(): boolean {
    if (!this.on || this.options.tier !== 'full' || arrivalOver() || sceneFinish.get(this.options.scene) !== this.passes || !this.unhurried.start(this.options.renderer)) return false;
    this.waitedFrom = 0; return this.waiting = true;
  }
  private arrive() {
    const now = performance.now(); this.waitedFrom ||= now;
    const left = this.unhurried.count();
    if (left) { if (now - this.waitedFrom > LONGEST_MS) { this.unhurried.stop(); console.warn(`look: ${left} draws of the first picture had no program after ${LONGEST_MS / 1000} s, the page waits for them now`); } return; } // the next frame is whole
    this.waiting = this.rested = false; this.shownAt = now; if (!this.unhurried.on) return;
    const late = new Set<THREE.Material>(), things = new WeakSet<THREE.Object3D>(), turn = ++this.rest; this.unhurried.watched(late, things);
    void whenMarked('card-done').then(() => this.askRest(late, things, () => turn === this.rest && this.on));
  }
  /** Everything of the scene that no picture has shown yet: its programs are asked for, the nearest first, a few in a turn, and it is
   *  drawn once they are there. What is hidden may be there to take the place of something seen: it is asked for, last, and never left out. */
  private async askRest(late: Set<THREE.Material>, things: WeakSet<THREE.Object3D>, current: () => boolean) {
    if (!current()) return;
    const { scene, renderer } = this.options, eye = this.eye, todo = new Map<string, { material: THREE.Material; object: THREE.Object3D; away: number }>();
    const look = (o: THREE.Object3D, seen: boolean) => {
      seen &&= o.visible; const m = (o as THREE.Mesh).material;
      // a thing beside the picture may need another program for the very material something in it wears: a pane that floats and one that stands
      if (m && !this.unhurried.showed(o)) { const away = seen ? awayFrom(o, eye) : Infinity, kind = kindOf(o); if (seen) things.add(o); for (const material of Array.isArray(m) ? m : [m]) { if (this.unhurried.wore(material) && !(seen && drawable(o))) continue; const key = material.uuid + kind, had = todo.get(key); if (!had || away < had.away) todo.set(key, { material, object: o, away }); } }
      for (const c of o.children) look(c, seen);
    };
    look(scene, true);
    const all = [...todo.values()].sort((a, b) => a.away - b.away); for (const { material, away } of all) if (away < Infinity && !this.unhurried.wore(material)) late.add(material);
    for (let i = 0; i < all.length;) {
      await new Promise((r) => { setTimeout(r, REST_MS); }); if (!current()) return; if (this.unhurried.busy) continue;
      for (const from = performance.now(); i < all.length && performance.now() - from < ASK_MS; i++) { const { material, object } = all[i]!; this.visit(material, object); void compileObject(Object.create(object, { children: { value: [] } }) as THREE.Object3D); } // it alone, without what hangs on it
    }
    await waitForPrograms(renderer, new Set(all.map((a) => a.material)), current, LONGEST_MS); if (current()) this.rested = true;
  }
  private hurry() { this.waiting = false; this.rest++; this.unhurried.stop(); }
  private gather(list: DrawList) {
    if (this.registry !== lookRegistryVersion()) this.reevaluate();
    let last: THREE.Material | null = null;
    for (const items of [list.opaque, list.transmissive, list.transparent]) for (const { material, object } of items) if (material !== last) { last = material; this.visit(material, object); }
  }
  /** Before a draw: the registered features, in order. One that throws is dropped, not the frame. */
  frame(now: Omit<LookFrameContext, 'renderer' | 'scene' | 'record' | 'tier' | 'worldId' | 'changed' | 'link' | 'whole'>) {
    const { renderer, scene, tier, worldId } = this.options, ctx: LookFrameContext = { ...now, renderer, scene, tier, worldId, record: this.record, changed: false, link: this.link, whole: this.whole };
    this.gatherFirst(); if (this.unhurried.on) this.eye.setFromMatrixPosition(now.camera.matrixWorld);
    if (this.registry !== lookRegistryVersion()) this.reevaluate();
    const changed = this.recordChanged;
    for (const feature of this.features) {
      let r = this.running.get(feature.id);
      try {
        if (!r) { this.running.set(feature.id, r = { feature, undo: undefined, fresh: true }); ctx.changed = true; r.undo = feature.start?.(ctx); }
        else if (r.feature !== feature) continue;
        ctx.changed = r.fresh || this.recordChanged; r.fresh = false;
        r.feature.frame?.(ctx);
      } catch (e) { lookWarn(feature.id, e); if (r) { undoAll([r.undo]); r.undo = undefined; r.feature = DROPPED; } }
    }
    this.recordChanged = false;
    ctx.changed = changed; this.passes.frame(ctx);
  }
  dispose() {
    this.set(false);
    for (const ref of this.refs) { const m = ref.deref(); if (m) releaseMaterial(m); }
    this.refs = []; this.passes.dispose();
  }

  private stopFeatures() { for (const r of [...this.running.values()].reverse()) undoAll([r.undo]); this.running.clear(); undoAll([...this.early.values()].reverse()); this.early.clear(); }
  private reevaluate() {
    this.registry = lookRegistryVersion(); this.patches = lookPatches(); this.features = lookFrames(); this.generation++;
    this.choosePasses();
    this.refs = this.refs.filter((ref) => { const m = ref.deref(); if (m) this.visit(m, null); return !!m; });
  }
  /** With a pass to run, WorldLook.ts hands the drawn scene over; without one it draws as if there were none. */
  private choosePasses() {
    const { scene, renderer, tier } = this.options;
    if (this.on && this.passes.choose(this.record, tier) && (this.halfFloat ??= drawsHalfFloat(renderer))) sceneFinish.set(scene, this.passes);
    else { sceneFinish.delete(scene); if (!this.on) this.passes.stopAll(); }
  }
  private visit(material: THREE.Material, object: THREE.Object3D | null) {
    let seen = this.seen.get(material);
    if (seen && seen.generation === this.generation && lookHookCurrent(material)) return;
    if (!seen) {
      this.seen.set(material, seen = { generation: 0, undo: [], object: object && new WeakRef(object) });
      if (this.refs.length >= this.pruneAt) { this.refs = this.refs.filter((r) => r.deref()); this.pruneAt = Math.max(1024, this.refs.length * 2); }
      this.refs.push(new WeakRef(material));
    }
    const { tier } = this.options, record = this.record, on = object ?? seen.object?.deref() ?? null, sameRecord = seen.generation === this.generation;
    seen.generation = this.generation;
    const mine = !this.on ? [] : this.patches.filter((p) => { try { return p.applies(material, on, record, tier); } catch (e) { lookWarn(p.id, e); return false; } });
    if (!sameRecord) {
      const had = seen.undo.length > 0;
      undoAll(seen.undo.reverse()); seen.undo = [];
      for (const p of mine) if (p.enter) try { const undo = p.enter(material, on, { material, record, tier }); if (undo) seen.undo.push(undo); } catch (e) { lookWarn(p.id, e); }
      if (had || seen.undo.length) material.needsUpdate = true;
    }
    setMaterialPatches(material, mine.filter((p) => p.patch || p.uniforms), { record, tier });
  }
}
/** How long the cover may stay for programs, how long a turn asks for the rest, and what the page has to itself between two; ms. */
const LONGEST_MS = 20_000, ASK_MS = 3, REST_MS = 16;
/** Metres from the eye to the nearest of it. */
function awayFrom(o: THREE.Object3D, eye: THREE.Vector3): number {
  const ball = (o as THREE.InstancedMesh).boundingSphere ?? (o as THREE.Mesh).geometry?.boundingSphere; if (!ball) return 0;
  const e = o.matrixWorld.elements; return Math.max(0, at.copy(ball.center).applyMatrix4(o.matrixWorld).distanceTo(eye) - ball.radius * Math.hypot(e[0], e[1], e[2]));
}
const at = new Vector3();
/** Not one that only stands for something: what moves is drawn as copies, and its own mesh is in no picture (MotionInstancer.ts). */
const drawable = (o: THREE.Object3D) => (o.layers.mask & 1) !== 0 && !(((o as THREE.InstancedMesh).boundingSphere?.radius ?? 0) < 0);
/** What makes three write another program for one material: how the thing is drawn, and what its shape brings along. */
function kindOf(o: THREE.Object3D): string {
  const { isInstancedMesh, instanceColor, morphTexture, isBatchedMesh, _colorsTexture, isSkinnedMesh, geometry } = o as THREE.InstancedMesh & { isBatchedMesh?: boolean; _colorsTexture?: unknown; isSkinnedMesh?: boolean }, a = geometry?.attributes ?? {};
  return `|${[isInstancedMesh, instanceColor, morphTexture, isBatchedMesh, _colorsTexture, isSkinnedMesh].map((x) => x ? 1 : 0).join('')}|${a.color?.itemSize ?? 0}${a.normal ? 1 : 0}${a.tangent ? 1 : 0}${a.uv ? 1 : 0}${a.uv1 ? 1 : 0}`;
}
type DrawList = ReturnType<THREE.WebGLRenderer['renderLists']['get']>;
const DROPPED: LookFrame = { id: 'dropped' };
function undoAll(all: readonly ((() => void) | void)[]) { for (const undo of all) if (undo) try { undo(); } catch (e) { console.warn('look: undo', e); } }
