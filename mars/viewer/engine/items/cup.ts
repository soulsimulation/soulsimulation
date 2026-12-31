// Soul Actions entry 44: a mug held in one hand is drunk from, or rinsed under a tap. One finite native timeline per stage
// (`cupFrame`, pure), like entry 34's watering can: the engine drives the hand from it and marks the moments the world
// changes; viewers draw the mug, the hand on it, the tap's water in it and the rinse water leaving it from the SAME
// timeline, so what is seen and what is committed cannot drift apart.
//   drink  the hand moves from under the mug to its side, raises it to the lips, tilts it, holds (a sip), tips it back,
//          lowers it to a chest hold, pauses, and again; after the last sip the mug goes back to the carry point and the
//          hand back under it. The tea left is `drinkTea(m, s)`: a pure function of the drink record and its time.
//   wash   the hand moves to the mug's side, holds it under the tap's spout; the free hand turns the valve on (the tap
//          runs into the mug) and off; a small swirl; the mug is tipped forward over the basin (the water runs out); upright,
//          back to the carry point, the hand back under it. The mug is clean from the moment the rinse water has left it.
import { z } from 'zod';
import { type Hand } from './body.ts';

const vec3 = z.tuple([z.number().finite(), z.number().finite(), z.number().finite()]);
export const cupParams = z.object({
  actor: z.string().min(1).max(80), item: z.string().min(1).max(80),
  stage: z.enum(['drink', 'wash']),
  /** Engine heading the body faces while it works. */
  face: z.number().finite(),
  /** drink: how many sips, the tea in the mug at the start (0..1) and the tea one sip takes. */
  sips: z.number().int().min(1).max(8).optional(),
  from: z.number().min(0).max(1).optional(),
  sip: z.number().min(0.01).max(1).optional(),
  /** wash: the tap, where the mug's base goes (under the spout), and the valve for the free hand. */
  target: z.string().min(1).max(80).optional(),
  hold: vec3.optional(),
  valve: vec3.optional(),
  /** wash: seconds the tap runs into the mug. */
  seconds: z.number().min(0.5).max(6).optional(),
}).strict();
export type CupParams = z.infer<typeof cupParams>;
/** `cupYaw`: the mug's engine yaw at the start; `spin`: the turn it is given on the palm over the first grip change, so its
 *  handle is neither under the palm nor toward the face (handleSpin). */
export type CupMotion = Omit<CupParams, 'actor'> & { hand: Hand; startTick: number; actionId?: string; abortedAt?: number; cupYaw: number; spin: number };

