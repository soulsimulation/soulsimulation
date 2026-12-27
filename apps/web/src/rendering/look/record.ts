// The look record: neutral defaults per group, a world's own values over them (worlds.ts), a phone's where they differ.
import type { PresetName } from './presets.ts';
import { forTier, type LookTier } from './tiered.ts';
import { subjects } from './groups/subjects.ts';
import { light } from './groups/light.ts';
import { environment } from './groups/environment.ts';
import { tone } from './groups/tone.ts';
import { glass } from './groups/glass.ts';
import { orbs } from './groups/orbs.ts';
import { reflections } from './groups/reflections.ts';
import { night } from './groups/night.ts';
import { volume } from './groups/volume.ts';
import { glints } from './groups/glints.ts';
import { halos } from './groups/halos.ts';
import { detail } from './groups/detail.ts';
import { surface } from './groups/surface.ts';
import { ceramic } from './groups/ceramic.ts';
import { plants } from './groups/plants.ts';
import { ground } from './groups/ground.ts';
import { dirt } from './groups/dirt.ts';
import { bloom } from './groups/bloom.ts';
import { occlusion } from './groups/occlusion.ts';
import { air } from './groups/air.ts';
import { bounce } from './groups/bounce.ts';
import { motion } from './groups/motion.ts';
import { sky } from './groups/sky.ts';
import { weather } from './groups/weather.ts';

export const LOOK_DEFAULTS = { subjects, light, environment, tone, glass, orbs, reflections, night, volume, glints, halos, detail, surface,
  ceramic, plants, ground, dirt, bloom, occlusion, air, bounce, motion, sky, weather };
export type LookRecord = typeof LOOK_DEFAULTS;
/** Values over the defaults: some groups, some fields of them. */
export type LookValues = { [G in keyof LookRecord]?: Partial<LookRecord[G]> };
/** One world's entry. `on`: the look is on for everyone who opens the world without `?look=`. `preset`: its values lie over
 *  the shared default and that preset (presets.ts); without one they lie over the neutral values, and nothing else does.
 *  `phone`: phones take these groups only, of all those layers, and the neutral values for the rest; without it, all of them. */
export type WorldLookEntry = LookValues & { on?: boolean; preset?: PresetName; phone?: readonly (keyof LookRecord)[] };
/** What of a world's entry counts on this tier. */
export function entryFor(tier: LookTier, { on, phone, ...values }: WorldLookEntry): WorldLookEntry {
  const strange = phone?.find((group) => !Object.hasOwn(LOOK_DEFAULTS, group)); if (strange) throw Error(`look: no group '${strange}'`);
  return { on, ...(tier === 'phone' && phone ? Object.fromEntries(Object.entries(values).filter(([group]) => phone.includes(group as keyof LookRecord))) : values) };
}

/** Plain values for one tier: the defaults, then each layer over them. An unknown group or field throws (a typo would
 *  otherwise do nothing, silently). */
export function resolveLook(tier: LookTier, ...layers: readonly LookValues[]): LookRecord {
  const out: Record<string, Record<string, unknown>> = {};
  for (const [group, fields] of Object.entries(LOOK_DEFAULTS)) out[group] = Object.fromEntries(Object.entries(fields).map(([k, v]) => [k, forTier(v, tier)]));
  for (const layer of layers) for (const [group, fields] of Object.entries(layer)) {
    if (group === 'on' || group === 'preset' || group === 'phone') continue;
    if (!Object.hasOwn(out, group)) throw Error(`look: no group '${group}'`);
    for (const [k, v] of Object.entries(fields ?? {})) {
      if (!Object.hasOwn(out[group], k)) throw Error(`look: no field '${group}.${k}'`);
      out[group][k] = forTier(v as unknown, tier);
    }
  }
  return out as unknown as LookRecord;
}
