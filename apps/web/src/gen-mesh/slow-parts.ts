// Alone in its file, so that looking back (v2-engine/things-then.ts) can ask it without the builder of looks (vocab-look.ts).
import type { LookRow } from '../../../../packages/form-rules/src/looks.ts';
import type { MeshCtx } from './registry.ts';

/** How long the slowest part of a looks table takes from one state to the next, µs (0: each is there at once). */
export const slowest = (table: readonly LookRow[]): number => Math.max(0, ...table.map((r) => r.over_us ?? 0));
/** #11563: the same for a thing of this def. */
export const slowestOf = (def: MeshCtx['def'] | undefined): number => { const table = def?.make?.kind === 'gen' ? def.make.args?.looks_table : null; return Array.isArray(table) ? slowest(table as LookRow[]) : 0; };
