import { WorldModel } from '@souls/world-compiler';
import { madeOf } from '../gen-mesh/own-ground.ts';

type Snapshot = Parameters<typeof WorldModel.fromSnapshot>[0];
type Look = { ground?: { palette?: string }; sky?: { mood?: unknown[] } };
/** `snapshot`'s model without its things. A world state knows the palettes by name only: colours of the ground's own, laid
 *  on a palette's name, and a sky's of its own (#11569) are drawn by the page, so the model has them after its check. */
export function emptyModel(snapshot: Snapshot): WorldModel {
  const own = snapshot.state as Look, floor = own.ground?.palette, state = floor === undefined ? snapshot.state : { ...snapshot.state, ground: { ...own.ground, palette: madeOf(floor) } } as Snapshot['state'];
  const model = WorldModel.fromSnapshot({ ...snapshot, state, entities: [] }, undefined, undefined, { lazyIndex: true });
  model.state = { ...model.state, ...(floor === undefined ? {} : { ground: { palette: floor } }), sky: { ...model.state.sky, ...(own.sky?.mood ? { mood: own.sky.mood } : {}) } } as WorldModel['state'];
  return model;
}

/** Build the same lazy-index model as fromSnapshot, yielding between entity batches. The model stays private until
 * complete, so a renderer or socket diff can never observe missing parents/names. The lazy index uses the final set. */
export async function snapshotModel(snapshot: Snapshot, signal: AbortSignal, yieldTask: () => Promise<unknown>): Promise<WorldModel> {
  signal.throwIfAborted();
  const model = emptyModel(snapshot);
  let until = performance.now() + 6;
  for (let i = 0; i < snapshot.entities.length; i++) {
    model.insert(snapshot.entities[i]);
    if ((i & 255) === 255 && performance.now() >= until && i + 1 < snapshot.entities.length) {
      await yieldTask(); signal.throwIfAborted(); until = performance.now() + 6;
    }
  }
  return model;
}
