// #11868: where a world's Souls are, read off the stream's own records as they come, before anything is built or drawn. The page asks this once, for
// the place it opens on: of a world's settlements one where somebody lives (heart.ts).
import { isBody, placedOf } from '../v2-engine/world-state.ts';

type Node = NonNullable<ReturnType<Parameters<typeof placedOf>[0]['get']>>;
export type Spot = readonly [x: number, z: number];

/** Each Soul, awake or asleep (m); in a world where no body has a Soul, each body. Left out: whose place can't be worked out from the
 *  records there are, as of one in somebody's arms. */
export function soulsAt(nodes: ReadonlyMap<string, object> | null): Spot[] {
  const all = (nodes ?? new Map()) as ReadonlyMap<string, Node>, bodies = [...all.values()].filter((n) => n.parent !== null && isBody(n)), souls = bodies.filter((n) => n.soul);
  return (souls.length ? souls : bodies).flatMap((n) => {
    // (a body has no place of its own there, for what it holds: asked as a thing)
    const thing = { ...n, soul: null, kind: '' }, at = placedOf({ get: (id: string) => id === n.id ? thing : all.get(id) } as Parameters<typeof placedOf>[0], n.id);
    return at ? [[at.p[0], at.p[2]] as const] : [];
  });
}
