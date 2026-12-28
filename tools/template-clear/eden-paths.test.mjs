// Check Eden's baked paving, including its full width on bends. The ordinary clearance
// check skips area objects, so a walk could run straight through a fenced court.
import assert from 'node:assert/strict';
import test from 'node:test';
import { boxOf, corners, factsOf, groundOf, inside } from './clear.mjs';

const { things, ground } = factsOf('eden-2026');
const named = new Map(things.map(t => [t.name, t]));
const paths = things.filter(t => t.ref.startsWith('core-footpath@'));
const plots = things.filter(t => /^core-(tennis-court|football-pitch|garden-bed|flower-garden)@/.test(t.ref));
const height = groundOf(ground);
const footprint = (t, s) => corners(boxOf(t, s, height)).map(([x, z]) => [x * 1000, z * 1000]);

// World shapes are already in millimetres in the same frame. Take each pair of
// cross sections separately, since a tight bend can fold a whole outline over itself.
function strips(t) {
  return t.floors.flatMap(({ polygon: p }) => {
    assert.equal(p.length % 2, 0, t.name);
    return Array.from({ length: p.length / 2 - 1 }, (_, i) => [p[i], p[i + 1], p.at(-2 - i), p.at(-1 - i)]);
  });
}

const side = ([x, z], [u, v], [a, b]) => (u - x) * (b - z) - (v - z) * (a - x);
function overlap(p, q) {
  if (p.some(a => inside(q, ...a)) || q.some(b => inside(p, ...b))) return true;
  // A walk can cross a narrow bed without a single corner of either inside the other.
  return p.some((a, i) => q.some((b, j) => {
    const c = p.at(i - 1), d = q.at(j - 1);
    return side(a, c, b) * side(a, c, d) < 0 && side(b, d, a) * side(b, d, c) < 0;
  }));
}

test('paving stays outside sports grounds, the playground fence and cultivated beds', () => {
  const areas = new Map(plots.map(t => [t.name, t.shape.area]));
  areas.set('park-playground-fence', named.get('park-playground-fence').shape.path);
  assert.ok(areas.has('sports-tennis-1') && areas.has('sports-tennis-2'));
  assert.ok(paths.length && areas.has('land-farm-wheat'));
  const hits = [];
  for (const path of paths) {
    const pavement = strips(path);
    for (const [name, area] of areas) {
      if (pavement.some(p => overlap(p, area))) hits.push([path.name, name]);
    }
  }
  assert.deepEqual(hits, []);
});

test('each arm of the promenade still joins it, including the harbour turn', () => {
  const walk = strips(named.get('land-east-promenade'));
  for (const name of ['land-commons-east-gate', 'land-south-avenue', 'land-old-town-south-walk', 'land-harbour-approach', 'land-resort-promenade']) {
    assert.ok(strips(named.get(name)).some(q => walk.some(p => overlap(p, q))), name);
  }
});

test('street furniture and other freestanding solids leave the courts and beds clear', () => {
  const hits = [];
  for (const t of things) {
    if (t.parent || t.worldShape || !t.solids?.length) continue;
    const feet = t.solids.filter(s => {
      const b = boxOf(t, s, height), y = height(b.x, b.z);
      return b.y1 > y + 0.1 && b.y0 < y + 1.5;
    }).map(s => footprint(t, s));
    for (const plot of plots) {
      if (feet.some(p => overlap(p, plot.shape.area))) hits.push([t.name, plot.name]);
    }
  }
  assert.deepEqual(hits, []);
});

test('the walk from the commons clears the hexagonal pavilion posts', () => {
  const walk = strips(named.get('land-commons-east-gate')), pavilion = named.get('eden-hex-pavilion');
  for (const post of pavilion.solids) {
    const p = footprint(pavilion, post);
    assert.ok(!walk.some(q => overlap(p, q)), 'paving under a pavilion post');
  }
});

test('the commons walk goes around the tea house posts and the parasol table', () => {
  const walk = strips(named.get('land-commons-east-gate'));
  for (const name of ['eden-tea-house', 'street-parasol-table-gardentable-2']) {
    const thing = named.get(name);
    assert.ok(thing?.solids?.length, name);
    for (const solid of thing.solids) {
      const outline = footprint(thing, solid);
      assert.ok(!walk.some(section => overlap(section, outline)), name);
    }
  }
});

test('the pond opens at its jetty and at the landing of its punt, and nowhere else', () => {
  const kerb = named.get('park-pond-stone-kerb'), jetty = named.get('land-park-pond-jetty').shape.path;
  // where the engine moors the pond's punt (v2/crates/sim/src/courses/punts.rs): the dry end of its plank
  const landing = [-6500, 103900];
  assert.deepEqual(kerb.openings.map(o => o.state), ['open', 'open']);
  const [bank, deck] = kerb.openings.map(o => o.at);
  assert.ok(Math.hypot(bank[0] - landing[0], bank[1] - landing[1]) < 1800, 'the way to the landing');
  assert.ok(deck[1] === jetty[0][1] && deck[0] < jetty[0][0] && deck[0] > jetty[1][0], 'the way to the jetty');
});
