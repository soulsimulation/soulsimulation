/** The part of the look every visitor downloads (#9589): is it wanted, how its code is fetched, and what the batcher reads.
 *  Everything else in this folder comes with `import('./runtime.ts')`, in a chunk of its own, when the look is wanted.
 *  So page code outside this folder imports values from this file only (types from anywhere), and this file imports none. */
import type * as THREE from 'three';
import type { LookRecord, LookValues } from './record.ts';
import type { LookNext, LookNextOptions } from './runtime.ts';

/** Worlds whose look is on for everyone who opens them without `?look=`: those with `on: true` in worlds.ts, named here too
 *  because the page must know before it has that file. look.test.ts holds the two together. */
export const LOOK_ON: ReadonlySet<string> = new Set<string>();

/** `?look=next` on, `?look=off` (or `flat`, which also drops today's look pass) off, whatever the world says; else its default. */
export function lookNextWanted(search: string, worldDefault: boolean): boolean {
  const ask = new URLSearchParams(search).get('look');
  return ask === 'next' ? true : ask === 'off' || ask === 'flat' ? false : worldDefault;
}

/** By world, the things that may be drawn from many files (`detail.many` in worlds.ts). Named here too, because the page must
 *  know before it asks for their own. look.test.ts holds the two together. */
export const LOOK_MANY: ReadonlyMap<string, readonly string[]> = new Map();
/** Such a thing as it was built (gen-mesh/mesh.mesh.ts): its own model comes into `own` when `load` is called. */
export type OwnModel = { name: string; entity: string; file: string; holder: THREE.Object3D; own: THREE.Object3D; load(): Promise<unknown>;
  asked?: Promise<unknown>; loaded?: boolean; timer?: ReturnType<typeof setTimeout> };
/** By entity, as built last. */
export const ownModels = new Map<string, OwnModel>();
/** The own file waits this long to hear whether others are drawn in its place; ms. */
const HOLD_MS = 10_000;
/** This page's world. `hold`: own files wait. A layer may be built before its view is there (early-layer.ts): the page's own word then. */
const many = { names: null as readonly string[] | null, hold: false };
export function manyIn(world: string, wanted: boolean) { many.names = LOOK_MANY.get(world) ?? []; many.hold = wanted && !!many.names.length; if (!many.hold) for (const o of ownModels.values()) letOwn(o); }
function manyNames(): readonly string[] {
  if (!many.names && LOOK_MANY.size && typeof window !== 'undefined') {
    const world = (window as unknown as { __simConfig?: { worldId?: string } }).__simConfig?.worldId, { search } = location;
    if (world) manyIn(world, !new URLSearchParams(search).has('shot') && lookNextWanted(search, LOOK_ON.has(world)));
  }
  return many.names ?? [];
}
export const mayBeMany = (name: string) => manyNames().includes(name);
/** The things whose own files are not to be asked for ahead of the look's word. */
export const waitingThings = () => manyNames().filter(() => many.hold);
export function holdOwn(hold: boolean) { many.hold = hold; }
/** Loads a thing's own model, once. */
export const askOwn = (o: OwnModel) => o.asked ??= o.load().then(() => { o.loaded = true; });
/** Draws the thing by its own model, as soon as that is there. */
export function letOwn(o: OwnModel) { clearTimeout(o.timer); if (!o.own.parent) o.holder.add(o.own); return askOwn(o); }
/** A new one: it is let at once, or waits for the look (many-files.ts). */
export function addOwn(o: OwnModel) { ownModels.set(o.entity, o); if (many.hold) o.timer = setTimeout(() => void letOwn(o), HOLD_MS); else void letOwn(o); }

/** One live view's look, there or not. `look` is null while nobody wants it, until its code is here, and if that fails. */
export class LookSwitch {
  look: LookNext | null = null;
  private coming: Promise<LookNext | null> | null = null;
  private closed = false;
  private readonly options: LookNextOptions;
  private readonly load: () => Promise<{ LookNext: typeof LookNext }>;
  constructor(options: LookNextOptions, load: () => Promise<{ LookNext: typeof LookNext }> = () => import('./runtime.ts')) {
    this.options = options; this.load = load;
    const wanted = options.available && lookNextWanted(options.search, LOOK_ON.has(options.worldId));
    manyIn(options.worldId, wanted && !new URLSearchParams(options.search).has('shot'));
    if (wanted) void this.fetch();
  }
  /** Asked for once. Whatever goes wrong, the page goes on without the look and says so once. */
  private fetch(): Promise<LookNext | null> {
    return this.coming ??= this.load().then((m) => this.closed ? null : this.look = new m.LookNext(this.options))
      .catch((e: unknown) => { console.warn('look: it did not load, the page goes on without it:', e); holdOwn(false); for (const o of ownModels.values()) void letOwn(o); return null; });
  }
  /** Before the scene's first link: patches its materials, so that each program is linked once. Waits for the look's code if
   *  it is on its way, `patience` ms at most; if it comes later still, the look starts then. */
  async scan(scene: THREE.Object3D, patience = 3000) {
    if (this.coming && !this.look) {
      let timer: ReturnType<typeof setTimeout> | undefined;
      await Promise.race([this.coming, new Promise((r) => { timer = setTimeout(r, patience); })]); clearTimeout(timer);
    }
    this.look?.scan(scene);
  }
  dispose() { this.closed = true; this.look?.dispose(); this.look = null; for (const o of ownModels.values()) clearTimeout(o.timer); ownModels.clear(); }

  /** What a `?shot` page offers the proof tool as `window.__soulsLookNext`: off against on, and value against value, in one
   *  page. Both calls fetch the look's code first if need be: wait for their promise. `record` is null until then. */
  probe() {
    const at = () => this.look;
    return {
      get on() { return at()?.on === true; }, get record(): LookRecord | null { return at()?.record ?? null; },
      set: async (on: boolean) => { (this.look ?? (on || this.coming ? await this.fetch() : null))?.set(on); },
      values: async (patch: LookValues | null) => (this.look ?? await this.fetch())?.values(patch) ?? null,
    };
  }
}

/** Hour of day of a naive world datetime ('2026-06-21T16:40:00' → 16.67), or null. */
export function hourOfDay(clock: string | null): number | null {
  const m = clock && /T(\d\d):(\d\d)(?::(\d\d))?/.exec(clock);
  return m ? Number(m[1]) + Number(m[2]) / 60 + Number(m[3] ?? 0) / 3600 : null;
}

/** By scene, while its look is on: does the look dress this material, worn by this thing, because of a name? A merge that makes a
 *  nameless material of it would take the dress away. No entry on phones and without the look. */
export const dressedByName = new WeakMap<THREE.Object3D, (m: THREE.Material, o: THREE.Object3D) => boolean>();
/** Goes up whenever such an answer may have changed. */
export const dressing = { count: 0 };

type Compile = THREE.Material['onBeforeCompile'];
type Key = THREE.Material['customProgramCacheKey'];
/** What the look put on materials (material-hooks.ts): the hook and the key beneath each of its own, and how many of a
 *  material's versions are its doing. Empty until the look has run. */
export const beneathCompile = new WeakMap<Compile, Compile>(), beneathKey = new WeakMap<Key, Key>(), lookBumps = new WeakMap<THREE.Material, number>();
/** The material's own hooks, cache key and version, as if the look had never touched it. The batcher compares these, so a
 *  patched material stays in its merged batch. */
export function compileUnderLook(m: THREE.Material): Compile { let c = m.onBeforeCompile, b; while ((b = beneathCompile.get(c))) c = b; return c; }
export function keyUnderLook(m: THREE.Material): Key { let k = m.customProgramCacheKey, b; while ((b = beneathKey.get(k))) k = b; return k; }
export const versionUnderLook = (m: THREE.Material) => m.version - (lookBumps.get(m) ?? 0);
export function keyValueUnderLook(m: THREE.Material): string { return keyValue(m, compileUnderLook(m), keyUnderLook(m)); }
/** three's default key is the text of `this.onBeforeCompile`, so the original key needs the original hook in its place. */
export const keyValue = (m: THREE.Material, compile: Compile, key: Key): string => m.onBeforeCompile === compile ? key.call(m) : key.call(Object.create(m, { onBeforeCompile: { value: compile } }) as THREE.Material);
