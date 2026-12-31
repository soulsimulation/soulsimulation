// Recorded, finite hand contact. Native roots own the step around a hinged leaf;
// viewers use this SAME timeline for the panel and the arm's reach/release weight.
import {z} from 'zod';
export {HAND_REACH_SECONDS,handActuatorFrame} from './hand-motion.ts';
export const HAND_OPEN_ANGLE=-Math.PI*.48;
const vec=z.tuple([z.number().finite(),z.number().finite(),z.number().finite()]);
const opening=z.object({floorY:z.number().finite().optional(),
 /** #1070: a close only, when its end would stand too near the gap that turns solid at contact: the body eases this far (world xz) over the reach and swing */ settle:z.tuple([z.number().min(-.2).max(.2),z.number().min(-.2).max(.2)]).optional(),
 hinge:vec,yaw:z.number().finite(),radius:z.number().min(.2).max(2),height:z.number().min(.3).max(3),handleY:z.number().min(.3).max(2),from:z.number().min(-1.6).max(0),to:z.number().min(-1.6).max(0),side:z.union([z.literal(1),z.literal(-1)]),bodyPolicy:z.literal('door-natural-v2').optional()}).strict();
// A hand that writes or wipes across a flat face (a board): `at` is the face centre, `yaw` its facing.
// Soul Actions entry 38: a poster is put up (or taken down) with both hands: `width`/`height` are the sheet's, `at` its centre on
// the wall's surface, and `sheet` what is printed on it (so every viewer draws the same paper in the hands as on the wall).
const sheet=z.object({title:z.string().max(40),detail:z.string().max(80),name:z.string().max(40).optional(),paper:z.number().int().min(0).max(15),age:z.number().min(0).max(99).optional()}).strict();
const stroke=z.object({kind:z.union([z.literal('write'),z.literal('wipe'),z.literal('poster'),z.literal('unposter')]),yaw:z.number().finite(),stand:z.number().min(.3).max(.7).optional(),width:z.number().min(.1).max(1.2),height:z.number().min(.05).max(.8),lines:z.number().int().min(1).max(3),seconds:z.number().min(.8).max(6),/** #428: the face's slope from vertical (radians; a notebook page on a lectern), 0/absent = an upright board */tilt:z.number().min(0).max(1.5).optional(),release:z.number().min(.7).max(1.6).optional(),lead:z.object({y:z.number().finite(),out:z.number().min(0).max(.5)}).strict().optional(),handoff:z.number().min(0).max(1.2).optional(),sheet:sheet.optional()}).strict();
// Soul Actions entry 24: a drawer slides straight out along `dir` (the chest's front, world xz); `at` is the knob closed,
// `from`/`to` the travel out (m). The hand stays on the knob; the body keeps half a metre in front of it, facing the chest.
const slide=z.object({at:vec,dir:z.tuple([z.number().finite(),z.number().finite()]),travel:z.number().min(.05).max(.8),from:z.number().min(0).max(.8),to:z.number().min(0).max(.8),floorY:z.number().finite()}).strict();
/** Soul Actions entry 31: this operation is one leg of a walk through the door (`open` before the doorway, `close` after
 *  it). `door` is the doorway centre, `from` the side (door-local z sign) the walk comes from. */
const passage=z.object({mode:z.enum(['unlock','open','close']),door:z.tuple([z.number().finite(),z.number().finite()]),from:z.union([z.literal(1),z.literal(-1)]),
 /** entry 32: the door was locked when the walk was planned: the latch locks it again as it is shut behind */ relock:z.literal(true).optional()}).strict();
/** Soul Actions entry 32: a lockable door's lock and leaf. `lock`/`unlock`: the hand turns the key (front) or thumb-turn
 *  (back) and the bolt slides; `knock`: knuckles to the leaf, three raps. The leaf does not move (opening from = to = 0). */
const op=z.enum(['lock','unlock','knock']);
// Entry 37: `hold` keeps the hand on a switch for a while after contact (a radio's tuning knob turns while the dial sweeps);
// `reach` is a slower, deliberate reach to a small knob (default HAND_REACH_SECONDS), contact at its end.
export const handActuatorParams=z.object({actor:z.string(),target:z.string(),at:vec,opening:opening.optional(),stroke:stroke.optional(),slide:slide.optional(),passage:passage.optional(),op:op.optional(),hold:z.number().min(0).max(2).optional(),reach:z.number().min(.3).max(2).optional(),
 /** entry 42: `hand` names the free hand when the other one carries something; `release` a slower arm lowering (s) */ hand:z.enum(['left','right']).optional(),release:z.number().min(.3).max(2).optional(),
 /** entry 10: a bell pull: the hand tugs the rope down `length` m along `yaw`, the rope swinging by `angle` */ tug:z.object({length:z.number().positive().max(3),angle:z.number().positive().max(.6),yaw:z.number().finite(),seconds:z.number().min(.4).max(1.5)}).strict().optional()}).strict();

export type HandActuatorParams=z.infer<typeof handActuatorParams>;
export type HandActuatorMotion=Omit<HandActuatorParams,'actor'> & {startTick:number;actionId?:string;abortedAt?:number;abortWeight?:number};
