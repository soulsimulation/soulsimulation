import { type Vec2 } from '../../../../../packages/protocol/src/math.ts';
export const DRAWING_MARK_TICKS = 20;
/** Eight bounded line segments of a hypothetical desert shelter study, pad-local metres. */
export const DRAWING_MARKS: readonly (readonly [Vec2, Vec2])[] = [
  [
    [-0.075, 0.035],
    [0.075, 0.035],
  ],
  [
    [0.075, 0.035],
    [0.075, -0.025],
  ],
  [
    [0.075, -0.025],
    [0, -0.065],
  ],
  [
    [0, -0.065],
    [-0.075, -0.025],
  ],
  [
    [-0.075, -0.025],
    [-0.075, 0.035],
  ],
  [
    [-0.075, 0.035],
    [-0.025, 0.035],
  ],
  [
    [-0.025, 0.035],
    [-0.025, 0],
  ],
  [
    [-0.025, 0],
    [0.025, 0],
  ],
];
export const DRAWING_TOTAL_TICKS = DRAWING_MARKS.length * DRAWING_MARK_TICKS;

