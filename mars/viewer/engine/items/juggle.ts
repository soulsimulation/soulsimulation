// Soul Actions #441 (W107): juggling three balls with real custody. The held set stays one item, in one hand, for the
// whole action; `juggle_v1` drives both hand points on the world tick. Every hand point and ball position is a pure
// function of the recorded `JuggleV1` and the tick, so live play, replay and every viewer agree. No ball physics: a
// 3-ball cascade (each throw lands in the other hand one dwell before that hand's next throw), no drops, no bounce.
// Stopping ends the throws, not the catches: what is in the air lands, the hands gather and come down, then it ends.
export * from './juggle-pattern.ts';

