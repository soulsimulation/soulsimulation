import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { admits, joinErrors, parseEntry } from './format.mjs';
import { groundMarks, libraryKinds } from './plan.mjs';

const kinds = libraryKinds();
const raw = readFileSync(new URL('../../content/kinds/carpentry/timber_trellis.json', import.meta.url), 'utf8');
const plan = JSON.parse(raw);
const bents = ['bent_first', 'bent_middle', 'span_second_bent'];
const rails = ['rail_first_left', 'rail_first_right', 'span_second_left', 'span_second_right'];
const ordered = [...bents.slice(0, 2), ...rails.slice(0, 2), bents[2], ...rails.slice(2)];
const slots = plan.slots;
const edges = ordered.flatMap(place => (slots[place].joins ?? []).map(join => ({ place, ...join })));
const partAt = place => kinds.get(slots[place].kinds[0]);

test('trellis has seven sorted, single-part places and one normal build child', () => {
  assert.deepEqual(parseEntry(raw).errors, []);
  assert.deepEqual(joinErrors(plan, kinds), []);
  assert.equal(plan.kind, 'mars:timber_trellis');
  assert.equal(plan.owner, 'thing');
  assert.deepEqual(Object.keys(slots), ordered);
  assert.deepEqual([...ordered].sort(), ordered);
  assert.deepEqual(plan.children, { build: { kind: 'mars:carry_activity', most: 1 } });
  assert.deepEqual(plan.motion, { how: 'fixed' });
  for (const place of ordered) {
    const kind = bents.includes(place) ? 'mars:timber_bent' : 'mars:timber_rail';
    assert.deepEqual(slots[place].kinds, [kind]);
    const other = bents.includes(place) ? 'mars:timber_rail' : 'mars:timber_bent';
    assert.equal(admits(plan, place, kind).ok, true);
    assert.equal(admits(plan, place, other).ok, false);
    assert.equal(slots[place].most, 1);
    assert.equal(slots[place].turn_mdeg ?? 0, 0);
    assert.equal(slots[place].approach_mdeg, undefined);
  }
});

test('all eight distinct reciprocal points meet exactly, with opposite yaw and admitted link limits', () => {
  const used = new Set(), destinations = new Map();
  assert.deepEqual(rails.map(place => slots[place].joins.map(j => j.to)), [
    [bents[0], bents[1]], [bents[0], bents[1]], [bents[1], bents[2]], [bents[1], bents[2]],
  ]);
  assert.equal(edges.length, 8);
  for (const { place, to, own, its } of edges) {
    const rail = partAt(place), bent = partAt(to);
    const [a, b] = [rail.points[own], bent.points[its]];
    assert.deepEqual([a.role, b.role], ['joint', 'joint']);
    assert.deepEqual([a.connector, a.mates], [b.mates, b.connector]);
    assert.deepEqual(a.at_mm.map((n, i) => n + slots[place].at_mm[i]), b.at_mm.map((n, i) => n + slots[to].at_mm[i]));
    assert.equal((360000 + a.yaw_mdeg - b.yaw_mdeg) % 360000, 180000);
    assert.equal(rail.links.joint.from, bent.kind);
    assert.equal(slots[place].joins.length, rail.links.joint.most);
    for (const key of [`${place}/${own}`, `${to}/${its}`]) {
      assert.ok(!used.has(key), key);
      used.add(key);
    }
    const degree = (destinations.get(to) ?? 0) + 1;
    assert.ok(degree <= rail.links.joint.most_per);
    destinations.set(to, degree);
  }
  assert.deepEqual(bents.map(place => destinations.get(place)), [2, 4, 2]);
});

test('the placed parts match the plan extent, touch at joints and have no interior box intersection', () => {
  const boxes = ordered.map(place => {
    const [x, y, z] = slots[place].at_mm;
    const [w, h, d] = partAt(place).geometry.bounds_mm;
    return [[x - w / 2, y, z - d / 2], [x + w / 2, y + h, z + d / 2]];
  });
  const mins = [0, 1, 2].map(axis => Math.min(...boxes.map(([low]) => low[axis])));
  const maxs = [0, 1, 2].map(axis => Math.max(...boxes.map(([, high]) => high[axis])));
  assert.deepEqual(mins, [-900, 0, -3150]);
  assert.deepEqual(maxs, [900, 2000, 3150]);
  assert.deepEqual(plan.geometry.bounds_mm, maxs.map((n, i) => n - mins[i]));
  for (const [i, [lo, hi]] of boxes.entries()) {
    for (const [j, [otherLo, otherHi]] of boxes.entries()) {
      if (j <= i) continue;
      assert.ok(!lo.every((n, k) => Math.max(n, otherLo[k]) < Math.min(hi[k], otherHi[k])),
        `${ordered[i]} intersects ${ordered[j]}`);
    }
  }
  assert.deepEqual(plan.looks.shape, groundMarks(plan, kinds));
  assert.deepEqual(plan.looks.shape.shapes.map(shape => shape.tint), ['foot', 'foot', 'foot', 'line', 'line', 'line', 'line']);
});

test('the first span has enough workers to brace before the third standing part', () => {
  const carry = kinds.get('mars:carry');
  const activity = carry.roles;
  assert.deepEqual(Object.keys(activity).filter(key => activity[key].need === 'required'), ['front', 'back']);
  assert.equal(activity.side.need, 'optional');
  assert.equal(carry.state.member_steps.default, 'assembly');
  assert.deepEqual(['front', 'back', 'side'].map(role => carry.links[role].most), [1, 1, 4]);
  const braced = (bent, done) => {
    const part = partAt(bent);
    const braces = new Set(Object.values(part.points).flatMap(p => p.brace ? [p.brace] : []));
    const need = part.state.brace_levels?.default ?? 1;
    return [...braces].every(brace => new Set(edges.filter(e => e.to === bent && done.has(e.place))
      .map(e => part.points[e.its]).filter(p => p.brace === brace).map(p => p.at_mm[1])).size >= need);
  };
  const done = new Set();
  const free = [];
  for (const place of ordered) {
    const held = bents.filter(bent => done.has(bent) && !braced(bent, done))
      .reduce((count, bent) => count + partAt(bent).state.hold_crew.default, 0);
    free.push(4 - held);
    assert.ok(free.at(-1) >= partAt(place).state.carry_crew.default, place);
    done.add(place);
  }
  assert.deepEqual(free, [4, 3, 2, 2, 4, 3, 3]);
  assert.ok(bents.every(bent => braced(bent, done)));
});

test('existing rails cannot substitute for the sheet seats of a plywood platform', () => {
  const invalid = { slots: {
    sheet: { kinds: ['mars:plywood_sheet'], joins: [{ to: 'rail', own: 'edge_front', its: 'cloth_seat' }] },
    rail: { kinds: ['mars:timber_rail'] },
  } };
  assert.match(joinErrors(invalid, kinds)[0].reason, /connectors do not mate/);
  assert.equal(kinds.get('mars:plywood_sheet').links.joint.from, 'mars:two_by_four');
  assert.equal(kinds.get('mars:two_by_four').links.joint.from, 'mars:deck_beam');
});
