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

/** How much of the look a computer gets: `light` is the same picture for a weak graphics card (light-level.ts, #10507). Off by
 *  default: only `?level=light` asks for it. Phones have a tier of their own. */
export type LookLevel = 'full' | 'light';
export function lookLevel(search: string): LookLevel {
  return new URLSearchParams(search).get('level') === 'light' ? 'light' : 'full';
}
/** Drawing-buffer pixels for each CSS pixel at `light`, at the most. */
export const LIGHT_PIXELS = 0.8;
/** The most a page with the look at that level draws; no limit without the look. */
export function mostPixels(search: string, worldId: string): number {
  return lookLevel(search) === 'light' && lookNextWanted(search, LOOK_ON.has(worldId)) ? LIGHT_PIXELS : Infinity;
}

/** One live view's look, there or not. `look` is null while nobody wants it, until its code is here, and if that fails. */
export class LookSwitch {
  look: LookNext | null = null;
  private coming: Promise<LookNext | null> | null = null;
  private closed = false;
  private readonly options: LookNextOptions;
  private readonly load: () => Promise<{ LookNext: typeof LookNext }>;
  constructor(options: LookNextOptions, load: () => Promise<{ LookNext: typeof LookNext }> = () => import('./runtime.ts')) {
    this.options = options; this.load = load;
    if (options.available && lookNextWanted(options.search, LOOK_ON.has(options.worldId))) void this.fetch();
  }
  /** Asked for once. Whatever goes wrong, the page goes on without the look and says so once. */
  private fetch(): Promise<LookNext | null> {
    return this.coming ??= this.load().then((m) => this.closed ? null : this.look = new m.LookNext(this.options))
      .catch((e: unknown) => { console.warn('look: it did not load, the page goes on without it:', e); return null; });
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
  dispose() { this.closed = true; this.look?.dispose(); this.look = null; }

  /** What a `?shot` page offers the proof tool as `window.__soulsLookNext`: off against on, and value against value, in one
   *  page. Both calls fetch the look's code first if need be: wait for their promise. `record` is null until then. */
  probe() {
    const at = () => this.look;
    return {
      get on() { return at()?.on === true; }, get record(): LookRecord | null { return at()?.record ?? null; },
      set: async (on: boolean) => { (this.look ?? (on || this.coming ? await this.fetch() : null))?.set(on); },
      level: async (level: LookLevel) => { (this.look ?? await this.fetch())?.setLevel(level); },
      values: async (patch: LookValues | null) => (this.look ?? await this.fetch())?.values(patch) ?? null,
    };
  }
}

/** Hour of day of a naive world datetime ('2026-06-21T16:40:00' → 16.67), or null. */
export function hourOfDay(clock: string | null): number | null {
  const m = clock && /T(\d\d):(\d\d)(?::(\d\d))?/.exec(clock);
  return m ? Number(m[1]) + Number(m[2]) / 60 + Number(m[3] ?? 0) / 3600 : null;
}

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
