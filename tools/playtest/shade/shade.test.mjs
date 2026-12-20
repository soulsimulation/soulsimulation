// The Mars College camp template's shade yard: exported with the Mars map, its copies are the carpentry kinds a crew
// builds with, each named and where the trial expects it; and the trial's steps keep the shade's order.
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { REPO_ROOT } from '../../lib/paths.mjs';
import { runner, templateFacts } from '../rack-bay/rack-bay.mjs';
import { AT, LABELS, between, buildFour, buildSix, takeDown } from './shade.mjs';
const entry = (name) => JSON.parse(readFileSync(join(REPO_ROOT, 'content/kinds/carpentry', `${name}.json`), 'utf8'));

test('the template exports its shade yard in the carpentry kinds, each named, where the trial expects it', () => {
  const dir = mkdtempSync(join(REPO_ROOT, '.local', 'shade-yard-'));
  try {
    const f = JSON.parse(readFileSync(templateFacts({ out: dir }), 'utf8'));
    const kind = Object.fromEntries(f.kinds.map((k) => [k.ref, k.name]));
    const yard = f.things.filter((t) => /^mars:(shade_site|timber_bent|timber_rail|shade_cloth)$/.test(kind[t.ref]));
    assert.deepEqual(yard.map((t) => [t.name, kind[t.ref]]).sort(), [
      ['shade-cloth', 'mars:shade_cloth'], ['shade-site', 'mars:shade_site'], ['timber-bent-1', 'mars:timber_bent'],
      ['timber-bent-2', 'mars:timber_bent'], ['timber-rail-1', 'mars:timber_rail'], ['timber-rail-2', 'mars:timber_rail']]);
    const at = Object.fromEntries(yard.map((t) => [t.name, [t.world[0] / 1000, t.world[2] / 1000]]));
    assert.deepEqual(at['shade-site'], AT.site);
    assert.deepEqual([at['timber-bent-1'], at['timber-bent-2']], AT.bents);
    assert.deepEqual([at['timber-rail-1'], at['timber-rail-2']], AT.rails);
    assert.deepEqual(at['shade-cloth'], AT.cloth);
  } finally { rmSync(dir, { recursive: true, force: true }); }
});

/** The commands a crew's steps send, in order, answered ok. */
async function lines(build, n) {
  const said = [];
  let k = 0;
  const seats = Object.fromEntries(LABELS.slice(0, n).map((l) => [l, { cli: async (...words) => {
    said.push([l, ...words]);
    return words[0] === 'carry' && words[1] === 'offer' ? { ok: true, crew: `crew${++k}` } : { ok: true };
  } }]));
  const ids = { site: 'site', bents: ['b1', 'b2'], rails: ['r1', 'r2'], cloth: 'cloth' };
  const bodies = Object.fromEntries(LABELS.map((l) => [l, `${l}-body`]));
  const r = runner(seats, () => {});
  await build(r, bodies, ids);
  return said;
}

test('four and six keep the shade order: both bents, then both rails, then the cloth by four or six', async () => {
  for (const [build, n] of [[buildFour, 4], [buildSix, 6]]) {
    const said = await lines(build, n);
    const at = (pred) => said.findIndex(pred);
    const put = (slot) => at((w) => w[1] === 'part' && w[2] === 'put' && w[5] === slot);
    assert.ok(Math.max(put('bent_a'), put('bent_b')) < Math.min(put('rail_l'), put('rail_r')), `${n}: rails after both bents`);
    assert.ok(Math.max(put('rail_l'), put('rail_r')) < put('cloth'), `${n}: the cloth after both rails`);
    const clothCrew = said.filter((w) => w[1] === 'carry' && w[2] === 'grip' && w[3] === 'cloth');
    assert.equal(new Set(clothCrew.map((w) => w[0])).size, n, `${n}: all ${n} carry the cloth`);
    const walked = said.filter((w) => w[1] === 'carry' && w[2] === 'to' && /^14\.6,15$/.test(w.slice(4).join(' ')));
    assert.deepEqual(walked.map((w) => w[0]), ['ada'], `${n}: only the front's carry to walks the cloth's crew`);
    assert.equal(new Set(said.map((w) => w[0])).size, n, `${n}: every Soul sends its own commands`);
  }
});

test('the take-down takes the cloth off first and holds the bents while the rails come out', async () => {
  const said = await lines(takeDown, 4);
  const i = (pred) => said.findIndex(pred);
  const unseat = (part) => i((w) => w[1] === 'part' && w[2] === 'unseat' && w[4] === part);
  const holds = said.filter((w) => w[1] === 'carry' && w[2] === 'offer' && w.includes('--on'));
  assert.ok(unseat('cloth') < Math.min(unseat('r1'), unseat('r2')), 'the cloth off before either rail');
  assert.ok(said.indexOf(holds[1]) < Math.min(unseat('r1'), unseat('r2')), 'both bents held before the rails come out');
  assert.ok(Math.max(unseat('r1'), unseat('r2')) < Math.min(unseat('b1'), unseat('b2')), 'the bents last');
  // a rail is carried from between its end grips (the client's plain grip, #8997): each is laid by `carry set-down`, never
  // a put to the ground under its carriers; the cloth, its side carriers clear of its edge (#9022), and the bents go
  // back by a put to the ground
  const laid = said.filter((w) => w[1] === 'carry' && w[2] === 'set-down'), grounded = said.filter((w) => w[1] === 'part' && w[2] === 'put' && w.length === 5);
  assert.equal(laid.length, 2, 'both rails laid by a set-down');
  assert.deepEqual(grounded.map((w) => w[4]), ['19,15', '10,16.5', '10,13.5'], 'the cloth and the two bents put back by a put to the ground');
});

test('the rails\' and the cloth\'s carriers stand where the client\'s plain grip stands them: no distance of the driver\'s own (#7181, #8997)', async () => {
  for (const [build, n] of [[buildFour, 4], [buildSix, 6], [takeDown, 4]]) {
    const said = await lines(build, n);
    const rails = said.filter((w) => w[1] === 'carry' && w[2] === 'grip' && /^r[12]$/.test(w[3]));
    assert.ok(rails.length >= 4, `${build.name}: both rails gripped at both ends`);
    for (const w of rails) assert.ok(!w.includes('--from'), `${build.name}: ${w.join(' ')}`);
    const cloth = said.filter((w) => w[1] === 'carry' && w[2] === 'grip' && w[3] === 'cloth');
    const ends = cloth.filter((w) => /^(back|front)$/.test(w[4]));
    assert.equal(ends.length, 2, `${build.name}: the cloth gripped at both ends`);
    // The build and the take-down alike: no stand-in distance (#7310).
    for (const w of [...rails, ...cloth]) assert.ok(!w.includes('--from') && !w.includes('--out'), `${build.name}: ${w.join(' ')}`);
  }
});

test('each of the cloth\'s side carriers stands beside a grip of its own (#9022)', async () => {
  // The world pairs side carriers with the grips between the cloth's ends by where they stand along it: two beside the
  // same place were 0.37 to 0.50 m from the grips it gave them, and the six's take was refused out of reach.
  for (const [build, n] of [[buildFour, 4], [buildSix, 6], [takeDown, 4]]) {
    const said = await lines(build, n);
    const sides = said.filter((w) => w[1] === 'carry' && w[2] === 'grip' && w[3] === 'cloth' && !/^(back|front)$/.test(w[4]));
    assert.ok(sides.every((w) => w[4] === 'side'), `${build.name}: by its grip's number`);
    const numbers = sides.map((w) => Number(w[5]));
    assert.equal(new Set(numbers).size, numbers.length, `${build.name}: no two at one grip`);
    assert.deepEqual(numbers.sort(), n === 6 ? [1, 2, 3, 4] : [2, 3], build.name);
  }
  // the six's two who take no part in the take-down step aside once the cloth is in, before it starts
  const six = await lines(buildSix, 6), walks = six.filter((w) => w[1] === 'act');
  assert.deepEqual(walks.map((w) => w.slice(1)), AT.aside.map((p) => ['act', `walk:${p.join(',')}`, '--wait']));
  assert.deepEqual(walks.map((w) => w[0]), ['eve', 'fay']);
  assert.ok(six.indexOf(walks[0]) > six.findLastIndex((w) => w[1] === 'carry' && w[2] === 'leave'), 'after they let go of the cloth');
  // the cloth's grips between its ends, from its entry: as many as six carriers' sides
  const inner = Object.entries(entry('shade_cloth').points).filter(([k, p]) => p.role === 'grip' && !/back|front/.test(k));
  assert.equal(inner.length, 4);
});

test('the cloth passes between the bents\' posts (#7179)', () => {
  const cloth = entry('shade_cloth');
  assert.ok(between(cloth) > 0, `the cloth's outline inside the posts' inner faces: ${between(cloth)} mm to spare`);
});
