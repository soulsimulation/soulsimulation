// What the look lanes register: material patches and per-frame features. index.ts has the overview and examples.
import type * as THREE from 'three';
import type { Daylight } from '../../daylight.ts';
import type { LookRecord } from './record.ts';
import type { LookTier } from './tiered.ts';

export type LookShader = Parameters<THREE.Material['onBeforeCompile']>[0];
export type LookPatchContext = { material: THREE.Material; record: LookRecord; tier: LookTier };
export type LookPatch = {
  /** Unique; part of the program's cache key. */
  id: string;
  /** Lower runs first; equal orders run by id. */
  order: number;
  /** Asked once per material (again when the record changes), with the first object seen wearing it. */
  applies(material: THREE.Material, object: THREE.Object3D | null, record: LookRecord, tier: LookTier): boolean;
  /** Edits the shader text. It may read nothing per object (patched meshes are merged into batches). Return false when an
   *  anchor is missing: the text is put back and it is said once. */
  patch?(shader: LookShader, ctx: LookPatchContext): boolean | void;
  /** Shared by reference: change `.value` from a frame feature. */
  uniforms?: Record<string, THREE.IUniform>;
  /** Only when the shader text itself depends on the record: what it depends on, for the cache key. */
  variant?(record: LookRecord): string;
  /** Material settings (side, premultipliedAlpha, anisotropy …) while the patch applies; returns the undo. Runs again when
   *  the record changes. */
  enter?(material: THREE.Material, object: THREE.Object3D | null, ctx: LookPatchContext): (() => void) | void;
};

/** One reused object: read it inside the call, do not keep it. */
export type LookFrameContext = {
  renderer: THREE.WebGLRenderer; scene: THREE.Scene; camera: THREE.PerspectiveCamera; light: Daylight;
  record: LookRecord; tier: LookTier; worldId: string;
  /** True on a feature's first frame and on the first frame after the record changed. */
  changed: boolean;
  /** 0 night .. 1 day; null before the world's first clock. */
  daylight: number | null;
  /** Strength of the page's lamps, 0 by day (WorldNightLights.nightLightStrength). */
  night: number;
  /** World hour of day as drawn, 0 <= hour < 24; null before the first clock. */
  hour: number | null;
  dt: number; seconds: number;
  /** What the camera looks at. */
  target: THREE.Vector3;
  /** A `?shot` page: be repeatable (no easing by wall time, no randomness). */
  shot: boolean;
};
export type LookFrame = {
  id: string; order?: number;
  /** When the look turns on; returns the undo, which runs when it turns off or the view closes. */
  start?(ctx: LookFrameContext): (() => void) | void;
  /** Before every draw while the look is on, after the page has set the sun, sky, camera and exposure. */
  frame?(ctx: LookFrameContext): void;
};

const patches = new Map<string, LookPatch>(), frames = new Map<string, LookFrame>();
let version = 0;
const inOrder = <T extends { id: string; order?: number }>(all: Map<string, T>) => [...all.values()].sort((a, b) => (a.order ?? 0) - (b.order ?? 0) || (a.id < b.id ? -1 : 1));
function register<T extends { id: string }>(all: Map<string, T>, item: T) {
  if (all.has(item.id)) throw Error(`look: '${item.id}' is registered twice`);
  all.set(item.id, item); version++;
  return () => { if (all.get(item.id) === item) { all.delete(item.id); version++; } };
}
export const registerLookPatch = (patch: LookPatch) => register(patches, patch);
export const registerLookFrame = (frame: LookFrame) => register(frames, frame);
export const lookPatches = () => inOrder(patches);
export const lookFrames = () => inOrder(frames);
/** Goes up with every registration, so a feature loaded late is picked up. */
export const lookRegistryVersion = () => version;
