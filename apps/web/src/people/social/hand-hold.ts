// Entry 35 (packet 44): two Souls holding hands. Consent lives in the edge ledger (an offer, then an acceptance); this is
// the body side. Public body state `human.handHold` on BOTH bodies (take field `handHold`, never controller context):
//   with    the other body
//   hand    which of MY hands holds (the inner one: the body on the left holds with its right hand)
//   offered the tick an offered hand began to go out (the host waiting for an answer)
//   since   the tick the two hands began to meet (both bodies get the same tick)
//   joined  the tick they are in each other, where the world says when they touch; without it since + JOIN_SECONDS
//   release the tick letting go began (both bodies); the state is removed RELEASE_SECONDS later (stepHandHolds)
// The viewer draws the inner arms to one shared point between the two drawn bodies, so the palms meet whatever the bodies
// do; the engine only places the bodies (side by side, GAP apart) and keeps them so while one of them walks:
//   - the walker's own walk_to step moves its partner beside it in the same tick (followHand, called from walk.ts), so the
//     follower never lags a tick behind; it publishes its own walk speed, so both strides and walk eases match;
//   - a turn before a walk turns the pair about its middle (mode 'turn'), so neither walks into the other.
// A pair that stops being a pair (a body gone or seated, asleep, riding, too far apart) is let go by stepHandHolds.

/** Body points side by side (m): shoulder to shoulder with a hand's width between (the walk planner keeps 2r = 0.56 m). */
export const HAND_GAP = 0.62;
/** The inner hands travel to each other (the viewer's reach), then hold. */
export const JOIN_SECONDS = 1.8;
/** The hands part and both arms come back down. */
export const RELEASE_SECONDS = 0.9;
/** An offered hand goes out this far (the viewer), and waits. */
export const OFFER_SECONDS = 1.9;
/** The state stays this long after the arms are down, so the viewer can fade idle gestures back in (no pop). */
export const HAND_STATE_TAIL = 2.6;

export type HandHoldState = { with: string; hand: 'left' | 'right'; offered?: number; since?: number; joined?: number; release?: number; why?: string;
  /** The two stand face to face, not side by side: their hands meet beside the line between them. */
  facing?: true;
  /** The body does a pose of its own meanwhile, on the world's beat (a dance hand in hand): the joined hands go with it. */
  moves?: true };

