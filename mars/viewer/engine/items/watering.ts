// Soul Actions entry 34: a watering can held by its handle, filled under a garden tap and poured on a planter.
// One finite native timeline per stage (`wateringFrame`, pure): the engine drives the hands from it and marks the moments
// the world changes (the left hand on the tap's valve, the stream running onto the soil); viewers draw the can's tilt, the
// stream and the free arm's blend from the SAME timeline, so what is seen and what is committed cannot drift apart.
import { z } from 'zod';

const vec3 = z.tuple([z.number().finite(), z.number().finite(), z.number().finite()]);
const vec2 = z.tuple([z.number().finite(), z.number().finite()]);
export const wateringParams = z.object({
  actor: z.string().min(1).max(80), item: z.string().min(1).max(80), target: z.string().min(1).max(80),
  stage: z.enum(['fill', 'pour']),
  /** Engine heading the body faces while it works. */
  face: z.number().finite(),
  /** Where the handle grip goes: under the tap's spout (fill), or over the soil at the start of the pour. */
  hold: vec3,
  /** fill: the tap's valve, for the free (left) hand. */
  valve: vec3.optional(),
  /** pour: half the sweep of the hand along the bed (world x, z). */
  sweep: vec2.optional(),
  /** fill: seconds the water runs; pour: seconds the stream runs. */
  seconds: z.number().min(0.5).max(20),
  /** Entry 43 (a kettle over a cup), pour only: the free (left) hand rests here on the cup's side for the pour; the
   *  vessel turns this much (rad, + = to the body's left) about the grip as the hand comes in, so the spout points at the
   *  cup; and the pour's own tilt (rad) and its rise as the vessel empties. Absent: entry 34's can, unchanged. */
  steady: vec3.optional(),
  spoutYaw: z.number().min(-1.6).max(1.6).optional(),
  tilt: z.number().min(0.3).max(1.4).optional(),
  tiltMore: z.number().min(0).max(0.3).optional(),
  /** The tilts (rad) where water first reaches the outlet and where it runs fully (a kettle's spout only near its pour
   *  tilt: from entry 34's 25/35°, a kettle's stream ran full at 33° and overshot the cup). */
  flowFrom: z.number().min(0.1).max(1.4).optional(),
  flowFull: z.number().min(0.1).max(1.4).optional(),
  /** The can's level after this stage (0..1): a full can is carried a little lower. */
  levelAfter: z.number().min(0).max(1),
  /** Litres this stage moves (the server's book-keeping; the motion does not read it). */
  litres: z.number().min(0).max(30).optional(),
}).strict();
export type WateringParams = z.infer<typeof wateringParams>;
export type WateringMotion = Omit<WateringParams, 'actor'> & { startTick: number; actionId?: string; abortedAt?: number };

/** A handle-held item taken or put by hand (take_item / put_item): the reach and the hand back, `reach` s each. */
export type HandTransfer = { mode: 'take' | 'put'; hand: 'left' | 'right'; startTick: number; reach: number; endTick?: number };

