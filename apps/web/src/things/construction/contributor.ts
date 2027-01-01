// Progressive construction → navigation (spec §10 "construction must alter
// future navigation", §28 "Incomplete floor/stairs"). Plugged into Spatial via
// its `contributors` hook; re-run whenever navigation-relevant entity state
// changes (Spatial.sync keys on phase/pose/connections/support).
//   * every installed plywood sheet whose support chain is complete contributes
//     a walkable Surface at its top, on level round(y / 0.5) (adjacent sheets
//     merge in the raster); an unsupported sheet contributes nothing;
//   * every installed stair flight contributes its Link, usable only when all
//     treads are in and a landing exists (reason otherwise). The flight body is
//     an ordinary component obstacle (lower level only: it ends below the
//     deck's step band).
import type { Contributor } from '../../ground/spatial/service.ts';
import type { Link, Surface } from '../../../../../packages/protocol/src/spatial.ts';
import type { WorldState } from '../catalog/types.ts';
import { levelFor } from './access.ts';
import { flatObb, isPlywood, memberTop, supportProblems } from './deck.ts';
import { isStairFlight, stairLink } from './stairs.ts';
import { entitiesById } from '../catalog/entity-list.ts';

const sorted = (w: WorldState) => entitiesById(w);

export function deckSurfaces(w: WorldState): Surface[] {
  const out: Surface[] = [];
  for (const e of sorted(w)) {
    // standing sheets (wall panels, year builds phase B: wall.ts) are walls, not decks
    if (!isPlywood(e) || e.phase !== 'installed' || Math.abs(e.pose.roll ?? 0) > 0.1 || Math.abs(e.pose.pitch ?? 0) > 0.1 || supportProblems(w, e).length) continue;
    const y = memberTop(e);
    out.push({ id: `deck:${e.id}`, level: levelFor(y), y, obb: flatObb(e.pose, e), label: `deck ${y.toFixed(2)} m` });
  }
  return out;
}

export const progressiveContributor: Contributor = (world, base) => {
  const surfaces = deckSurfaces(world);
  const all = [...base.surfaces, ...surfaces];
  const links: Link[] = [];
  for (const e of sorted(world)) if (isStairFlight(e) && e.phase === 'installed') links.push(stairLink(world, e, all));
  return { surfaces, links };
};

