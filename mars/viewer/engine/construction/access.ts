// Deck level ids of a height.

export const LEVEL_STEP = 0.5; // m: deck level ids are round(y / LEVEL_STEP) — stable, height-derived
export const levelFor = (y: number) => Math.round(y / LEVEL_STEP);
