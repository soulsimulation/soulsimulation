// What the look lanes register: material patches, per-frame features and screen passes. index.ts has the overview and examples.
import type * as THREE from 'three';
import type { Daylight } from '../../daylight.ts';
import type { Whole } from './first-picture.ts';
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
  /** `applies` goes by the name of the material or the thing. The batcher then keeps it out of merges that take the name away. */
  named?: true;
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
  /** The height of the page's own ground at x, z, or of the water on it; null where it is not known. */
  groundHeight(x: number, z: number): number | null;
  /** Patches the materials under it now, so that its programs can be linked before it is drawn. */
  dress(root: THREE.Object3D): void;
  /** True behind the page's cover and for a few frames after it: whoever draws the whole scene for itself begins after that. Until the programs
   *  of everything in the scene are there it has `roughly`. Never on a `?shot` page. */
  early: boolean;
  /** Draws into something that is kept and leaves out what has no program yet, so that nobody waits; false: some of it was left out, make it
   *  again in the next frame. `needed`: the page's cover stays until it is whole; with no cover up it is
   *  made at once. */
  whole: Whole;
  /** While the rest of the programs is being linked: draws with what is there, and is not told what is not. For what may first be there in the rough. */
  roughly: Whole | null;
  /** A `?shot` page: be repeatable (no easing by wall time, no randomness). */
  shot: boolean;
};
/** What there is before the page's first frame: no camera, no clock yet. */
export type LookEarlyContext = Pick<LookFrameContext, 'renderer' | 'scene' | 'record' | 'tier' | 'worldId' | 'whole'>;
export type LookFrame = {
  id: string; order?: number;
  /** Before the scene's programs are first linked, while the page's cover hides it: neither `start` nor `frame` has run, and no frame
   *  will until the cover goes. What stands in the scene after this is linked with all the rest, beside the page and not in the
   *  first frame that draws it; what takes long can begin here. It may run more than once, also in a scene that is not all there
   *  yet, so it asks for what it needs and does nothing twice. Returns the undo, as `start` does. */
  beforeLink?(ctx: LookEarlyContext): (() => void) | void;
  /** Before the first frame, for a program that is asked for ahead (ask-ahead.ts): what this feature will put on the thing in place of its
   *  material; null: nothing. Nobody wears what is returned: the page's own may still get its picture. The feature disposes of it. */
  ahead?(material: THREE.Material, object: THREE.Object3D, ctx: Pick<LookEarlyContext, 'record' | 'tier'>): THREE.Material | null;
  /** Before the first frame too: stand-ins for what this feature lays out some time after the first picture, each in what that will wear and drawn like it.
   *  Their programs are asked for when the driver has nothing else to do. They are never in the scene; the feature disposes of them. */
  later?(ctx: Pick<LookEarlyContext, 'record' | 'tier'>): readonly THREE.Mesh[];
  /** When the look turns on; returns the undo, which runs when it turns off or the view closes. */
  start?(ctx: LookFrameContext): (() => void) | void;
  /** Before every draw while the look is on, after the page has set the sun, sky, camera and exposure. */
  frame?(ctx: LookFrameContext): void;
  /** Once the first picture is whole: is something still to come that will be seen coming? The page's cover waits a little for it (first-picture.ts `MORE_MS`). */
  coming?(): boolean;
};

/** A question for whoever looks into a running page: `globalThis[name]()`. The undo takes it away again: it sees what the
 *  feature sees, so left there it would keep a closed view's scene. */
export function lookProbe(name: string, ask: () => unknown): () => void {
  const all = globalThis as Record<string, unknown>; all[name] = ask;
  return () => { if (all[name] === ask) delete all[name]; };
}

/** What a screen pass may read, after the scene was drawn and before it reaches the canvas. One reused object. */
export type LookPassContext = LookFrameContext & {
  /** Pixels of the drawn scene. */
  width: number; height: number;
  /** Everything SCENE_GLSL (scene-passes.ts) declares, up to date: spread them into a pass's own material. */
  uniforms: Record<string, THREE.IUniform>;
  /** A target of the pass's own, kept from frame to frame, made anew when the scene's size changes. `scale` of the scene's
   *  size, half-float and linear filtering unless `options` say otherwise. */
  map(name: string, scale: number, options?: THREE.RenderTargetOptions): THREE.WebGLRenderTarget;
  /** Run a full-screen material into a target. */
  fill(material: THREE.ShaderMaterial, target: THREE.WebGLRenderTarget): void;
};
export type LookPass = {
  id: string; order?: number;
  /** 'shade': the map's rgb is the share of the light from the sky and from bounces that is left (1: all of it); direct sun,
   *  lamps, glow, fog and see-through things keep theirs. The least of all such maps counts.
   *  'light': rgb is light added over the picture, in the units of a material's outgoingLight, and alpha the share of what
   *  is behind it that still comes through (1: all). These are laid on in order, after the shade. */
  gives: 'shade' | 'light';
  /** Asked when the look turns on and when the record changes. While no pass wants to run, the page draws as without any. */
  wants(record: LookRecord, tier: LookTier): boolean;
  /** How a map smaller than the scene is enlarged. 'depth' (the default): only from texels at the pixel's own distance, so
   *  nothing leaks round an edge; 'smooth': plainly, for what has no edges. */
  enlarge?: 'depth' | 'smooth';
  /** This pass takes the place of the page's own contact shading, which is then neither made nor applied. */
  ownContact?: boolean;
  /** Before its first draw; returns the undo, which runs when it is no longer wanted or the view closes. */
  start?(ctx: LookPassContext): (() => void) | void;
  /** The map for this frame; null: nothing this time. One that throws is dropped, not the frame. */
  draw(ctx: LookPassContext): THREE.Texture | null;
};

const patches = new Map<string, LookPatch>(), frames = new Map<string, LookFrame>(), passes = new Map<string, LookPass>();
let version = 0;
const inOrder = <T extends { id: string; order?: number }>(all: Map<string, T>) => [...all.values()].sort((a, b) => (a.order ?? 0) - (b.order ?? 0) || (a.id < b.id ? -1 : 1));
function register<T extends { id: string }>(all: Map<string, T>, item: T) {
  if (all.has(item.id)) throw Error(`look: '${item.id}' is registered twice`);
  all.set(item.id, item); version++;
  return () => { if (all.get(item.id) === item) { all.delete(item.id); version++; } };
}
export const registerLookPatch = (patch: LookPatch) => register(patches, patch);
export const registerLookFrame = (frame: LookFrame) => register(frames, frame);
export const registerLookPass = (pass: LookPass) => register(passes, pass);
export const lookPatches = () => inOrder(patches);
export const lookFrames = () => inOrder(frames);
export const lookPasses = () => inOrder(passes);
/** Goes up with every registration, so a feature loaded late is picked up. */
export const lookRegistryVersion = () => version;
