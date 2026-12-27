// #11343: how much room a sleeper on the ground takes up, by its own look. Apart from asleep-ground.ts, which every page of a world loads:
// only the page's bridge asks this, and it has the looks already.
import { legacyPreset, resolveLook, type Look } from '../humanoid/look.ts';
import { MIDDLE, SITS, SITS_DOWN, type Room } from './asleep-ground.ts';

const BAG: Partial<Record<Look['bag'], number>> = { backpack: .22, satchel: .2 };
/** What this body takes up, asleep and as it sits down: a woman's figure and a tall one put their feet further out, and what one carries on
 *  the back, or a broad back, reaches behind; a satchel hangs beside the hips, and on broad ones far out (measured on the drawn
 *  figures). Without a look it is the default person its id picks. */
export function roomOf(look: unknown, entity: string): Room {
  let l: Look; const own = look as { family?: string; params?: unknown; radius?: number } | undefined;
  // #11440: a floating body doesn't sit: it sinks where it hovers, and needs the room under itself (a little less than its radius, by which the world keeps it from walls)
  if (own?.family === 'floater') { const under = { from: 0, to: 0, round: Math.max(.1, (own.radius ?? .35) - .05) }; return { asleep: under, down: under }; }
  try { l = resolveLook(own?.params ?? { preset: legacyPreset(entity) }); } catch { return MIDDLE; }
  const tall = l.height - 1.75, fem = l.frame === 'fem', back = (BAG[l.bag] ?? 0) * l.height / 1.75 + .4 * Math.max(0, l.weight - 1);
  const beside = l.bag === 'satchel' ? .3 * Math.max(0, l.weight - 1) * l.height / 1.75 : 0;
  return { asleep: { round: SITS.round + beside, from: SITS.from - back, to: Math.max(SITS.to, fem ? .34 + .56 * tall : .09 + .44 * tall) }, down: { ...SITS_DOWN, from: -Math.max(0, back + .32 * tall) } };
}
