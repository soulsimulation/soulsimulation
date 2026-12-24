// The versions of a world's ground (ground-time.ts) as creators shape it. A version shares every tile that did not change with
// the one before it, so that ground-maker.ts exchanges only the tiles that differ. Loaded with the first edit.
import { tileKey } from '@souls/ground';
import { groundTime, heightsOf, ownTiles, type GroundField, type Heights } from './ground-time.ts';

/** What a ground differs in from the one before it: the new heights of a tile, or null where it has none any more. */
export type GroundChange = [key: string, heights: Float32Array | null][];

const equal = (a: Float32Array | undefined, b: Float32Array): boolean => {
  if (!a) return false; if (a === b) return true;
  for (let i = 0; i < b.length; i++) if (a[i] !== b[i]) return false;
  return true;
};
/** The tiles in which two grounds differ. */
export function differs(a: Heights, b: Heights): GroundChange {
  const out: GroundChange = [];
  if (a === b) return out;
  for (const [k, h] of b) if (a.get(k) !== h) out.push([k, h]);
  for (const k of a.keys()) if (!b.has(k)) out.push([k, null]);
  return out;
}
/** A ground with some tiles changed; the same ground when there are none. */
export function changed(a: Heights, tiles: GroundChange): Heights {
  if (!tiles.length) return a;
  const out = new Map(a);
  for (const [k, h] of tiles) if (h) out.set(k, h); else out.delete(k);
  return out;
}
/** Takes the present ground as the stream has named it again. Whether anything in it is new. */
export function streamed(ground: GroundField): boolean {
  const live = groundTime.now, look = ground.tilesChanged && new Set(ground.tilesChanged); if (!live) return false;
  const tiles: GroundChange = [], has = new Set<string>();
  for (const [tx, tz, bytes] of ownTiles(ground)) {
    const k = tileKey(tx, tz); has.add(k); if (look && !look.has(k)) continue;
    const h = heightsOf(bytes); if (!equal(live.get(k), h)) tiles.push([k, h]);
  }
  if (!has.size) return false; // a ground of another tile size, or none: the page keeps what it draws
  for (const k of live.keys()) if (!has.has(k)) tiles.push([k, null]);
  groundTime.now = changed(live, tiles);
  return tiles.length > 0;
}
