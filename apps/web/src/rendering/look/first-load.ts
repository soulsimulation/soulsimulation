/** The part of the look every visitor downloads (#9589): is it wanted, how its code is fetched, and what the batcher reads.
 *  Everything else in this folder comes with `import('./runtime.ts')`, in a chunk of its own, when the look is wanted.
 *  So page code outside this folder imports values from this file and first-names.ts only (types from anywhere), and this file
 *  imports none but those. */
import type * as THREE from 'three';
import type { LookRecord, LookValues } from './record.ts';
import type { LookNext, LookNextOptions } from './runtime.ts';
import { LOOK_WORLDS, compileUnderLook, holdOwn, keyUnderLook, keyValue, letOwn, lookBumps, lookHere, manyIn, ownMayWait, ownModels } from './first-names.ts';
import { siteLook } from '../../start/inline-config.ts';
import { picturePart } from '../../start/drawn-part.ts';
export { beneathCompile, beneathKey, compileUnderLook, keyUnderLook, keyValue, lookBumps, lookNextWanted } from './first-names.ts';

/** One live view's look, there or not. `look` is null while nobody wants it, until its code is here, and if that fails. */
export class LookSwitch {
  look: LookNext | null = null;
  private code: Promise<LookNext | null> | null = null;
  private closed = false; private failed = false;
  private readonly options: LookNextOptions;
  private readonly load: () => Promise<{ LookNext: typeof LookNext }>;
  constructor(options: LookNextOptions, load: () => Promise<{ LookNext: typeof LookNext }> = () => picturePart('Look of the world', () => import('./runtime.ts')), site = siteLook) {
    const tier = options.available ? lookHere(options.worldId, options.tier, options.search, site, LOOK_WORLDS, !options.noCard) : null, wanted = tier !== null;
    this.options = { ...options, tier: tier ?? options.tier, on: wanted }; this.load = load;
    manyIn(options.worldId, wanted && ownMayWait(tier, options.search));
    if (wanted) void this.fetch();
  }
  /** Asked for once. Whatever goes wrong, the page goes on without the look and says so once. */
  private fetch(): Promise<LookNext | null> {
    return this.code ??= this.load().then((m) => this.closed ? null : this.look = new m.LookNext(this.options))
      .catch((e: unknown) => { this.failed = true; console.warn('look: it did not load, the page goes on without it:', e); holdOwn(false); for (const o of ownModels.values()) void letOwn(o); return null; });
  }
  /** Before the scene's first link: patches its materials, so that each program is linked once. Waits for the look's code if
   *  it is on its way, `patience` ms at most; if it comes later still, the look starts then. */
  async scan(scene: THREE.Object3D, patience = 3000) {
    if (this.code && !this.look) {
      let timer: ReturnType<typeof setTimeout> | undefined;
      await Promise.race([this.code, new Promise((r) => { timer = setTimeout(r, patience); })]); clearTimeout(timer);
    }
    this.look?.scan(scene);
  }
  /** Before the page's first frame, once all is there: true if its frames now ask for their programs themselves, and nobody need link the
   *  scene first (first-picture.ts). */
  asksItself(): boolean { return this.look?.asksItself() ?? false; }
  /** It is on, or its code is on its way: what the page draws without it now is drawn with programs nobody needs again. */
  get coming(): boolean { return this.look ? this.look.on : !!this.code && !this.failed; }
  /** The first picture is not whole yet: the page's cover stays. */
  get waiting(): boolean { return this.look?.waiting ?? false; }
  dispose() { this.closed = true; this.look?.dispose(); this.look = null; for (const o of ownModels.values()) clearTimeout(o.timer); ownModels.clear(); }

  /** What a `?shot` page offers the proof tool as `window.__soulsLookNext`: off against on, and value against value, in one
   *  page. Both calls fetch the look's code first if need be: wait for their promise. `record` is null until then. */
  probe() {
    const at = () => this.look;
    return {
      get on() { return at()?.on === true; }, get record(): LookRecord | null { return at()?.record ?? null; },
      set: async (on: boolean) => { (this.look ?? (on || this.code ? await this.fetch() : null))?.set(on); },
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

/** The material's own hooks, cache key and version, as if the look had never touched it. The batcher compares these, so a
 *  patched material stays in its merged batch. */
export const versionUnderLook = (m: THREE.Material) => m.version - (lookBumps.get(m) ?? 0);
export function keyValueUnderLook(m: THREE.Material): string { return keyValue(m, compileUnderLook(m), keyUnderLook(m)); }
