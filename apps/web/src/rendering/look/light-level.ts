// The look for a computer whose graphics card is weak (#10507): the same picture for less. It only ever lowers what a world
// asks for, so an effect the world does not have is not there either. Numbers alone: no program is linked for them.
import type { LookRecord } from './record.ts';

export function lighter(record: LookRecord): LookRecord {
  const { air, occlusion, glints, ground, plants } = record, most = Math.min, least = Math.max;
  return {
    ...record,
    // half the samples along a ray, and a quarter of the rays
    air: { ...air, steps: most(air.steps, 6), rows: most(air.rows, 216) },
    // one line of samples for each pixel in place of two
    occlusion: { ...occlusion, quality: 'lean' },
    glints: { ...glints, lamps: most(glints.lamps, 3) },
    // fewer small stones, and simpler ones
    ground: { ...ground, coarse: least(ground.coarse, 2) },
    plants: { ...plants, strayPx: least(plants.strayPx, 4) },
  };
}
