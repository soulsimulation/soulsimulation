// The bodies the world moves by itself, by the name of their look. A look's code is loaded only when a world has one.
import type { Object3D, Texture } from 'three';
import type { Ahead, Ground, State } from './bugbot/walk.ts';
import { picturePart } from '../start/drawn-part.ts';

export type { Ahead, Ground, State };
/** One body on the page. Put `object` into the scene once and call `step` once a frame; it finds its own place from the state. */
export type Creature = {
  object: Object3D;
  /** Its size against the largest of its kind. */
  size: number;
  /** Fulfilled once it can be seen: its shape and glaze are made in a worker, a few seconds after the first one is asked for. */
  ready: Promise<void>;
  /** `dt` in seconds of world time. Give a new state each time: the last one is kept, and one number missing in it spoils the body until a
   *  state says `fresh`. A pause of more than a quarter of a second, or a clock set back by as much, puts it down anew.
   *  `at(t)` answers where the body is at world time `t` (ms), in a new object each time: for what lies ahead, or null where that is not
   *  known, and also for the moments BETWEEN the last step and this one, because a slow frame is walked in short parts. If it answers null
   *  there, that frame is made in one piece and the legs come apart at 30 frames a second and below. */
  step(state: State, dt: number, at: Ahead): void;
  dispose(): void;
};
export type Options = {
  /** The height of the ground the page draws at x, z (metres); `y` is the height the world gives there. laid-ground.ts makes such an answer. Without it `y` holds. */
  ground?: Ground;
  /** What shiny parts mirror at x, y, z, filtered as three filters an environment; null: the scene's own. Asked now and then, not every frame. */
  mirror?(x: number, y: number, z: number): { map: Texture; strength: number } | null;
  /** Else both follow from the seed. */
  size?: number; colouring?: string;
};
export type Look = { make(seed: number, options?: Options): Creature };

export const LOOKS: Readonly<Record<string, () => Promise<Look>>> = {
  'look:bugbot': () => picturePart('Bugbots', () => import('./bugbot/make.ts')),
};
/** The look of that name, or null if the page has none. */
export const loadLook = (name: string): Promise<Look | null> => Object.hasOwn(LOOKS, name) ? LOOKS[name]() : Promise.resolve(null);
