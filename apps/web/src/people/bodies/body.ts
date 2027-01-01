// Body families (spec: eden4 merge, Little Martians). Every existing person is a humanoid: an entity
// without `body` is one, and nothing here changes how humanoids are planned, hashed or recorded. A
// floater is a static scanned head with no rig: its ground pose (pose.p, on the walkable surface like a
// humanoid's feet) is planned with the engine's ordinary ground collision, and it is drawn hovering
// `hoverHeight` above that pose with a bob, tilt and yaw computed from the sampled tick (pose.ts).
import type { Body } from '../../things/catalog/types.ts';
import { type BodyMotion } from '../../../../../packages/protocol/src/body-motion.ts';

/** A floater's body with every default filled in. */
export type FloaterBody = { family: 'floater'; type?: 'ceramic' | 'floater' | 'creature'; model?: string; radius: number; hoverHeight: number; motion?: BodyMotion };

/** Head radius (m): a 0.7 m head clears a 0.9 m door with margin and reads at human scale. */
export const FLOATER_RADIUS = 0.35;
/** Height (m) of the head's centre above its ground pose: face to face with a standing humanoid. */
export const FLOATER_HOVER = 1.45;

/** Defaults for a floater body; throws on a non-floater (callers check isFloater first). */
export function floaterBody(body: Body | undefined): FloaterBody {
  if (body?.family !== 'floater') throw new Error(`not a floater body: ${JSON.stringify(body)}`);
  return { family: 'floater', ...(body.type === 'creature' ? { type: 'creature' as const } : {}), ...(body.model !== undefined ? { model: body.model } : {}), radius: body.radius ?? FLOATER_RADIUS, hoverHeight: body.hoverHeight ?? FLOATER_HOVER, ...(body.motion?{motion:body.motion}:{}) };
}

