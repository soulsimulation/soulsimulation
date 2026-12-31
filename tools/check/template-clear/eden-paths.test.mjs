// Check Eden's baked paving, including its full width on bends. The ordinary clearance
// check skips area objects, so a walk could run straight through a fenced court.
import { readFileSync } from 'node:fs';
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

test('the hill lane, and both ways up to it from the railway bed, climb no edge on their full width, and meet', () => {
  const ways = ['land-hill-village-lane', 'walk-join-railway-bed', 'walk-old-10to11-n2'], y = (x, z) => height(x / 1000, z / 1000);
  for (const name of ways) {
    const floor = strips(named.get(name)), all = floor.flat();
    const steps = floor.flatMap(([a, b, c, d]) => [[a, b], [d, c]]).map(([p, q]) => Math.abs(y(...p) - y(...q)) / Math.max(1, Math.hypot(p[0] - q[0], p[1] - q[1]) / 1000));
    assert.ok(all.length && Math.max(...steps) < 0.6, `${name}: ${Math.max(...steps).toFixed(2)} m on one metre`);
  }
  const bed = strips(named.get('railway-bed')), lane = strips(named.get(ways[0]));
  for (const name of ways.slice(1)) for (const end of [bed, lane]) assert.ok(strips(named.get(name)).some((p) => end.some((q) => overlap(p, q))), name);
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

test('the pond opens at its jetty, at the landing of its punt and at the way to the harbour', () => {
  const kerb = named.get('park-pond-stone-kerb'), jetty = named.get('land-park-pond-jetty').shape.path;
  // Where the engine moors the pond's punt, from the row that asks it (every_punt_lies_at_its_landing): an opening can
  // itself move the punt, so after a change of the kerb that row is to be run too.
  const row = readFileSync(new URL('../../../v2/crates/worldd/tests/eden.rs', import.meta.url), 'utf8').match(/"the park pond", \[(-?[\d.]+), (-?[\d.]+)\]/);
  const punt = [Number(row[1]) * 1000, Number(row[2]) * 1000], far = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]);
  const openings = kerb.openings.map(o => o.at);
  assert.equal(openings.length, 3);
  assert.deepEqual(kerb.openings.map(o => o.state), ['open', 'open', 'open']);
  // the plank's dry end is 3.1 m from the punt's middle; the opening is a step behind it
  assert.equal(openings.filter(at => far(at, punt) < 3100 + 1800).length, 1, 'the way to the punt');
  assert.equal(openings.filter(([x, z]) => z === jetty[0][1] && x < jetty[0][0] && x > jetty[1][0]).length, 1, 'the way to the jetty');
  assert.equal(openings.filter(at => far(at, [-6000, 121600]) < 100).length, 1, 'the way to the harbour');
});
