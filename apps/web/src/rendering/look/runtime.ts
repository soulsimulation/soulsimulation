import type * as THREE from 'three';
import { arrivalOver, whenMarked } from '../../arrival-marks.ts';
import { beforeLink } from '../../gen-mesh/texture-budget.ts';
import type { StillShadow } from '../SunShadowCache.ts';
import { sceneFinish } from '../WorldLook.ts';
import { askLaid, FirstPicture, linkRest, plainly, type Whole } from './first-picture.ts';
import { askAhead } from './ask-ahead.ts';
import { BesidePicture } from './beside-picture.ts';
import { dressedByName, dressing, lookNextWanted } from './first-load.ts';
import { lookFrames, lookPatches, lookRegistryVersion, type LookFrame, type LookFrameContext, type LookPatch } from './registry.ts';
import { lookHookCurrent, lookWarn, releaseMaterial, setMaterialPatches } from './material-hooks.ts';
import { entryFor, resolveLook, type LookRecord, type LookValues, type WorldLookEntry } from './record.ts';
import { DEFAULT_LOOK, lookLayers } from './presets.ts';
import { drawsHalfFloat, ScenePasses } from './scene-passes.ts';
import type { LookTier } from './tiered.ts';
import { WORLD_LOOKS } from './worlds.ts';
import { drawnList, drawnLists, type DrawList } from './drawn-list.ts';

export type LookNextOptions = { worldId: string; tier: LookTier; search: string; renderer: THREE.WebGLRenderer; scene: THREE.Scene;
  /** False: this view has no look pass at all (`?look=flat`, an old world), and the look cannot be turned on. */
  available: boolean;
  /** True: the processor draws, there is no graphics card. The look then stays off as if the site had switched it off; `?look=next` still turns it on. */
  noCard?: boolean;
  /** What the page has decided (first-names.ts `lookHere`); without it the address and the world's entry decide. */
  on?: boolean;
  /** Where the page's first picture will be seen from, as soon as the world's records tell; null until then. */
  firstView?: () => THREE.Camera | null;
  worlds?: Readonly<Record<string, WorldLookEntry>> };
type Seen = { generation: number; undo: (() => void)[]; object: WeakRef<THREE.Object3D> | null };
type Running = { feature: LookFrame; undo: (() => void) | void; fresh: boolean };

/** So many frames after the cover belong to what comes into view in them: the light, which begins then too, would ask for a dozen programs in the
 *  same moment, and the page would wait behind all of them. */
const FIRST_FRAMES = 3;
/** Behind the cover, the first picture being whole: when nothing new has come for so long, nothing more is waited for. */
const QUIET_MS = 250;
/** And it stays at all only where the driver was so long at the first picture: there each new program is a stop. On a second visit none is, and the page
 *  opens as it always did. */
const HARD_MS = 1000;
/** What was left when the cover went is drawn along for so many frames, no longer. */
const LATER_FRAMES = 1800;

/** The look of one live view. While `on` is false the page asks nothing else of it. */
export class LookNext {
  on = false;
  record: LookRecord;
  private readonly options: LookNextOptions;
  /** The shared default, the preset and the world's own lines, as far as it has them (presets.ts). */
  private readonly layers: readonly LookValues[];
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
  private gathered = false;
  private readonly first = new FirstPicture(); private readonly beside: BesidePicture;
  private readonly passes: ScenePasses;
  /** Programs of things beside the first picture are still to come; and which arrival that is about. */
  private behind = false; /** Frames begun since the cover went; 0: it is up. */ private uncovered = 0; private arrival = 0;
  /** No frame of the world was drawn yet: it is being built, or stands and waits for its first data. What stands is dressed and asked for (ask-ahead.ts). */
  private unseen = false; private scans = 0;
  private halfFloat: boolean | null = null; private camera: THREE.Camera | null = null; private light: LookFrameContext['light'] | null = null;
  /** three makes a new one when a lost graphics context has come back. */
  private shadowPass: THREE.WebGLRenderer['shadowMap'] | null = null;

  constructor(options: LookNextOptions) {
    this.options = options; this.beside = this.first.beside = new BesidePicture(options.renderer, options.scene); this.passes = new ScenePasses(this.first, options.scene, this.beside);
    const world = (options.worlds ?? WORLD_LOOKS)[options.worldId];
    // a phone's list counts for the shared default and the preset too, or they would reach phones by the back door
    this.layers = lookLayers(world, options.worlds ? {} : DEFAULT_LOOK).map((layer) => entryFor(options.tier, { ...layer, phone: world?.phone }));
    this.record = resolveLook(options.tier, ...this.layers);
    this.set(options.on ?? lookNextWanted(options.search, world?.on === true));
  }

  /** Turn the look on or off in the running page. */
  set(on: boolean) {
    on = on && this.options.available;
    if (on === this.on) return;
    this.on = on;
    if (on) { beforeLink.ask = this.askLink; if (this.options.tier === 'full') this.first.attach(this.options.renderer); } else if (beforeLink.ask === this.askLink) beforeLink.ask = null;
    if (!on) { this.first.detach(); this.behind = this.unseen = false; this.arrival++; this.stopFeatures(); this.lists?.undo(); this.lists = this.drawn = null; }
    this.reevaluate();
    if (on) { this.scan(this.options.scene); this.askAhead(); }
  }
  private askAhead() {
    const { renderer, scene, tier, firstView } = this.options; if (!firstView || tier !== 'full' || arrivalOver() || !this.first.attach(renderer)) return;
    this.unseen = true; const mine = this.arrival, instead = (m: THREE.Material, o: THREE.Object3D) => { for (const f of this.features) if (f.ahead) try { const worn = f.ahead(m, o, { record: this.record, tier }); if (worn) return worn; } catch (e) { lookWarn(f.id, e); } return null; };
    const later = () => this.features.flatMap((f) => { try { return f.later?.({ record: this.record, tier }) ?? []; } catch (e) { lookWarn(f.id, e); return []; } });
    void askAhead({ renderer, scene, view: firstView, dress: (m, o) => this.meet(m, o), instead, later, round: () => this.scans, going: () => this.unseen && mine === this.arrival && !arrivalOver() }).catch((e: unknown) => lookWarn('ahead', e));
  }
  /** Lay values over the record (they add up; `null` drops them all) and apply them at once. */
  values(patch: LookValues | null): LookRecord {
    const overrides = patch ? [...this.overrides, patch] : [], record = resolveLook(this.options.tier, ...this.layers, ...overrides);
    this.overrides = overrides; this.record = record; this.recordChanged = true;
    this.reevaluate();
    return record;
  }

  /** Every material under `root`, now: before its programs are linked, so they are linked once, patched. In the whole scene the
   *  features go first: what they put there is among them. */
  scan(root: THREE.Object3D) {
    if (!this.on) return;
    if (root === this.options.scene) { this.scans++; this.beforeLink(); }
    root.traverse((o) => { const m = (o as THREE.Mesh).material; if (Array.isArray(m)) for (const one of m) this.meet(one, o); else if (m) this.meet(m, o); });
  }
  private readonly askLink = (root: THREE.Object3D) => { if (this.options.tier === 'full' && !arrivalOver()) return false; this.scan(root); return true; };
  private readonly dress = (root: THREE.Object3D) => this.scan(root);
  /** Behind a cover that does not wait yet: a first try, which only asks for the programs. The frames finish it. */
  private readonly ahead: Whole = (draw) => this.first.whole(draw);
  private beforeLink() {
    const { renderer, scene, tier, worldId } = this.options, ctx = { renderer, scene, tier, worldId, record: this.record, whole: arrivalOver() ? plainly : this.ahead };
    for (const f of this.features) if (f.beforeLink) try { const undo = f.beforeLink(ctx); if (undo) this.early.set(f.id, undo); } catch (e) { lookWarn(f.id, e); }
  }
  /** three keeps the scene's draw list under the number of renders that are open, and it never closes one that ended in an
   *  error: from then on the scene's list is the next one. So which it is, three says when it asks for it. */
  private watchLists() {
    this.drawn = null; const { renderer: { renderLists: of }, scene } = this.options; if (!this.on || !of || this.lists?.of === of) return;
    this.lists?.undo(); const get = of.get, undo = new Map<DrawList, () => void>();
    const mine: typeof get = (whose, depth) => {
      const list = get.call(of, whose, depth); if (whose !== scene || this.drawn) return list;
      drawnLists.set(scene, this.drawn = list);
      // three closes the list when it knows what is in view and before it draws any of it: whatever is new there is dressed for this very draw
      if (!undo.has(list) && list.finish) {
        const finish = list.finish, end = () => { finish(); this.gathered = true; try { this.gather(list); } catch (e) { lookWarn('list', e); } };
        list.finish = end; undo.set(list, () => { if (list.finish === end) list.finish = finish; });
      }
      if (depth > 0 && !this.told) { this.told = true; console.warn(`look: ${depth} render${depth > 1 ? 's' : ''} ended in an error and were never closed, the scene is drawn from three's list ${depth}`); }
      return list;
    };
    of.get = mine; this.lists = { of, undo: () => { if (of.get === mine) of.get = get; for (const one of undo.values()) one(); drawnLists.delete(scene); } };
  }
  /** After a draw: what was not looked at before it (a draw without `frame`) is patched for the next one. */
  collect() { if (!this.gathered) this.gather(this.drawn ?? drawnList(this.options.renderer, this.options.scene)); this.gathered = false; if (this.first.over(this.shadeAgain, this.shadeSettled, this.more)) this.linkRest(); }
  /** The first picture is whole. Is there anything out of it that was not drawn yet, or something of the look's own still to come? */
  private readonly more = () => {
    if (this.first.worked < HARD_MS) return false;
    const now = performance.now(), begins = !this.rested; this.rested = true; if (begins && this.camera) askLaid(this.options.renderer, this.options.scene, this.camera, (m, o) => this.meet(m, o)); // ahead of all else
    if (begins || this.beside.left || this.first.unfinished || this.features.some((f) => { try { return f.coming?.() === true; } catch (e) { lookWarn(f.id, e); return false; } })) this.quietAt = now;
    if (this.beside.shades) this.shadeAgain(false);
    return now - this.quietAt < QUIET_MS;
  };
  private quietAt = 0; /** The cover has stayed for what is out of the first picture. */ private rested = false;
  /** It does so now: the page keeps nothing from three that is out of the picture, and the time a frame takes says nothing. */
  get resting(): boolean { return this.first.resting; }
  /** The first picture lacks shadows, or nobody knows yet: the page draws them in the next frame, those of still things too when `anew` (SunShadowCache.ts). */
  private readonly shadeAgain = (anew: boolean) => {
    const still = this.light?.baked?.userData; this.options.renderer.shadowMap.needsUpdate = true;
    if (anew && still) still.stillChanged = ((still.stillChanged as number | undefined) ?? 0) + 1;
  };
  private readonly shadeSettled = () => (this.light?.baked?.userData.stillShadow as StillShadow | undefined)?.settled !== false;
  /** Before the page's first frame, its cover still up. True: the frames ask for their programs themselves, only for what is in view,
   *  and nothing is held up for one; `waiting` ends with the first whole picture. False: link the scene as ever. */
  asksItself(): boolean {
    if (!this.on || this.options.tier !== 'full' || arrivalOver() || sceneFinish.get(this.options.scene) !== this.passes || !this.first.start()) return false;
    this.shadeAgain(false); this.uncovered = 0; this.rested = false; return this.behind = true;
  }
  get waiting(): boolean { return this.first.waiting; }
  /** After `frame`: leave this one undrawn, the graphics card is still busy behind the cover. */
  rest(): boolean { return this.first.rest(); }
  private linkRest() {
    const mine = ++this.arrival, { renderer, scene } = this.options, current = () => this.on && mine === this.arrival, done = () => { if (current()) this.behind = false; };
    // what comes into view with the first frames holds the page until it is there: nothing is asked for in front of it
    void whenMarked('card-done').then(async () => { this.uncovered = 1; while (current() && this.uncovered <= FIRST_FRAMES) await new Promise((r) => { setTimeout(r, 16); }); if (current() && this.camera) return linkRest(renderer, scene, this.camera, (m, o) => this.meet(m, o), current, () => this.first.unfinished); }).then(done, (e: unknown) => { lookWarn('rest', e); done(); });
  }
  /** The renderer's own list of what it draws names every material in use, whether it was loaded, cloned, instanced or merged into a batch. */
  private gather(list: DrawList) {
    if (this.registry !== lookRegistryVersion()) this.reevaluate();
    let last: THREE.Material | null = null;
    for (const items of [list.opaque, list.transmissive, list.transparent]) for (const { material, object } of items) if (material !== last) { last = material; this.meet(material, object); }
  }
  /** Before a draw: the registered features, in order. One that throws is dropped, not the frame. */
  frame(now: Omit<LookFrameContext, 'renderer' | 'scene' | 'record' | 'tier' | 'worldId' | 'changed' | 'dress' | 'early' | 'whole' | 'roughly'>) {
    if (this.unseen) { this.unseen = false; this.generation++; } // some patches go by what came to a thing later: all are looked at as if for the first time
    const { renderer, scene, tier, worldId } = this.options, ctx: LookFrameContext = { ...now, renderer, scene, tier, worldId, record: this.record, changed: false, dress: this.dress, early: this.behind && this.uncovered <= FIRST_FRAMES && !this.rested, roughly: !now.shot && this.behind && (this.uncovered > FIRST_FRAMES || this.rested) ? this.first.roughly : null, whole: now.shot ? plainly : this.first.whole };
    if (this.uncovered) this.uncovered++; this.camera = now.camera; this.light = now.light; this.first.goesOn = this.rested && this.uncovered > FIRST_FRAMES && this.uncovered < LATER_FRAMES && this.beside.left; this.first.frame();
    this.startOver();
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
  /** #10675: what the features drew for themselves went with a lost context, and three can't bring back a picture that has no
   *  source. They let go of all of it and begin as on the first day; every program is linked anew after a loss in any case. */
  private startOver() {
    const { shadowMap } = this.options.renderer, lost = this.on && this.shadowPass !== null && this.shadowPass !== shadowMap;
    this.shadowPass = shadowMap; if (lost) { this.set(false); this.set(true); }
  }
  dispose() {
    this.set(false);
    for (const ref of this.refs) { const m = ref.deref(); if (m) releaseMaterial(m); }
    this.refs = []; this.passes.dispose();
  }

  private stopFeatures() { for (const r of [...this.running.values()].reverse()) undoAll([r.undo]); this.running.clear(); undoAll([...this.early.values()].reverse()); this.early.clear(); }
  private reevaluate() {
    this.registry = lookRegistryVersion(); this.patches = lookPatches(); this.features = lookFrames(); this.generation++; this.tellBatcher();
    this.choosePasses();
    this.refs = this.refs.filter((ref) => { const m = ref.deref(); if (m) this.meet(m, null); return !!m; });
  }
  /** The batcher asks (../StaticBatchOwner.ts), in the running page only what is on; phones merge as they always did. */
  private tellBatcher() {
    const { scene, tier } = this.options;
    if (!this.on || tier === 'phone') { if (dressedByName.delete(scene)) dressing.count++; return; }
    dressedByName.set(scene, this.dresses); dressing.count++;
  }
  /** What `dresses` has said. By the thing, for two that share a material may have different names. */
  private readonly asked = new WeakMap<THREE.Object3D, { material: THREE.Material; generation: number; yes: boolean }>();
  private readonly dresses = (material: THREE.Material, object: THREE.Object3D): boolean => {
    const { record, generation } = this, known = this.asked.get(object); if (known && known.material === material && known.generation === generation) return known.yes;
    const yes = this.patches.some((p) => { try { return p.named === true && p.applies(material, object, record, this.options.tier); } catch { return false; } });
    this.asked.set(object, { material, generation, yes }); return yes;
  };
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
