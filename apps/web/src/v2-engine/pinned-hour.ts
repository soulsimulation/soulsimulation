// The hour a creator pins the sky at (`god time HH:MM`, #10091): field 91 on the world's own node, µs after local midnight.
// Of now it is read from the live nodes (world-env.ts `stagedHours`); of a moment looked back to from what the history
// recorded of that moment (#11306), so the past shows what watchers saw then and never tonight's hour.
import type { RecordedCarry } from './recorded-carry.ts';

type WorldNode = { parent?: string | null; sky?: Partial<Record<number, unknown>> };
/** The world's own node: the one in nothing that holds the sky (a kind's definition is in nothing either). */
export const isWorldNode = (n: WorldNode | null | undefined) => n?.parent === null && !!n.sky;

/** The hour that node pins, whole minutes after local midnight; null for the world's own time (`souls:live`, or none). */
export function pinnedHour(n: WorldNode | null | undefined): number | null {
  const us = Number(n?.sky?.[91] ?? NaN);
  return Number.isInteger(us) && us >= 0 && us < 86_400_000_000 ? Math.floor(us / 60_000_000) : null;
}

/** The palette a creator chose for the sky (`god sky --palette`, field 89: `souls:<name>`), as the layer's `state.sky.palette`
 *  names it; `clear-day` for a world that names none, null when its node is not known. */
export const skyPalette = (n: WorldNode | null | undefined): string | null => (n?.sky ? String(n.sky[89] ?? '').split(':').pop() || 'clear-day' : null);

type Recorded = Pick<RecordedCarry, 'nodes' | 'nodeAt'>;
const world = new WeakMap<Recorded, string>();
/** The world's own node at world µs `at` in a past window's records. */
function worldAt(recorded: Recorded | null | undefined, at: number): WorldNode | null {
  if (!recorded) return null;
  let id = world.get(recorded);
  if (id === undefined) { for (const [k, n] of recorded.nodes) if (isWorldNode(n)) { world.set(recorded, id = k); break; } }
  return id === undefined ? null : recorded.nodeAt(id, at) ?? null;
}
/** The hour pinned then, and the palette the sky had. */
export const pinnedHourAt = (recorded: Recorded | null | undefined, at: number): number | null => pinnedHour(worldAt(recorded, at));
export const skyPaletteAt = (recorded: Recorded | null | undefined, at: number): string | null => skyPalette(worldAt(recorded, at));
