// #12041: the hands of whoever plays a thing whose entry says where they go and what they do there (`points.<name>.plays`). Nothing here knows an
// instrument by its name: a neck and strings across the body, strings between two hands, bars under two sticks come out of the points alone.
// Fetched as somebody plays such a thing (activity-poses.ts).
import type { ActivityFrame, HandGoal, Meet } from './activity-poses.ts';
import { pianoLanes, pianoNotes } from './piano-score.ts';

/** What a hand does at its point: the fingers on it from above (a key); at strings; round it (a neck, a tube); the flat hand on it; a stick on it. */
export type Does = 'press' | 'pluck' | 'hold' | 'strike' | 'beat';
/** Where a hand goes, m from the body's ground point: how far ahead, how high, how far to its right; and what it does there. */
export type PlayedHand = readonly [number, number, number, Does];
/** The left and the right one; null: that hand is not needed. */
export type PlayedHands = readonly [PlayedHand | null, PlayedHand | null];

type V = readonly [number, number, number]; // ahead, up, right
const plus = (a: V, b: V, k = 1): V => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k];
const dot = (a: V, b: V) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: V, b: V): V => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = (a: V, or: V = [1, 0, 0]): V => { const l = Math.hypot(...a); return l > 1e-6 ? [a[0] / l, a[1] / l, a[2] / l] : or; };
/** `a` without what of it runs along `n`. */
const beside = (a: V, n: V): V => unit(plus(a, n, -dot(a, n)));
const S = (x: number) => { const k = Math.max(0, Math.min(1, x)); return k * k * (3 - 2 * k); };

/** The arms come to the thing, and away from it, over this long, s. */
export const PLAYED_FADE = 0.6;
/** A hand is up again this long after its note, and sets out this long before the next, s. */
const UP_AFTER = 0.22, DOWN_BEFORE = 0.12;
/** How far down on its note a hand is, 0 to 1, from before it is heard until after: the notes the piano's hands play. */
function downAt(seed: string, t: number, hand: 0 | 1): number {
  return Math.max(0, ...pianoNotes(seed, t - UP_AFTER, t + DOWN_BEFORE).filter((n) => n.hand === hand).map((n) => 1 - S(t >= n.t ? (t - n.t) / UP_AFTER : (n.t - t) / DOWN_BEFORE)));
}
/** Of a stick in the hand (`placeProp`, `drumsticks`): how far ahead of the palm its tip is, and how far below, m. */
const STICK = [0.268, 0.058] as const;
/** Lower than this, m, whoever stands bends to it; and how far before the instrument's middle its strings are, for one drawn in the hands (makeProp). */
const STANDS_TO = 0.85, STRINGS_OVER = 0.05;

/** One hand at its point: where the palm is, which way the fingers run and the palm faces, and which way from the shoulder the elbow is. `other`: the other hand's. */
function handAt([ahead, up, right, does]: PlayedHand, other: PlayedHand | null, s: 1 | -1, down: number, lane: number, t: number): { palm: V; fingers: V; faces: V; elbow: V; curl: number } {
  const at: V = [ahead, up, right], to: V = other ? [other[0], other[1], other[2]] : at, inward: V = [0, 0, -s];
  const line = unit(plus(at, to, -1), [0, 0, s]); // from the other hand to this one: a neck runs so
  if (does === 'hold') {
    // from beneath what lies across the body, from its own side what stands upright; the fingers go round the far side
    const steep = line[1] ** 2, faces = beside([-0.3, 1 - steep, -s * 1.5 * steep], line), way = cross(line, faces), fingers = way[0] < 0 ? plus([0, 0, 0], way, -1) : way;
    return { palm: plus(plus(at, faces, -0.035), line, 0.4 * lane), fingers, faces, elbow: [0, -1, 0.3 * s], curl: 0.75 };
  }
  if (does === 'pluck' && other?.[3] === 'hold') {
    // across the body: the hand comes over the front of the strings, its palm to the player, and goes across them
    const face = beside([-1, 0, 0], line), way = cross(line, face), low = way[1] > 0 ? plus([0, 0, 0], way, -1) : way, stroke = 0.045 * Math.sin(t * 6);
    return { palm: plus(plus(at, face, -0.05), low, stroke), fingers: unit(plus(plus(low, line, -0.6), line, -stroke * 5)), faces: face, elbow: [0, -0.8, s], curl: 0.35 };
  }
  if (does === 'pluck') return { palm: [ahead - 0.09 - 0.035 * down, up, right + s * 0.02], fingers: unit([1, 0.12, -0.12 * s]), faces: inward, elbow: [-0.1, -0.7, 0.8 * s], curl: 0.3 + 0.35 * down };
  const flat = { faces: [0, -1, 0] as V, fingers: unit([1, -0.12, -0.1 * s]), elbow: [-0.2, -1, 0.45 * s] as V };
  if (does === 'press') return { ...flat, palm: [ahead - 0.09, up + 0.045 + 0.028 * (1 - down), right + lane], curl: 0.35 };
  if (does === 'beat') return { ...flat, palm: [ahead - STICK[0], up + STICK[1] + 0.1 * (1 - down), right + 0.6 * lane], curl: 0.8 };
  return { ...flat, palm: [ahead - 0.05, up + 0.03 + 0.12 * (1 - down), right], curl: 0 }; // strike, and a word of a later day
}

/** The frame `f` with both hands at the thing, `size` times its kind's. `seconds`: world time, `t` that of this body; `since`, `released`, `priorAge` as an activity's. */
export function playedFrame(f: ActivityFrame, hands: PlayedHands, size: number, { seated, seconds, t, id, since, released, priorAge }: { seated: boolean; seconds: number; t: number; id: string; since?: number; released?: number; priorAge?: number }): ActivityFrame {
  const k = S((released ?? since ?? PLAYED_FADE) / PLAYED_FADE), weight = released === undefined ? k : S((priorAge ?? PLAYED_FADE) / PLAYED_FADE) * (1 - k), lanes = pianoLanes(id, seconds);
  const goals: [HandGoal | null, HandGoal | null] = [null, null], meet: [Meet | null, Meet | null] = [null, null], curl: [number, number] = [0, 0];
  for (const i of [0, 1] as const) {
    const h = hands[i], s = i ? 1 : -1; if (!h) continue;
    const { palm, fingers, faces, elbow, curl: c } = handAt(h, hands[1 - i], s, downAt(id, seconds, i), lanes[i], t), own = ([a, u, r]: V): HandGoal => [a, s * r, u];
    goals[i] = [0, 0, 0]; curl[i] = c; meet[i] = { k: 1, off: own(palm), fingers: own(fingers), faces: own(faces), elbow: own(elbow) };
  }
  const low = Math.min(...hands.map((h) => h?.[1] ?? Infinity));
  Object.assign(f, { hands: goals, meet, curl, handWeights: [weight, weight], look: 0.25 * weight, lean: (seated ? 0.05 : 0.04 + Math.max(0, Math.min(0.5, 1.5 * (STANDS_TO - low)))) * weight });
  if (hands.some((h) => h?.[3] === 'beat')) f.sticks = [hands[0]?.[3] === 'beat', hands[1]?.[3] === 'beat'];
  const [n, b] = hands[0]?.[3] === 'hold' ? hands : [hands[1], hands[0]];
  if (n?.[3] === 'hold' && b?.[3] === 'pluck') {
    const line = unit([n[0] - b[0], n[1] - b[1], n[2] - b[2]]), body = plus([b[0], b[1], b[2]], beside([-1, 0, 0], line), STRINGS_OVER * size);
    f.across = { neck: [n[0], n[2], n[1]], body: [body[0], body[2], body[1]], size };
  }
  return f;
}
