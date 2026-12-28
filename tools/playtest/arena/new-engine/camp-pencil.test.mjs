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

test('the Camp pencil keeps its place and points along the hand when carried', () => {
  const entry = read(join(root, 'content/kinds/art/drawing_pencil.json'));
  const ops = read(join(root, camp)).batches.flatMap(b => b.ops);
  const def = ops.find(o => o.op === 'define' && o.def.name === 'mars-pencil' && o.def.version === 2).def;
  const shape = def.make.args.shapes[0];
  const look = entry.looks.shape.shapes[0];
  assert.equal(shape.kind, 'cyl');
  assert.equal(look.kind, shape.kind);
  assert.equal(shape.roll, Math.PI / 2);
  assert.equal(look.roll, 90000);
  assert.equal(shape.pitch ?? 0, 0);
  assert.equal(look.pitch ?? 0, 0);
  assert.equal(look.h, shape.h * 1000);
  assert.equal(look.r, shape.r * 1000);
  assert.deepEqual(look.at, shape.at.map(n => n * 1000));
  assert.deepEqual(entry.points.grip.at_mm, [-40, 5, 0]);
  assert.deepEqual(entry.geometry.bounds_mm, [look.h, 50, Math.max(50, 2 * look.r)]);
  assert.deepEqual(def.size.box.map(n => n * 1000), entry.geometry.bounds_mm);
});

test('the same pencil picks up in one free hand and stays put when both are full', () => {
  const dir = mkdtempSync(join(tmpdir(), 'camp-pencil-'));
  try {
    const entries = entriesIn(join(root, 'content/kinds'));
    const body = read(join(root, 'content/kinds/body/humanoid.json'));
    const facts = read(exportFacts(camp, join(dir, 'mapped.json'), mapFor(camp)));
    const original = read(exportFacts(camp, join(dir, 'plain.json')));
    const kind = 'mars:drawing_pencil';
    const pencils = facts.things.filter(t => t.ref === 'mars-pencil@2' || t.name === 'sketch-pencil');
    assert.equal(pencils.length, 1);
    const [pencil] = pencils;
    assert.equal(pencil.ref, 'mars-pencil@2');
    assert.equal(pencil.name, 'sketch-pencil');
    // Existing fixture IDs at the default export seed. Counter-rotate the new local x axis onto the old table z axis.
    assert.equal(pencil.id, 'e_ceaf277e');
    assert.equal(pencil.parent, 'e_29a17685');
    assert.equal(pencil.slot.id, 'top');
    assert.deepEqual(pencil.pose, [150, 760, -300, 90000]);
    assert.deepEqual(pencil, { ...original.things.find(t => t.name === pencil.name), entry: kind });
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
  } finally { rmSync(dir, { recursive: true, force: true }); }
});
