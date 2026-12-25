import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { inputPath } from './input-path.mjs';

const revisions = new Map([
  ['mars:deck_single', [13, '596e1bda4d284630bdd601c8316e34f8e07d9bcae03a4181c71802b742229887']],
  ['mars:deck_row_2_storey_2', [43, '7849929daba2813aefa1a378b9afde9abcaa3c58db7576f26202611170d704d7']],
  ['mars:shade_site', [5, '0ce3c7fc5d626e057225dfc611ae974be32f98092a1d3c855c226ca6ea032444']],
]);

export function readPlan(kind, bytes = readFileSync(inputPath(kind))) {
  const [count, pin] = revisions.get(kind) ?? [];
  if (createHash('sha256').update(bytes).digest('hex') !== pin) throw new Error(`unexpected revision of ${kind}`);
  const plan = JSON.parse(bytes);
  if (plan.kind !== kind || Object.keys(plan.slots).length !== count) throw new Error(`wrong plan for ${kind}`);
  return plan;
}
