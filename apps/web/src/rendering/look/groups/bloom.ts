// #9616: the scene in half-float, and what the lens does with what is brighter than white.
import { registerLookPass } from '../registry.ts';

export const bloom = {
  /** Draw the scene in half-float even when no pass asks for it: for comparing the two. */
  halfFloat: false,
};

registerLookPass({ id: 'bloom', order: 900, gives: 'light', enlarge: 'smooth', wants: (record) => record.bloom.halfFloat, draw: () => null });
