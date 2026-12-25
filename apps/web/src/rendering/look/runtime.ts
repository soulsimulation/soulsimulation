import type * as THREE from 'three';
import { sceneFinish } from '../WorldLook.ts';
import { lookNextWanted } from './first-load.ts';
import { lookFrames, lookPatches, lookProbe, lookRegistryVersion, type LookFrame, type LookFrameContext, type LookPatch } from './registry.ts';
import { lookHookCurrent, lookWarn, releaseMaterial, setMaterialPatches } from './material-hooks.ts';
import { resolveLook, type LookRecord, type LookValues, type WorldLookEntry } from './record.ts';
import { LookLevel, type PageDials } from './level.ts';
import { drawsHalfFloat, ScenePasses } from './scene-passes.ts';
import type { LookTier } from './tiered.ts';
import { WORLD_LOOKS } from './worlds.ts';
import { drawnList, drawnLists, type DrawList } from './drawn-list.ts';

export type LookNextOptions = { worldId: string; tier: LookTier; search: string; renderer: THREE.WebGLRenderer; scene: THREE.Scene;
  /** False: this view has no look pass at all (`?look=flat`, an old world), and the look cannot be turned on. */
  available: boolean;
  /** What the middle level may turn down in the page itself (level.ts). */
  page?: PageDials;
  worlds?: Readonly<Record<string, WorldLookEntry>> };
type Seen = { generation: number; undo: (() => void)[]; object: WeakRef<THREE.Object3D> | null };
type Running = { feature: LookFrame; undo: (() => void) | void; fresh: boolean };

/** The look of one live view. While `on` is false the page asks nothing else of it. */
export class LookNext {
  on = false;
  record: LookRecord;
  /** How much of the look this computer has given up, and how it finds that out. */
  readonly level: LookLevel;
  private unask: (() => void) | null = null;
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
  /** three's keeper of draw lists, watched while the look is on; and the scene's list of this frame. */
  private lists: { of: THREE.WebGLRenderer['renderLists']; undo: () => void } | null = null;
  private drawn: DrawList | null = null; private told = false;
  private readonly passes = new ScenePasses();
  private halfFloat: boolean | null = null;

  constructor(options: LookNextOptions) {
    this.options = options;
    this.world = (options.worlds ?? WORLD_LOOKS)[options.worldId] ?? {};
    this.record = resolveLook(options.tier, this.world);
    this.level = new LookLevel({ search: options.search, world: options.worldId, full: options.tier === 'full', page: options.page });
    this.passes.without = this.level.without;
    this.set(lookNextWanted(options.search, this.world.on === true));
  }

  /** Turn the look on or off in the running page. */
  set(on: boolean) {
    on = on && this.options.available;
    if (on === this.on) return;
    this.on = on;
    if (on) { this.record = resolveLook(this.options.tier, this.world, ...this.overrides); this.level.dress(this.record); this.unask = lookProbe('__lookLevel', () => ({ taken: this.level.taken, steps: this.level.steps })); }
    else { this.unask?.(); this.unask = null; this.level.leave(); this.stopFeatures(); this.lists?.undo(); this.lists = this.drawn = null; }
    this.reevaluate();
    if (on) this.scan(this.options.scene);
  }
  /** Lay values over the record (they add up; `null` drops them all) and apply them at once. */
  values(patch: LookValues | null): LookRecord {
    const overrides = patch ? [...this.overrides, patch] : [], record = resolveLook(this.options.tier, this.world, ...overrides);
    this.overrides = overrides; this.record = record; this.recordChanged = true; if (this.on) this.level.dress(record);
    this.reevaluate();
    return record;
  }

  /** The middle level's first `taken` steps, for the pictures. */
  steps(taken: number) { this.level.to(taken); this.values({}); }

  /** Every material under `root`, now: before its programs are linked, so they are linked once, patched. In the whole scene the
   *  features go first: what they put there is among them. */
  scan(root: THREE.Object3D) {
    if (!this.on) return;
    if (root === this.options.scene) this.beforeLink();
    root.traverse((o) => { const m = (o as THREE.Mesh).material; if (Array.isArray(m)) for (const one of m) this.meet(one, o); else if (m) this.meet(m, o); });
  }
  private beforeLink() {
    const { renderer, scene, tier, worldId } = this.options, ctx = { renderer, scene, tier, worldId, record: this.record };
    for (const f of this.features) if (f.beforeLink) try { const undo = f.beforeLink(ctx); if (undo) this.early.set(f.id, undo); } catch (e) { lookWarn(f.id, e); }
  }
  /** three keeps the scene's draw list under the number of renders that are open, and it never closes one that ended in an
   *  error: from then on the scene's list is the next one. So which it is, three says when it asks for it. */
  private watchLists() {
    this.drawn = null; const { renderer: { renderLists: of }, scene } = this.options; if (!this.on || !of || this.lists?.of === of) return;
    this.lists?.undo(); const get = of.get;
    const mine: typeof get = (whose, depth) => {
      const list = get.call(of, whose, depth); if (whose !== scene || this.drawn) return list;
      drawnLists.set(scene, this.drawn = list);
      if (depth > 0 && !this.told) { this.told = true; console.warn(`look: ${depth} render${depth > 1 ? 's' : ''} ended in an error and were never closed, the scene is drawn from three's list ${depth}`); }
      return list;
    };
    of.get = mine; this.lists = { of, undo: () => { if (of.get === mine) of.get = get; drawnLists.delete(scene); } };
  }
  /** After a draw: the renderer's own list of what it just drew names every material in use, whether it was loaded,
   *  cloned, instanced or merged into a batch. New ones are patched for the next frame. */
  collect() {
    if (this.registry !== lookRegistryVersion()) this.reevaluate();
    const list = this.drawn ?? drawnList(this.options.renderer, this.options.scene);
    let last: THREE.Material | null = null;
    for (const items of [list.opaque, list.transmissive, list.transparent]) for (const { material, object } of items) if (material !== last) { last = material; this.meet(material, object); }
  }
  /** Before a draw: the registered features, in order. One that throws is dropped, not the frame. */
  frame({ stands, ...now }: Omit<LookFrameContext, 'renderer' | 'scene' | 'record' | 'tier' | 'worldId' | 'changed'> & { /** The world is there, and this is the page's own view of it: its pictures may be timed. */ stands?: boolean }) {
    this.level.frame(performance.now(), stands === true);
    const { renderer, scene, tier, worldId } = this.options, ctx: LookFrameContext = { ...now, renderer, scene, tier, worldId, record: this.record, changed: false };
    this.watchLists();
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
    this.refs = this.refs.filter((ref) => { const m = ref.deref(); if (m) this.meet(m, null); return !!m; });
  }
  /** With a pass to run, WorldLook.ts hands the drawn scene over; without one it draws as if there were none. */
  private choosePasses() {
    const { scene, renderer, tier } = this.options;
    if (this.on && this.passes.choose(this.record, tier) && (this.halfFloat ??= drawsHalfFloat(renderer))) sceneFinish.set(scene, this.passes);
    else { sceneFinish.delete(scene); if (!this.on) this.passes.stopAll(); }
  }
  /** One that cannot be dressed is left as it is, and said once by its name: the others get theirs. */
  private meet(material: THREE.Material, object: THREE.Object3D | null) {
    try { this.visit(material, object); } catch (e) { lookWarn(`material '${material?.name || object?.name || material?.type}'`, e); }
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
const DROPPED: LookFrame = { id: 'dropped' };
function undoAll(all: readonly ((() => void) | void)[]) { for (const undo of all) if (undo) try { undo(); } catch (e) { console.warn('look: undo', e); } }
