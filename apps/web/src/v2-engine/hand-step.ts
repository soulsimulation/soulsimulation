// #8850: the entity layer asks on every frame, before its log of diffs, what goes into or out of a hand on the picture's
// tick (WorldEntityLayer applyEdge). The v2 page answers (picture-hands.ts); until it does, and on any other page, nothing.
import type { LayerLike, WorldDiff } from './world-state.ts';

type Step = (layer: LayerLike, tick: number, again: boolean) => WorldDiff[];
let step: Step | null = null;
export const setHandStep = (s: Step | null): void => { step = s; };
export const handStep = (layer: LayerLike, tick: number, again = false): readonly WorldDiff[] => step?.(layer, tick, again) ?? [];

// #12113: a world's first scene has none of what creators placed (source/stream-scene.ts); the stream's same message
// brought that too, and the layer asks for it before it chooses what the world opens on or builds anything.
let first: ((layer: LayerLike) => WorldDiff | null) | null = null;
export const setFirstStep = (s: typeof first): void => { first = s; };
export const firstStep = (layer: LayerLike): WorldDiff | null => first?.(layer) ?? null;
