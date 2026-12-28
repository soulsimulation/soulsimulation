import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { test } from 'node:test';
import { exportFacts, mapFor } from './world.mjs';
import { entriesIn } from '../../../../v2/tools/import-eden/export/with.ts';
import { effects, apply, parentOf } from '../../../../packages/form-rules/src/effects.ts';

const root = resolve(import.meta.dirname, '../../../..');
const read = path => JSON.parse(readFileSync(path, 'utf8'));
const camp = 'worlds/templates/mars-camp.json';
const items = [
  ['mars-sketch-pad@1', 'sketch-pad', 'mars:sketch_pad', '65f26bd06376e3ffdacee9668c196601cf08e2d280238aab664a0e0e4b45c770'],
];

test('Camp pad keeps its identity and supports a free-hand pickup, replay and full-hand refusal', () => {
  const dir = mkdtempSync(join(tmpdir(), 'camp-pad-'));
  try {
    const entries = entriesIn(join(root, 'content/kinds'));
    const body = read(join(root, 'content/kinds/body/humanoid.json'));
    const facts = read(exportFacts(camp, join(dir, 'mapped.json'), mapFor(camp)));
    const original = read(exportFacts(camp, join(dir, 'plain.json')));
    for (const [ref, name, kind, hash] of items) {
      const matches = facts.things.filter(t => t.ref === ref);
      assert.equal(matches.length, 1);
      assert.equal(matches[0].name, name);
      assert.equal(facts.kinds.find(k => k.ref === ref).hash, hash);
      assert.deepEqual(matches[0], { ...original.things.find(t => t.name === name), entry: kind });
      const entry = entries.get(kind).entry;
      assert.equal(entry.motion.how, 'one_hand');
      assert.deepEqual(entry.forms, {});
      for (const full of [false, true]) {
        const state = { actor: 'a', nodes: {
          room: { loose: ['a', 'item'] }, item: { kind },
          a: { kind: body.kind, hands: { left: full ? 'x' : null, right: 'y' } }, x: { kind }, y: { kind },
        } };
        const result = effects({ state, kinds: { [body.kind]: body, [kind]: entry },
          act: { this: 'a', form: 'pick_up', args: { thing: 'item' } }, receipt: 'pickup' });
        const done = apply(state, result);
        assert.ok(done.ok);
        if (full) {
          assert.equal(result.reason, 'no_free_hand');
          assert.deepEqual(done.state, state);
        } else {
          assert.deepEqual(parentOf(done.state.nodes, 'item'), { node: 'a', hand: 'left' });
          assert.deepEqual(apply(done.state, result), { ok: true, state: done.state, again: true });
        }
      }
    }
  } finally { rmSync(dir, { recursive: true, force: true }); }
});
