// #12050: the camp's two toilet cabins are closed blocks with their doors drawn on, so they offer no seat and no flush:
// they go by a building's entry, as the showers beside them do. A toilet one can sit on keeps its own (`eden:toilet`).
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

const root = resolve(import.meta.dirname, '../../../..'), json = (f) => JSON.parse(readFileSync(join(root, f), 'utf8'));
const files = (dir) => readdirSync(join(root, dir), { withFileTypes: true })
  .flatMap((e) => (e.isDirectory() ? files(join(dir, e.name)) : e.name.endsWith('.json') ? [join(dir, e.name)] : []));
const entries = new Map(files('content/kinds').map(json).filter((d) => d?.format === 'souls-entry/1').map((d) => [d.kind, d]));
const row = (def) => json('content/worlds/mars/map.json').rows.find((r) => r.def === def);

test("the camp's toilet cabins offer neither a seat nor a flush, and go by the entry of the showers beside them", () => {
  const cabins = row('mars-fidelity-toilet-1@1'), showers = row('mars-fidelity-showers@1');
  assert.equal(cabins.placed, 2);
  assert.deepEqual([cabins.entry, cabins.forms], [showers.entry, showers.forms]);
  assert.deepEqual(Object.keys(entries.get(cabins.entry).forms ?? {}), []);
});

test('a toilet of its own still has both', () => {
  const { forms } = entries.get('eden:toilet');
  assert.ok(forms.sit && forms.flush);
});
