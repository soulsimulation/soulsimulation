// #11377: where the Souls are who could be a world's first scene, read off the stream's own records as they come, before anything is built or
// drawn. The page asks this once, for its opening (arrival-shot.ts): the camera can only travel to somebody near the overview.
import { isBody, placedOf } from '../v2-engine/world-state.ts';

type Node = NonNullable<ReturnType<Parameters<typeof placedOf>[0]['get']>> & { windDown?: { word: string }; course?: unknown };
export type Spot = readonly [x: number, z: number];

/** Each Soul who is awake and stands or sits somewhere (m); in a world where no body has a Soul, each body. Left out: who has wound down to
 *  sleep, and who rides on something under way, for the first scene is never of them. Null: not known, there are no records yet or
 *  somebody's place can't be worked out from them. */
export function soulsAt(nodes: ReadonlyMap<string, object> | null): Spot[] | null {
  if (!nodes?.size) return null;
  const all = nodes as ReadonlyMap<string, Node>, bodies = [...all.values()].filter((n) => n.parent !== null && isBody(n)), souls = bodies.filter((n) => n.soul), out: Spot[] = [];
  const rides = (n: Node) => { for (let up = all.get(n.parent!), d = 0; up && d < 32; up = up.parent === null ? undefined : all.get(up.parent), d++) if (up.course) return true; return false; };
  for (const n of souls.length ? souls : bodies) {
    if (n.windDown?.word === 'asleep' || rides(n)) continue;
    // (a body has no place of its own there, for what it holds: asked as a thing)
    const thing = { ...n, soul: null, kind: '' }, at = placedOf({ get: (id: string) => id === n.id ? thing : all.get(id) } as Parameters<typeof placedOf>[0], n.id);
    if (!at) return null;
    out.push([at.p[0], at.p[2]]);
  }
  return out;
}
