// The look for a computer whose graphics card is weak (#10507): the same picture for less. It only ever lowers what a world
// asks for, so an effect the world does not have is not there either. Numbers alone: no material's program changes.
import type { LookRecord } from './record.ts';

export function lighter(record: LookRecord): LookRecord {
  const { air, detail, glints, ground, light, occlusion, picture, plants } = record, most = Math.min, least = Math.max;
  return {
    ...record,
    // shapes that weigh more than a weak card should hold are never fetched
    detail: detail.levels.some((a) => a.levels.some((l) => l.whole)) ? { ...detail, levels: detail.levels.map((a) => ({ ...a, levels: a.levels.filter((l) => !l.whole) })) } : detail,
    // half the samples along a ray, and a quarter of the rays
    air: { ...air, steps: most(air.steps, 6), rows: most(air.rows, 216) },
    // one line of samples for each pixel in place of two
    occlusion: { ...occlusion, quality: 'lean' },
    // half of what a pixel asks of the sun's two maps near by, and half of what the picture's buffers weigh
    light: { ...light, reads: most(light.reads, 8) },
    picture: { ...picture, edges: most(picture.edges, 2) },
    glints: { ...glints, lamps: most(glints.lamps, 3) },
    // fewer small stones, and simpler ones
    ground: { ...ground, coarse: least(ground.coarse, 1.4) },
    plants: { ...plants, strayPx: least(plants.strayPx, 4) },
  };
}
