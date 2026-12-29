// How high the door thing (core/door@2) stands in a building's bare doorway: what sets it there (building-doors.ts) and what draws the
// wall round it (the page's building worker, which carries no layout code) ask here. Metres.
const FRAME_H = 2.33, POSTS = 2.23, SY = [0.9, 1.3] as const;

/** Its stretch in height for a doorway `height` high. */
export const doorStretchY = (height: number): number => Math.round(Math.min(SY[1], Math.max(SY[0], height / FRAME_H)) * 100) / 100;
/** How high over the storey's floor its posts end: its foot is on the building's base, `floor0` below that floor (#11801). */
export const doorPostsEnd = (height: number, floor0: number): number => POSTS * doorStretchY(height) - floor0;
