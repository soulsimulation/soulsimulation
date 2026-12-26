// Where Build's own page has just shown a box for a thing it asked for (god-ui/edit-preview.ts). The box said where it will
// stand, so the thing appears there, and does not fall into its place from above (creator-kinds.ts `inPlace`). Interface
// only: nothing here is in the world, and a page that shows no box leaves this empty.
let spot: { p: readonly number[]; until: number } | null = null;
/** How near (m) to the asked place a new thing counts as the one asked for: the world keeps whole micrometres. */
const NEAR = 0.02;
/** An edit waits no longer for its answer than this (creator-socket.ts `ANSWER_WITHIN_MS`), and then for its part. */
const KEPT_MS = 20_000;

/** The place a box stands at now, metres in the world's frame; null when it is gone. */
export const setPreviewed = (p: readonly number[] | null, now = Date.now()): void => { spot = p && { p: [...p], until: now + KEPT_MS }; };
/** Whether a box stands at `p`. */
export const previewedAt = (p: readonly number[], now = Date.now()): boolean =>
  !!spot && now < spot.until && Math.hypot(p[0]! - spot.p[0]!, p[1]! - spot.p[1]!, p[2]! - spot.p[2]!) < NEAR;
