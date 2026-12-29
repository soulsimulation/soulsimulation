// #9606: levels of detail of uploaded assets. detail-levels.ts draws them; its header says how an asset gets its levels.
import { registerLookFrame } from '../registry.ts';
import { tiered } from '../tiered.ts';
import { detailLevels, type AssetLevels } from '../detail-levels.ts';
import { inView } from '../in-view.ts';
import { manyFiles, type ManyFiles } from '../many-files.ts';

export const detail = {
  /** Which assets have levels: `[{ of: 'dome-clay', levels: [{ file: '<sha or address>', triangles: 600000 }] }]`. */
  levels: [] as readonly AssetLevels[],
  /** Things drawn from many files, each with its own levels, while their record says so (../many-files.ts). Name the things in LOOK_MANY
   *  (../first-names.ts) too. */
  many: [] as readonly ManyFiles[],
  /** The coarsest level whose usual triangle edge is at most this many CSS pixels long, at the nearest part of the asset, is drawn. */
  edgePx: 8,
  /** A coarser level comes back only once its edges are this much shorter than that, so a camera at the switch does not flip. */
  hysteresis: 0.2,
  /** A level is fetched this many times farther out than it is drawn. */
  ahead: 1.6,
  /** Levels finer than the asset itself: never on phones. */
  finer: tiered(true, false),
};
registerLookFrame(manyFiles());
registerLookFrame(detailLevels());
registerLookFrame(inView());
