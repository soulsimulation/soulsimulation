// What a world's things add to its walkable scene.
import type { WorldState } from '../../things/catalog/types.ts';
import { type Link, type Obstacle, type SpatialScene, type Surface } from '../../../../../packages/protocol/src/spatial.ts';

export type SceneContribution = { obstacles?: Obstacle[]; surfaces?: Surface[]; links?: Link[] };
/** Mars-specific construction semantics can contribute walkable decks / stairs (see construction/). */
export type Contributor = (world: WorldState, base: SpatialScene) => SceneContribution;
