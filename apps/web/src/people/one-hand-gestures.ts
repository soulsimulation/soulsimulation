import { DRAWS } from '../v2-engine/draws.generated.ts';
import { keepOwn, oneHanded } from '../things/own-drawings.ts';
/** #6028: the one-hand gestures of the page's moves (take-gestures.ts) whose pose is drawn on one arm, right-handed in
 *  activityFrame; drawn on the arm the world's record names (a point that is aimed has its own, humans.ts). A
 *  handshake, a high five and a fist bump too (#10451): the engine records the right hand their content touches with, and the
 *  left while the right holds something. On its own, without
 *  imports but the drawing files' data, so the take code reads it without the pose code. #6486: a drawing made of keys
 *  with a goal for the right hand alone (content/draws) is one too, by its activity id; so is a world's own (#10933). */
const ONE_HAND = new Set(['wave', 'touch', 'operate', 'reach', 'handshake', 'high-five', 'fist-bump', 'point',
  ...Object.entries(DRAWS).filter(([, d]) => d.keys?.every((k) => k.hands && !k.hands[0] && k.hands[1])).map(([, d]) => d.activity!)]);
export const ONE_HAND_GESTURES: ReadonlySet<string> = ONE_HAND;
keepOwn(ONE_HAND, oneHanded);
/** #10373: the drawings of moves that go on until they are ended. Where one of them works with one hand (the other rests or
 *  is free: eating), it is drawn on the hand the record of that move names, which it keeps while the other hand does something. */
const GOES_ON = new Set(Object.values(DRAWS).filter((d) => d.loop && d.activity).map((d) => d.activity!));
export const LOOPED: ReadonlySet<string> = GOES_ON;
keepOwn(GOES_ON, (d) => d.loop);
/** #12300: the activities in which both hands hold a thing and carry the whole body, which hangs from it or is held up on it: from the move's
 *  contact until it lets go. */
export const HANGS_BY_HANDS: ReadonlySet<string> = new Set(['pull-ups', 'dips']);
