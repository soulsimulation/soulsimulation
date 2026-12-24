// The watering can (Soul Actions entry 34): where it is held, filled, poured and hung, and a planter's growth stages.
// The page reads these on its first load; the definitions built from them (watering-can.ts) are not wanted there, so they stay apart.
/** Litres a full can holds; one pour gives at most POUR_LITRES (three pours empty a full can). */
export const CAN_LITRES = 10, POUR_LITRES = 4;
/** The can's handle grip (where the palm closes, the crown of the arched handle) and the rose (where the water leaves).
 *  The def's origin is right under the grip (the drum's centre is 6 cm ahead), so the can hangs the same whatever its yaw. */
export const CAN_GRIP: [number, number, number] = [0, 0.39, 0], CAN_ROSE: [number, number, number] = [0.465, 0.352, 0];
/** The filler opening on top of the can (the tap's water goes in here). */
export const CAN_OPENING: [number, number, number] = [0.115, 0.27, 0];
/** The hook (local): where the can's handle grip rests on its arm when it hangs, clear of the post. */
export const HOOK_PEG: [number, number, number] = [0, 1.226, 0.22];
/** Growth stages of a planter@2 (state `growth`, a whole number); a word each for nearby perception. */
export const GROWTH_STAGES = ['seed', 'sprout', 'leafy', 'flowering', 'fruiting'] as const;
