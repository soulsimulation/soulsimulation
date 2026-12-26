// What of the history the page's sound asks for: whose it is, and how fast the past plays. Apart from history.ts, whose code a page
// without a world would fetch for its sound alone.
import type { V2History } from './history.ts';

/** K3: how fast the page plays recorded time (1, 2, 4 or 8 times the world's); LiveWorld's replay reads it. */
let speed = 1;
export const playSpeed = () => speed;
export const setPlaySpeed = (x: number) => { speed = [1, 2, 4, 8].includes(x) ? x : 1; };

/** The page's past-time source while it shows a moved world (LiveWorld's rewind asks it first), else null. */
let current: V2History | null = null;
export const v2History = () => current;
/** history.ts's setV2History, which also stops the one before, is the page's way to set it. */
export const keepHistory = (h: V2History | null) => { current = h; };
