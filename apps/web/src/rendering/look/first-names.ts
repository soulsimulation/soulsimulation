/** Which worlds have their look on, which of their things may be drawn from many files (#10653), and what lies beneath the look on a
 *  material (#11553): what gen-mesh/ must know as well as first-load.ts. It names no other code of the look: a page that only draws a
 *  thing would then be cut into more files for it. */
import type * as THREE from 'three';
import { browserQuality } from '../../drawing/quality-tier.ts';
import { pageWorldId, siteLook } from '../../start/inline-config.ts';
import type { LookTier } from './tiered.ts';

/** The worlds with an entry in worlds.ts, named here too because the page must know before it has that file; look.test.ts holds
 *  the two together. `on`: for everyone who opens it without `?look=`. `phone`: phones take a part of it, the groups in the
 *  entry's own list; false: they fetch nothing of the look. */
export const LOOK_WORLDS: ReadonlyMap<string, { readonly on: boolean; readonly phone: boolean }> = new Map([
  ['verdelis-eden-1', { on: true, phone: true }],
  ['eden-2026-1', { on: true, phone: false }],
  ['mars-2027-1', { on: true, phone: false }],
]);

/** By world, the `wear` (0 kept up, 1 neglected) its houses' walls, roofs and trim are drawn with where a house names none of its own.
 *  A house's own word wins, 0 too. It stands here and not in worlds.ts because it holds from the first picture on, on every device, and
 *  whether the look is on or off. A world without a line: 0. */
const HOUSE_WEAR: ReadonlyMap<string, number> = new Map([
  ['mars-2027-1', 0.3], // a desert town with years on it, #11531
]);
export const houseWear = (own: unknown, world = pageWorldId): number => Number(own ?? (world && HOUSE_WEAR.get(world))) || 0;

/** `?look=next` on, `?look=off` (or `flat`, which also drops today's look pass) off, whatever the world says; else its default. */
export function lookNextWanted(search: string, worldDefault: boolean): boolean {
  const ask = new URLSearchParams(search).get('look');
  return ask === 'next' ? true : ask === 'off' || ask === 'flat' ? false : worldDefault;
}

/** Is the look wanted here, and with whose values? null: no, and nothing of it is fetched. The address comes first, then the
 *  site's word, then the world's own. A world that the site switches off gives a computer what its phones have, by the same
 *  path: a part a phone has may belong to the world as it stands, such as a building's new model, and without it the old one
 *  would stand there. A computer without a graphics card (`card` false) takes the same path, unless its address asks for the look. */
export function lookHere(world: string, tier: LookTier, search: string, site = siteLook, worlds = LOOK_WORLDS, card = true): LookTier | null {
  const entry = worlds.get(world), on = !!entry && (entry.on || site === 'on'), asked = lookNextWanted(search, false), own = site === 'off' || (!card && !asked) ? 'phone' : tier;
  const here = on && (own === 'full' || entry.phone);
  return lookNextWanted(search, here) ? here ? own : tier : null;
}

/** By world, the things that may be drawn from many files (`detail.many` in worlds.ts). Named here too, because the page must
 *  know before it asks for their own. look.test.ts holds the two together. */
export const LOOK_MANY: ReadonlyMap<string, readonly string[]> = new Map([['verdelis-eden-1', ['eden-dome','eden-dome-glass']]]);
/** Worlds of LOOK_MANY that, as far as this release knows, still show these things by their own models. There the own files are
 *  asked for at once, as without a look, and the many files take over once the world is ready for them. A world leaves this
 *  list with the first release after that; none is in it now. */
export const OWN_FIRST: ReadonlySet<string> = new Set<string>();
/** Such a thing as it was built (gen-mesh/mesh.mesh.ts): its own model comes into `own` when `load` is called. */
export type OwnModel = { name: string; entity: string; file: string; holder: THREE.Object3D; own: THREE.Object3D; load(): Promise<unknown>;
  asked?: Promise<unknown>; loaded?: boolean; timer?: ReturnType<typeof setTimeout> };
/** By entity, as built last. */
export const ownModels = new Map<string, OwnModel>();
/** The own file waits this long to hear whether others are drawn in its place; ms. */
const HOLD_MS = 10_000;
/** May own files wait at all? Not in a picture page. And not on phones: their first picture, a still, is drawn before the look's
 *  code is there (early-render.ts), and would show the world without the thing. */
export const ownMayWait = (tier: 'phone' | 'full', search: string): boolean => tier !== 'phone' && !new URLSearchParams(search).has('shot');
/** This page's world. `hold`: own files wait. A layer may be built before its view is there (early-layer.ts): the page's own word then. */
const many = { names: null as readonly string[] | null, hold: false, ownFirst: false };
export function manyIn(world: string, wanted: boolean) { many.names = LOOK_MANY.get(world) ?? []; many.ownFirst = OWN_FIRST.has(world); many.hold = wanted && !!many.names.length && !many.ownFirst; if (!many.hold) for (const o of ownModels.values()) letOwn(o); }
function manyNames(): readonly string[] {
  if (!many.names && LOOK_MANY.size && pageWorldId) { const { search } = location, tier = lookHere(pageWorldId, browserQuality().tier, search); manyIn(pageWorldId, !!tier && ownMayWait(tier, search)); }
  return many.names ?? [];
}
export const mayBeMany = (name: string) => manyNames().includes(name);
/** The things whose own files are not to be asked for ahead of the look's word. */
export const waitingThings = () => manyNames().filter(() => many.hold);
/** `things`: those the look can draw from other files here. The rest are let. */
export function holdOwn(hold: boolean, things = many.names ?? []) { many.hold = hold && !many.ownFirst; many.names = things; for (const o of ownModels.values()) if (!things.includes(o.name)) void letOwn(o); }
/** Loads a thing's own model, once. */
export const askOwn = (o: OwnModel) => o.asked ??= o.load().then(() => { o.loaded = true; });
/** Draws the thing by its own model, as soon as that is there. */
export function letOwn(o: OwnModel) { clearTimeout(o.timer); if (!o.own.parent) o.holder.add(o.own); return askOwn(o); }
/** A new one: it is let at once, or waits for the look (many-files.ts). */
export function addOwn(o: OwnModel) {
  const before = ownModels.get(o.entity); if (before) clearTimeout(before.timer); ownModels.set(o.entity, o);
  if (many.hold && !before?.asked /* drawn anew while its own model was in the picture: no waiting */ && many.names?.includes(o.name)) o.timer = setTimeout(() => void letOwn(o), HOLD_MS); else void letOwn(o); }

type Compile = THREE.Material['onBeforeCompile'];
type Key = THREE.Material['customProgramCacheKey'];
/** What the look put on materials (material-hooks.ts): the hook and the key beneath each of its own, and how many of a
 *  material's versions are its doing. Empty until the look has run. */
export const beneathCompile = new WeakMap<Compile, Compile>(), beneathKey = new WeakMap<Key, Key>(), lookBumps = new WeakMap<THREE.Material, number>();
/** The material's own hook and cache key, as if the look had never touched it. */
export function compileUnderLook(m: THREE.Material): Compile { let c = m.onBeforeCompile, b; while ((b = beneathCompile.get(c))) c = b; return c; }
export function keyUnderLook(m: THREE.Material): Key { let k = m.customProgramCacheKey, b; while ((b = beneathKey.get(k))) k = b; return k; }
/** three's default key is the text of `this.onBeforeCompile`, so the original key needs the original hook in its place. */
export const keyValue = (m: THREE.Material, compile: Compile, key: Key): string => m.onBeforeCompile === compile ? key.call(m) : key.call(Object.create(m, { onBeforeCompile: { value: compile } }) as THREE.Material);
