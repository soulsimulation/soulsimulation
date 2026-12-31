// The stair links of a construction, which the page asks for the components of a recording (take-replay.ts): a flight counts as
// a way up only with all its treads and a landing, and says what is missing. The worlds are recorded once (`source` says from what).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { progressiveContributor } from './contributor.ts';
import type { SpatialScene } from '../../../../../packages/protocol/src/spatial.ts';
import type { WorldState } from '../catalog/types.ts';

const { base, states } = JSON.parse(readFileSync(new URL('./construction-stairs.json', import.meta.url), 'utf8')) as
  { base: SpatialScene; states: { name: string; entities: WorldState['entities']; surfaces: unknown; links: unknown }[] };

test('the floors and stair links of a construction are the recorded ones at each moment of its building', () => {
  for (const { name, entities, surfaces, links } of states)
    assert.deepEqual(JSON.parse(JSON.stringify(progressiveContributor({ entities } as WorldState, base))), { surfaces, links }, name);
  const reason = (i: number) => (states[i].links as { usable: boolean; reason?: string }[]).map((l) => [l.usable, l.reason]);
  assert.deepEqual([0, 1, 2, 3].map(reason), [
    [[false, 'treads 1–10 missing; no landing at top']], [[false, 'treads 3, 7 missing; no landing at top']],
    [[false, 'treads 3, 7 missing']], [[true, undefined]]]);
});
