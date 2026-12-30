// A tall turned body needs its own walk box. A trim panel on the front leaves the shaft
// open behind it, and a bowl on a pedestal needs both the bowl and the pedestal.
// These two definitions are upright throughout. Leave the historical kit and all other
// uses of lathe (including open structures) alone.
import vocab from '../vocab-2.json' with { type: 'json' };
import type { DefInput } from '../../schemas.ts';

function upright(name: string): DefInput {
  const source = vocab.find(d => d.name === name && d.version === 1);
  if (!source) throw new Error(`Missing ${name}@1`);
  const next = structuredClone(source) as unknown as DefInput;
  next.version = 2;
  if (next.make.kind !== 'gen' || next.make.gen !== 'kit/2') throw new Error(`Expected a kit for ${name}`);
  const parts = next.make.args?.shapes as { kind: string; collide?: boolean }[];
  for (const part of parts) if (part.kind === 'lathe') part.collide = true;
  // Keep 341 mm for the standard body and ground clearance even at minimum depth (0.8 × 430 mm).
  for (const slot of next.slots ?? []) if (slot.kind === 'stand') slot.p[2] = 0.700;
  return next;
}

export default [upright('core-postbox'), upright('core-drinking-fountain')];
