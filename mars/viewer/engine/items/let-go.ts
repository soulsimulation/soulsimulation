// Soul Actions entry 43 (entry 41's finding for M04): before a hand reaches for something, the body lets an idle gesture
// go (folded arms, a hand at the hair) and only then reaches. One finite, recorded pause: the body stands as it is for
// `seconds`; viewers fade the gesture out on this record's clock, and the reach that follows starts from plain standing
// (humans.ts: a reach right after a let-go fades no gesture of its own). The record stays on the body after the pause
// (as an ended hand transfer's does) so the next reach knows it was preceded; the next let-go overwrites it.
export type LetGoV1 = { startTick: number; seconds: number };
