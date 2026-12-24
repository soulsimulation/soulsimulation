// #10212: the look asks for several workers in the same second, when the page opens: for its plants, and for the far land. The
// page itself needs the processor then too, so all of the look shares these few seats. Whoever finds none waits.
/** So many workers of the look at once, and none more than half of what the computer has. */
export const SEATS = 3;
type Sit = (leave: () => void) => void;
const waiting: { sit: Sit; rank: number }[] = []; let taken = 0;
const room = () => Math.max(1, Math.min(SEATS, Math.floor((globalThis.navigator?.hardwareConcurrency ?? 4) / 2)));
function fill() { while (waiting.length && taken < room()) { let here = true; taken++; waiting.shift()!.sit(() => { if (!here) return; here = false; taken--; fill(); }); } }
/** Calls `sit` when there is a seat, at once if there is one now; `sit` is given what frees it again. Of those who wait the lowest
 *  `rank` goes first, then whoever came first: 0 is for what a visitor would see change most. Returns what gives up waiting. */
export function seat(sit: Sit, rank = 1): () => void {
  const one = { sit, rank }, before = waiting.findIndex((w) => w.rank > rank); waiting.splice(before < 0 ? waiting.length : before, 0, one); fill();
  return () => { const i = waiting.indexOf(one); if (i >= 0) waiting.splice(i, 1); };
}
