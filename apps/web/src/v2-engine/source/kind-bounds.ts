// W2 (0.135): the size of each content kind that is a thing (`content/kinds`, `geometry.bounds_mm`; not an activity),
// by kind name. The build fills it (vite.config.ts `kindBounds`); outside the build (tests) it is empty.
export const KIND_BOUNDS: Record<string, number[]> = {};
// The places that say a content kind is a building plan (plan-entry.ts `planPlaces`), by kind name: neither table above
// nor below keeps an entry's own places. The build fills it, as it does the sizes.
export const KIND_PLANS: Record<string, import('../plan-entry.ts').PlanPlaces> = {};
// The content kinds with their own shape (`looks.shape`), as whole entries by kind name, in one data file the build writes
// beside the bundle (vite.config.ts `kindBounds`); null outside the build.
export const KIND_LOOKS_URL: string | null = null;
// Each content kind's state fields a look can read (bool, int, enum: `{lit: [28, 'bool']}`), by kind name, in one data
// file the build writes beside the bundle, for world-state.ts (`setKindFields`): what a thing's fields say of it, named
// by its entry. Null outside the build.
export const KIND_STATE_URL: string | null = null;
// Each content kind's one line for people (its entry's `text.card`) and its open words fields, by kind name, in one data file
// the build writes beside the bundle: read when a visitor first opens a thing's card (thing-facts.ts `kindCard`). Null
// outside the build.
export const KIND_CARDS_URL: string | null = null;

/** Entry slot numbers are one-based, in declaration order. A missing posture declares a standing place; it is not
 *  a seat. Public stream slot coordinates take precedence over these entry coordinates when present. */
export type BodySlot = { row: number[]; posture: 'stand' | 'sit' | 'lie'; /** #4932: the place the thing is driven from holds this, mm in the thing's own frame */ holds?: number[]; /** #11076: and what is round there, for the left hand and the right (round-thing.ts `roundAt`), mm in the thing's own frame */ rounds?: [import('../../../../../mars/viewer/app/engine-view/round-thing.ts').Round | null, import('../../../../../mars/viewer/app/engine-view/round-thing.ts').Round | null]; /** #11076: how thick its levers are where they are held (radius), mm */ thick?: number; /** #10414: and its two pedals, where its cranks are as built, mm in the thing's own frame */ pedals?: [number[], number[]]; /** #11068: and the two levers it is driven by, each its pivot and its hand's place as built, mm in the thing's own frame */ levers?: [[number[], number[]], [number[], number[]]]; /** #11134: the place hangs (hanging.ts): where it is hung, the line it turns about, and how far under that the place is, mm in the thing's own frame */ hang?: { pivot: number[]; axis: 'x' | 'z'; under: number; held?: true }; /** #4932: how high over the thing's base the feet of whoever sits there rest, mm */ feet?: number };
export const KIND_SLOTS: Record<string, BodySlot[]> = {};
// #7967: how many bodies may join a content kind's thing at once (the `most` of its links from bodies, summed), by kind
// name, for the kinds more than one may join: Explore lists a place holding one that many join as a gathering
// (named-locations.ts). The build fills it, as it does the sizes.
export const KIND_JOINS: Record<string, number> = {};
// #8371: what each content kind says it is as ground cover (its entry's `ground`: `{cover, palettes}`), by kind name, for
// the page's ground cover (ground-cover-recipe.ts), as the world publishes it with the kind. The build fills it.
export const KIND_COVER: Record<string, { cover: 'plants' | 'ground'; palettes?: string[] }> = {};
// #11679: what the library's own definition of a kind lacks to show the kind's state (shown-parts.ts `partsOf`), by that
// definition's ref. The build fills it.
export const KIND_PARTS: Record<string, import('./shown-parts.ts').ShownParts> = {};
