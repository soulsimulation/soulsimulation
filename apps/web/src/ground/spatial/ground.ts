// Ground in the engine (spec <eden4>/31 B1, lane L8). An entity world's
// terrain (ground/1 tiles from the world compiler) is the only height: a body
// on level 0 stands at the field's height, and what it meets there (walk,
// wade, swim, steep, outside) decides where it may route. The engine sees
// only this interface; the adapter (packages/engine-mars/src/ground-bridge.ts)
// builds it from @souls/ground. Absent in every authored world (Mars, Eden,
// Little Martians): their flat-level behaviour is untouched.

/** Height a swimmer's root keeps: the bed, or 1.2 m under the surface where deeper (as the shore controller). */
export const SWIM_ROOT_BELOW = 1.2;
