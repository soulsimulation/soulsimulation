// Mesh halves of generators: one id → one builder. Files named `*.mesh.ts` anywhere under
// gen-mesh/ register themselves (Vite glob), so lanes add files without touching this one.
// Owner: L1. Spec <eden4>/33 §4.3.
import type * as THREE from 'three';
import type { Baked, Value } from '@souls/generators';
import type { Entity, StoredDef, WorldModel } from '@souls/world-compiler';
import type { MaterialLib } from './materials.ts';
import { alike, atRest, fixed } from './at-rest.ts';
import { hangRoles } from './hanging.ts';
import { bindBoatWater } from './motion.ts';
import { applyLook, buildOnOutline, buildOnOutlineSteps, lookKey } from './vocab-look.ts';

export type MeshCtx = {
  /** Immutable architectural capture: no implicit camera-dependent roof/storey cuts. */
  canonicalContext?: boolean;
  /** A preview build (God mode's ghost of an edit): drawn once, with no live hooks (#5766: a slide face is not registered), or the picture of a
   *  thing at another moment (#10372). What a builder remembers of the live thing by its id is neither read nor written. */
  preview?: boolean;
  /** #11563: for a picture of another moment, the state its thing had before that one began (world µs `since`). What places its slow
   *  parts (`over_us`) by the moment shown is put in `place`. */
  then?: { prev: Record<string, unknown>; since: number; place: ((us: number) => void)[] };
  def: StoredDef;
  entity: Entity;
  /** Instance params with generator and def defaults filled. */
  params: Record<string, Value>;
  /** Def-level `make.args`. */
  args: Record<string, unknown>;
  baked: Baked;
  model: WorldModel;
  materials: MaterialLib;
  /** Colour for a tint key: instance param → def palette → fallback. */
  tint(key: string | undefined, fallback: string): string;
};

export type MeshBuilder = {
  /** Generator id (e.g. 'kit/2'), or `tag:<name>` to match defs by tag before the generator (flags, signs). */
  gen: string;
  /** Build the picture in the entity's local frame (origin at its base, +z front). Null = nothing to draw. */
  build(ctx: MeshCtx): THREE.Object3D | null;
  /** Entities with the same key share geometry/materials and may be instanced (L1). Null = unique. */
  instanceKey?(ctx: MeshCtx): string | null;
  /** True if the builder places things in world coordinates (path/area forms that drape on terrain). */
  world?: boolean;
  /** For a `world` builder whose things have no path and no area: what its picture reads of the ground, when that is less than
   *  all of it. `edge`: the tiles along the world's edge; `none`: no height at all. A change elsewhere does not build it again. */
  ground?: 'edge' | 'none';
  /** For a builder whose pictures also show where things meet (a corner, a mouth): the model's things that meet one of
   *  `things`, records of now or of before. They are drawn again when one of those comes, goes or changes. */
  joined?(model: WorldModel, things: readonly Entity[]): Entity[];
  /** #7047: the same picture in steps, for a builder whose one thing can be seconds of work (a wide draped area): each
   *  `yield` is a point where the page may hand the main thread back. `build` is these steps run to the end. */
  buildSteps?(ctx: MeshCtx): Generator<void, THREE.Object3D | null>;
};

const builders = new Map<string, MeshBuilder>();
/** A builder gives `build`, or `buildSteps` (then `build` runs them to the end, so both give the same picture). */
export function registerMesh(b: MeshBuilder | (Omit<MeshBuilder, 'build'> & Required<Pick<MeshBuilder, 'buildSteps'>>)) {
  builders.set(b.gen, 'build' in b ? b : { ...b, build: (ctx) => runSteps(b.buildSteps(ctx)) });
}
/** Runs a builder's steps to the end (one task). */
export function runSteps<T>(steps: Generator<void, T>): T { for (;;) { const step = steps.next(); if (step.done) return step.value; } }
export function meshFor(def: StoredDef): MeshBuilder | undefined {
  // tag builders (creature, flag, sign-text) draw generated shapes; a stored model is always drawn by `mesh`
  if (def.make.kind !== 'mesh') for (const t of def.tags) { const byTag = builders.get(`tag:${t}`); if (byTag) return looked(byTag); }
  const b = def.make.kind === 'gen' ? builders.get(def.make.gen) : def.make.kind === 'mesh' ? builders.get('mesh') : undefined;
  return b && looked(b);
}
/** VOCAB-MECH: every builder gets the catalogue's look conventions (stretch, warp, paint, wear, state roles; vocab-look.ts),
 *  laid on the thing's outline when it has one (#6895).
 *  An instance with a look is never merged into the plain instances' InstancedMesh, but for a kit whose looks
 *  table draws it as it draws others of its kind: those share theirs, at rest or in the same state (at-rest.ts, #10998). */
const wrapped = new WeakMap<MeshBuilder, MeshBuilder>();
/** #11134: what hangs in it is taken in hand (hanging.ts), and a boat learns its water (#11297); a picture of another moment is not the thing's own. */
const hung = (o: THREE.Object3D | null, ctx: MeshCtx) => { if (o && !ctx.preview) { hangRoles(o, ctx.entity.id); bindBoatWater(ctx.def, ctx.model); } return o; };
function looked(b: MeshBuilder): MeshBuilder {
  if (b.world) return b;
  let w = wrapped.get(b);
  if (!w) {
    const steps = b.buildSteps;
    w = { ...b, build: (ctx) => { const rest = atRest(ctx); if (rest) return b.build(rest); const obj = buildOnOutline((c) => hung(applyLook(b.build(c), c), c), ctx); return alike(ctx) ? fixed(obj) : obj; },
      instanceKey: b.instanceKey ? (ctx) => { const rest = atRest(ctx), same = rest ? null : alike(ctx); return rest ? b.instanceKey!(rest) : same ? `${b.instanceKey!(ctx)}|${same}` : lookKey(ctx) ? null : b.instanceKey!(ctx); } : undefined,
      // #7047: a builder with steps keeps them, with the same look laid on as `build`
      buildSteps: steps ? (ctx) => buildOnOutlineSteps(function* (c) { return hung(applyLook(yield* steps.call(b, c), c), c); }, ctx) : undefined };
    wrapped.set(b, w);
  }
  return w;
}
export function registeredMeshes() { return [...builders.keys()].sort(); }

