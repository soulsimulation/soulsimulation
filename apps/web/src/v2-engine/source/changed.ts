// X1 (0.134): copied from v2/web/src/source/changed.ts, so the old page's stream reader needs nothing from v2/web.
/** More changed nodes than this in one part are read from one snapshot rather than one query each, where the replica
 * cannot answer several nodes in one query (an older one). */
export const BULK = 64;

/**
 * Reads the nodes a part changed. `many` (the replica's query 7, #4684) reads them all in one call, at a cost that follows
 * the part, not the world; it returns null where the replica cannot answer it. Without it, a part that changes many
 * nodes (a whole world's first part: about ten thousand in full Eden) reads them from one snapshot, which holds the same
 * values for the same live nodes, and a smaller one queries each. A changed id that is no longer live is listed as removed.
 */
export function readChanged<I, V, R>(
  ids: readonly I[],
  key: (id: I) => string,
  one: (id: I) => V,
  snapshot: () => Map<string, V>,
  rec: (v: V) => R,
  many?: (ids: readonly I[]) => Map<string, V> | null,
): { nodes: R[]; removed: string[] } {
  const nodes: R[] = [], removed: string[] = [];
  const read = (all: Map<string, V>) => {
    for (const id of ids) {
      const v = all.get(key(id));
      if (v) nodes.push(rec(v)); else removed.push(key(id));
    }
    return { nodes, removed };
  };
  const some = ids.length ? many?.(ids) : null;
  if (some) return read(some);
  if (ids.length > BULK) return read(snapshot());
  for (const id of ids) {
    try { nodes.push(rec(one(id))); } catch { removed.push(key(id)); }
  }
  return { nodes, removed };
}

/** How many nodes of a whole world are read at once. */
export const WORLD_BATCH = 512;

/** Every live node of the replica's copy in id order, each through `rec` as it is read: the ids (its query 5: every node it has
 *  had since its baseline), then the nodes a few hundred at a time (query 7). One snapshot of them all is the same nodes, but
 *  costs a big world's worker 60 MB of WASM memory that is never given back and as much again in Maps, which a phone does not have
 *  (#8120). `snapshot` where the replica does not answer (an older one). Query 5 names what changed ABOVE a version: a node of
 *  version 0 would be left out, but a baseline gives every node its own version, and nothing in the engine writes a 0. */
export function everyNode<R>(query: (which: number, arg: unknown) => unknown, snapshot: () => Map<number, unknown>[], rec: (v: Map<number, unknown>) => R): R[] {
  type Id = [Uint8Array, number | bigint];
  const order = ([a, m]: Id, [b, n]: Id) => { for (let i = 0; i < a.length && i < b.length; i++) if (a[i] !== b[i]) return a[i]! - b[i]!; return a.length - b.length || (m < n ? -1 : m > n ? 1 : 0); };
  try {
    const ids = (query(5, 0) as [Id, unknown][]).map(([id]) => id).sort(order), out: R[] = [];
    for (let i = 0; i < ids.length; i += WORLD_BATCH) for (const v of query(7, ids.slice(i, i + WORLD_BATCH)) as Map<number, unknown>[]) out.push(rec(v));
    if (out.length) return out;
  } catch { /* an older replica: below */ }
  return snapshot().map(rec);
}
