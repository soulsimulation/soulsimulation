// #9606: levels of detail of uploaded assets. detail-levels.ts draws them; its header says how an asset gets its levels.
import { registerLookFrame } from '../registry.ts';
import { tiered } from '../tiered.ts';
import { detailLevels, type AssetLevels } from '../detail-levels.ts';

export const detail = {
  /** Levels of assets whose own file names none (or others): `[{ of: 'dome-clay', levels: [{ asset: '<sha>', triangles: 600000 }] }]`. */
  levels: [] as readonly AssetLevels[],
  /** The coarsest level whose usual triangle edge is at most this many CSS pixels long, at the nearest part of the asset, is drawn. */
  edgePx: 8,
  /** A coarser level comes back only once its edges are this much shorter than that, so a camera at the switch does not flip. */
  hysteresis: 0.2,
  /** A level is fetched this many times farther out than it is drawn. */
  ahead: 1.6,
  /** Levels finer than the asset itself: never on phones. */
  finer: tiered(true, false),
};
registerLookFrame(detailLevels());
