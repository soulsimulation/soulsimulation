export type SeededLook = Record<string, string | number>;
export const PARTS: Readonly<Record<'face' | 'hair' | 'top' | 'bottom' | 'shoes', readonly string[]>>;
export const RANGES: Readonly<Record<string, readonly [number, number]>>;
export const HEADGEAR: ReadonlySet<string>;
export const PLAIN: {readonly face: readonly string[]; readonly hair: readonly string[]};
export const SEEDED_RECIPE_HAIR: Readonly<Record<'masc' | 'fem', readonly (readonly [string, number])[]>>;
export function seedOf(id: string): number;
export function appearanceFromSeed(seed: number, given?: {frame?: 'masc' | 'fem'}): SeededLook;
