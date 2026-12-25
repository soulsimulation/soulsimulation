/** Which worlds have their look on, and which of their things may be drawn from many files (#10653): what gen-mesh/ must know as well as
 *  first-load.ts. It names no other code of the look: a page that only draws a thing would then be cut into more files for it. */
import type * as THREE from 'three';
import { browserQuality } from '../../quality-tier.ts';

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
/** May own files wait at all? Not in a picture page. And not on phones: their first picture, a still, is drawn before the look's
 *  code is there (early-render.ts), and would show the world without the thing. */
export const ownMayWait = (tier: 'phone' | 'full', search: string): boolean => tier !== 'phone' && !new URLSearchParams(search).has('shot');
/** This page's world. `hold`: own files wait. A layer may be built before its view is there (early-layer.ts): the page's own word then. */
const many = { names: null as readonly string[] | null, hold: false };
export function manyIn(world: string, wanted: boolean) { many.names = LOOK_MANY.get(world) ?? []; many.hold = wanted && !!many.names.length; if (!many.hold) for (const o of ownModels.values()) letOwn(o); }
function manyNames(): readonly string[] {
  if (!many.names && LOOK_MANY.size && typeof window !== 'undefined') {
    const world = (window as unknown as { __simConfig?: { worldId?: string } }).__simConfig?.worldId, { search } = location;
    if (world) manyIn(world, ownMayWait(browserQuality().tier, search) && lookNextWanted(search, LOOK_ON.has(world)));
  }
  return many.names ?? [];
}
export const mayBeMany = (name: string) => manyNames().includes(name);
/** The things whose own files are not to be asked for ahead of the look's word. */
export const waitingThings = () => manyNames().filter(() => many.hold);
/** `things`: those the look can draw from other files here. The rest are let. */
export function holdOwn(hold: boolean, things = many.names ?? []) { many.hold = hold; many.names = things; for (const o of ownModels.values()) if (!things.includes(o.name)) void letOwn(o); }
/** Loads a thing's own model, once. */
export const askOwn = (o: OwnModel) => o.asked ??= o.load().then(() => { o.loaded = true; });
/** Draws the thing by its own model, as soon as that is there. */
export function letOwn(o: OwnModel) { clearTimeout(o.timer); if (!o.own.parent) o.holder.add(o.own); return askOwn(o); }
/** A new one: it is let at once, or waits for the look (many-files.ts). */
export function addOwn(o: OwnModel) {
  const before = ownModels.get(o.entity); if (before) clearTimeout(before.timer); ownModels.set(o.entity, o);
  if (many.hold && !before?.asked /* drawn anew while its own model was in the picture: no waiting */ && many.names?.includes(o.name)) o.timer = setTimeout(() => void letOwn(o), HOLD_MS); else void letOwn(o); }
