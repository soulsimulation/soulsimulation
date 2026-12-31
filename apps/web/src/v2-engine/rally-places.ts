// #11834: which places of an entry belong to a rally, and to which side. The build says it in its shortened copy of the entry (vite.config.ts
// `pageRally`), which has neither slots nor roles; an entry a creator made comes whole from the world and is read here by the page.
type Entry = { rally?: unknown; state?: Record<string, { type?: string; n?: number; values?: unknown }>; slots?: Record<string, { admits?: unknown; posture?: unknown }>; roles?: Record<string, { places?: { slots?: unknown }; turn?: { field?: string } }> };

/** For each slot of an entry, in its order, the role that hits from there, null at any other: a standing place of a role whose turn the enum
 *  field `turn` says by the role's name, in an entry that counts the hits in `strokes`. Undefined where nobody can play a rally. */
export function rallyPlaces(entry: unknown): (string | null)[] | undefined {
  const e = entry as Entry | null, turn = e?.state?.turn;
  if (!e || e.state?.strokes?.type !== 'int' || turn?.type !== 'enum' || !Array.isArray(turn.values)) return undefined;
  if (Array.isArray(e.rally)) return e.rally as (string | null)[];
  const roles = e.roles, sides = Object.entries(e.slots ?? {}).map(([name, s]) => s?.admits !== 'body' || s.posture === 'sit' || s.posture === 'lie' ? null
    : (turn.values as string[]).find((r) => { const slots = roles?.[r]?.places?.slots; return roles?.[r]?.turn?.field === 'turn' && Array.isArray(slots) && slots.includes(name); }) ?? null);
  return sides.some(Boolean) ? sides : undefined;
}
