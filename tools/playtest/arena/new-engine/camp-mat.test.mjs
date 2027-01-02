import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { test } from 'node:test';
import { apply, effects, parentOf } from '../../../../packages/form-rules/src/effects.ts';
import { loadKinds } from '../../../../packages/form-rules/src/load.ts';
import { exportFacts, mapFor } from './world.mjs';

const root = resolve(import.meta.dirname, '../../../..');
const read = path => JSON.parse(readFileSync(path, 'utf8'));
const camp = 'worlds/templates/mars-camp.json';
const ref = 'mars-sleep-mat@1';

test('Camp gives four existing mats their own lying place without changing any placement', () => {
  const dir = mkdtempSync(join(tmpdir(), 'camp-mat-'));
  try {
    const map = mapFor(camp);
    const facts = read(exportFacts(camp, join(dir, 'mapped.json'), map));
    // Keep all other assignments for a like-for-like comparison with the earlier Camp.
    const prior = read(map);
    prior.rows = prior.rows.filter(row => row.def !== ref);
    const before = join(dir, 'before.json');
    writeFileSync(before, JSON.stringify(prior));
    const original = read(exportFacts(camp, join(dir, 'original.json'), before));
    const old = original.kinds.find(k => k.ref === ref);
    assert.equal(old.name, 'eden:mars_sleep_mat');
    assert.equal(old.hash, 'e82baf8d194cd1e499bbbbfee748b2cb3a570313bbef3632924f689b6a731acf');
    const kind = 'mars:bunkhouse_mat';
    assert.deepEqual(facts.kinds, original.kinds.map(k => k.ref === ref ? { ...k, name: kind } : k));
    assert.deepEqual(facts.things, original.things);

    const body = read(join(root, 'content/kinds/body/humanoid.json'));
    const kinds = loadKinds([join(root, 'content/kinds')]);
    assert.equal(kinds[old.name], undefined, 'old placements retain the legacy kind');
    const entry = kinds[kind];
    assert.equal(entry.motion.how, 'fixed');
    assert.deepEqual(Object.keys(entry.forms).sort(), ['get_up', 'lie', 'sleep']);
    assert.deepEqual(Object.keys(entry.slots), ['mat']);
    const slot = entry.slots.mat;
    assert.equal(slot.posture, 'lie');
    assert.equal(slot.admits, 'body');
    assert.equal(slot.most, 1);
    const side = entry.points[slot.stand];
    assert.equal(side.role, 'stand');
    assert.deepEqual(side.at_mm, [710, 0, 0]);
    const def = JSON.parse(facts.ground.defs.find(d => d.ref === ref).body);
    const mm = p => p.map(x => Math.round(1000 * x));
    assert.deepEqual(entry.geometry.bounds_mm, mm(def.size.box));
    assert.deepEqual(entry.looks.shape.shapes, def.make.args.shapes.map(s => ({
      ...s, at: mm(s.at), size: mm(s.size), round: Math.round(1000 * s.round)
    })));
    assert.deepEqual(entry.looks.shape.palette, def.palette);
    const mats = facts.things.filter(t => t.ref === ref);
    assert.deepEqual(mats.map(t => t.name).sort(), ['mat-1', 'mat-2', 'mat-3', 'mat-4']);
    const room = facts.things.find(t => t.name === 'bunkhouse');
    for (const [index, mat] of mats.entries()) {
      assert.equal(mat.parent, room.id);
      assert.deepEqual(mat.slots, [{ n: 1, id: 'mat', kind: 'bed', at: slot.at_mm, yaw: slot.yaw_mdeg ?? 0, capacity: 1 }]);
      checkRest(kinds, body.kind, kind, mats.map(t => t.id), mat.id, mats[(index + 1) % mats.length].id);
    }
  } finally { rmSync(dir, { recursive: true, force: true }); }
});

function checkRest(kinds, bodyKind, kind, ids, mat, other) {
  const soul = () => ({ kind: bodyKind, hands: { left: null, right: null } });
  let state = { actor: 'a', nodes: {
    room: { loose: ['a', 'b', ...ids] }, a: soul(), b: soul(),
    ...Object.fromEntries(ids.map(id => [id, { kind }]))
  } };
  let receipt = 0;
  const act = (actor, target, form, args = {}) => effects({
    state: { ...state, actor }, kinds, act: { this: target, form, args }, receipt: String(++receipt)
  });
  const accept = (result, event) => {
    assert.equal(result.verdict, 'yes');
    assert.equal(result.events[0].event, event);
    const once = apply(state, result);
    assert(once.ok);
    state = once.state;
    assert.deepEqual(apply(state, result), { ok: true, state, again: true });
  };
  const refuse = (result, reason) => {
    assert.equal(result.verdict, 'no');
    assert.equal(result.reason, reason);
    assert.deepEqual(apply(state, result).state, state);
  };
  const fixed = () => {
    for (const form of ['pick_up', 'push']) refuse(act('b', 'b', form, { thing: mat }), 'moves_by');
  };
  // A body lying down at the mat has neither claimed it nor slept in it.
  const floor = act('a', 'a', 'lie_down', { spot: mat });
  assert.equal(floor.verdict, 'yes');
  const lying = apply(state, floor).state;
  assert.deepEqual(parentOf(lying.nodes, 'a'), { node: 'room' });
  assert.deepEqual(lying.nodes[mat], state.nodes[mat]);
  fixed();
  accept(act('a', mat, 'sleep'), 'mars:fell_asleep');
  assert.deepEqual(parentOf(state.nodes, 'a'), { node: mat, slot: 'mat' });
  assert.deepEqual(state.nodes[mat].links.sleeper, ['a']);
  fixed();
  for (const form of ['sleep', 'lie']) refuse(act('b', mat, form), 'slot_taken');
  refuse(act('b', mat, 'get_up'), 'not_linked');
  accept(act('b', other, 'lie'), 'mars:lay_down');
  assert.deepEqual(parentOf(state.nodes, 'b'), { node: other, slot: 'mat' });
  accept(act('a', mat, 'get_up'), 'mars:got_up');
  assert.deepEqual(parentOf(state.nodes, 'a'), { node: 'room' });
  assert.deepEqual(state.nodes[other].links.sleeper, ['b']);
  accept(act('b', other, 'sleep'), 'mars:fell_asleep');
  assert.deepEqual(state.nodes[other].slots.mat, ['b']);
  assert.deepEqual(state.nodes[other].links.sleeper, ['b']);
  accept(act('b', other, 'get_up'), 'mars:got_up');
  accept(act('b', mat, 'sleep'), 'mars:fell_asleep');
  assert.deepEqual(state.nodes[mat].links.sleeper, ['b']);
}
