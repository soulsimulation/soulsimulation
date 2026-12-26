/** #10836: how far the sun's glint on water keeps its hue (gen-mesh/water.ts): 1 while the sun is under 8 degrees and all night, when
 *  only lamps glint (the moon lights no water) and a warm lamp should stay warm; 0 from 20 degrees up, where each channel has its own
 *  limit as ever: by day the glint stays an even pale white. The page's daylight says it; a file of its own, as a phone's first picture
 *  loads daylight without the world's shapes. */
export const GLINT_HUE = { value: 0 };
export function glintUnder(sunDegrees: number) { const t = Math.max(0, Math.min(1, (20 - sunDegrees) / 12)); GLINT_HUE.value = t * t * (3 - 2 * t); }
