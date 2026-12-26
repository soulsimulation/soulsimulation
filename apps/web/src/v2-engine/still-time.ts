// #9657: a still world writes no part. Its pointer says up to when it is still, and through an edge that word is up to a
// second old, more than the picture the page holds. So once the world has said that it is still the page draws on, with
// everything as it last was: the bridge makes the chunks (bridge.ts), the reader's worker the rides' places for them.

/** A walker is silent for 0.2 s between two samples (0.25 s for one in a hundred): one that has said nothing for this long
 *  has stopped, world µs. As far as a chunk is made behind the world (bridge.ts BEHIND_US). */
export const STILL_US = 300_000;
/** The page draws on this far past the world's newest word, no further, world µs. Two words of a still world come at most
 *  2.0 s apart through the edge (measured in a replay of the reader); a world that says nothing for longer may be gone, and
 *  the picture stops then, as it did. */
export const GO_ON_US = 2_500_000;

/** Whether the world stands, by its word that nothing has happened up to `quietTo`: said after its newest part, which ended
 *  at `partTo` (null: the page came to a world already still), with nobody between two steps, the last taken at `movedTo`. */
export const stands = (quietTo: number, partTo: number | null, movedTo: number): boolean => partTo === null || (quietTo > partTo && quietTo >= movedTo + STILL_US);
