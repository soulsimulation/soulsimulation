// The Mars College camp template's own rack yard: exported with the Mars map, its copies are the construction kinds a
// crew builds with, the frames stand in the stand's slots, and each is named; without the map they are plain things.
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { REPO_ROOT } from '../../lib/paths.mjs';
import { exportFacts } from '../arena/new-engine/world.mjs';
import { AT, AT6, BEAM_FROM, BEAM_LINE, BEAM_OUT, HOLD_OUT, beamMouth, holdStill, TEMPLATE, SPARE, buildAndTakeDown, buildTwoBays, runner, spareFrame, stageBatch, takeDownTwoBays, templateFacts } from './rack-bay.mjs';

test('the template exports its yard in the construction kinds, frames in the stand, each named', () => {
  const dir = mkdtempSync(join(REPO_ROOT, '.local', 'rack-yard-'));
  try {
    const f = JSON.parse(readFileSync(templateFacts({ out: dir }), 'utf8'));
    const kind = Object.fromEntries(f.kinds.map((k) => [k.ref, k.name]));
    const yard = f.things.filter((t) => /^mars:(frame_stand|rack_upright|rack_beam|rack_bay)$/.test(kind[t.ref]));
    assert.deepEqual(yard.map((t) => [t.name, kind[t.ref]]).sort(), [
      ['frame-stand', 'mars:frame_stand'], ['rack-bay', 'mars:rack_bay'], ['rack-beam-1', 'mars:rack_beam'], ['rack-beam-2', 'mars:rack_beam'],
      ['rack-beam-3', 'mars:rack_beam'], ['rack-beam-4', 'mars:rack_beam'],
      ['rack-frame-1', 'mars:rack_upright'], ['rack-frame-2', 'mars:rack_upright']]);
    const by = Object.fromEntries(yard.map((t) => [t.name, t]));
    assert.deepEqual(by['frame-stand'].slots.map((s) => [s.n, s.id]), [[1, 'frame_1'], [2, 'frame_2']], "the stand's slots in its entry's order");
    for (const [n, k] of [['rack-frame-1', 1], ['rack-frame-2', 2]]) {
      assert.equal(by[n].parent, by['frame-stand'].id);
      assert.equal(by[n].slot.n, k);
    }
    assert.deepEqual(by['rack-bay'].world.slice(0, 3), [AT.bay[0] * 1000, 0, AT.bay[1] * 1000]);
    // the template alone, with no map, keeps the yard as plain things of its own defs
    const bare = JSON.parse(readFileSync(exportFacts(TEMPLATE, join(dir, 'bare.facts.json')), 'utf8'));
    assert.equal(bare.kinds.find((k) => k.ref === 'mars-rack-frame@1').name, 'eden:mars_rack_frame');
  } finally { rmSync(dir, { recursive: true, force: true }); }
});

test('a staged yard names each thing by its title, never by a field of plain text', () => {
  const ops = stageBatch('g-1');
  assert.deepEqual(ops.map((o) => o.title), ['frame stand', 'rack frame 1', 'rack frame 2', 'rack beam 1', 'rack beam 2', 'rack bay']);
  assert.ok(ops.every((o) => o.fields === undefined));
});

test('spareFrame keeps fractional metres and refreshes each participant before naming a new frame', async () => {
  const creatorCalls = [], soulCalls = [], refreshed = new Set(), queried = new Set(), at = { spare: [-3.275, 17.625] };
  const god = async (...words) => {
    creatorCalls.push(words);
    if (words[0] === 'describe') return { ok: true, nodes: [{ id: 'ground-copy', kind: 'souls:ground' }] };
    assert.deepEqual(words, ['place', 'mars:rack_upright', '--in', 'ground-copy', '--at', '-3.275,0,17.625', '--title', SPARE]);
    return { ok: true };
  };
  const run = async (...words) => { soulCalls.push(words); if (words[1] === 'look') refreshed.add(words[0]); if (words[1] === 'carry' && words[2] === 'grip') assert.deepEqual([...queried].sort(), ['ada', 'bo'], 'both carriers must see the new frame before either grips it'); return { ok: true, ...(words[1] === 'carry' && words[2] === 'offer' ? { crew: 'crew-copy' } : {}) }; };
  const seats = Object.fromEntries(['ada', 'bo'].map((label) => [label, { cli: async () => {
    assert(refreshed.has(label), 'a stale participant copy must be refreshed before querying');
    queried.add(label);
    return { answers: [{ found: [{ id: 'spare-copy', name: SPARE, kind: 'mars:rack_upright' }] }] };
  } }]));
  const result = await spareFrame(god, { run, both: async (...calls) => Promise.all(calls.map((c) => run(...c))) }, seats, { bo: 'bo-body-copy' }, at);
  assert.equal(creatorCalls.length, 2);
  assert.equal(result.seen[0].id, 'spare-copy');
  assert(soulCalls.some((c) => c[1] === 'carry' && c[2] === 'to' && c[4] === '-1.775,17.625'));
  assert(soulCalls.some((c) => c[1] === 'carry' && c[2] === 'set-down' && c[3] === 'crew-copy'));
});

// #8978: a crew's step is taken only clear of every other body (#8406), so a beam's carriers must pass the frames'
// holders with two bodies' room. The holders stand HOLD_OUT beyond the frames' planes; the carriers stand along the
// beam, `--from` its middle. On the beam's own places (no `--from`, 1.711 m out) or 1.45 m out they walked into a
// holder and the crew stood until its walk ended `goal-unreachable`.
const steps = async (play) => {
  const said = [];
  const seats = Object.fromEntries(['ada', 'bo', 'cy', 'di', 'ed', 'fy'].map((l) => [l, { cli: async (...words) => {
    said.push(words);
    return words[0] === 'carry' && words[1] === 'offer' ? { ok: true, crew: `crew-${said.length}` } : { ok: true };
  } }]));
  await play(runner(seats, () => {}, Date.now(), { go: () => '0' }), Object.fromEntries(Object.keys(seats).map((l) => [l, `${l}-body`])));
  return said;
};
const beamGrips = (said, beams) => said.filter((w) => w[0] === 'carry' && w[1] === 'grip' && beams.includes(w[2]));

test("a beam's carriers stand inside the frames' planes, two bodies' room from the frames' holders, in every beam grip", async () => {
  const bay = JSON.parse(readFileSync(join(REPO_ROOT, 'content/kinds/construction/rack_bay.json'), 'utf8'));
  const plane = bay.slots.upright_b.at_mm[2] / 1000;        // a frame's plane from the bay's middle, along its beams (m)
  const APART = 0.56;                                       // two standard bodies' centres at least (sizes.rs, `apart_mm`)
  const most = plane + Number(HOLD_OUT) - APART;            // the furthest along the beam a carrier passes a holder clear
  assert.ok(Number(BEAM_FROM) <= most, `${BEAM_FROM} m from the beam's middle is within ${APART} m of a frame's holder (at most ${most.toFixed(3)})`);
  const one = await steps((r, bodies) => buildAndTakeDown(r, bodies, { bay: 'bay', stand: 'stand', fa: 'f1', fb: 'f2', beams: ['b1', 'b2'] }));
  const ids = { bays: [1, 2].map((k) => ({ bay: `bay${k}`, fa: `f${k}a`, fb: `f${k}b`, beams: [1, 2, 3, 4].map((b) => `b${k}${b}`) })), tall: 'tall', stands: ['s1', 's2'] };
  const homes = Object.fromEntries(ids.bays.flatMap((b) => b.beams.map((x) => [x, '0,0']))), stands = Object.fromEntries(ids.bays.flatMap((b) => [[b.fa, ['s1', 'frame_1']], [b.fb, ['s1', 'frame_2']]]));
  const six = await steps(async (r, bodies) => { await buildTwoBays(r, bodies, ids); await takeDownTwoBays(r, bodies, ids, homes, stands); });
  const grips = [...beamGrips(one, ['b1', 'b2']), ...beamGrips(six, ids.bays.flatMap((b) => b.beams))];
  assert.equal(grips.length, 2 * 2 * 2 + 2 * 8 * 2, 'each beam is gripped by two, to go in and to come out');
  // Each beam is put in from the bay's mouth: its crew's middle beside the slot's line, a body's radius and the beam's
  // half width clear of where the beam goes (a carrier standing there is refused `site.occupied`).
  const beam = JSON.parse(readFileSync(join(REPO_ROOT, 'content/kinds/construction/rack_beam.json'), 'utf8'));
  assert.equal(BEAM_LINE * 1000, bay.slots.beam_low_r.at_mm[0]);
  assert.ok(Number(BEAM_OUT) * 1000 > 280 + beam.geometry.bounds_mm[0] / 2, `${BEAM_OUT} m off the beam's line leaves a standard body (280 mm) on its place`);
  assert.equal(beamMouth([6, 20], 'beam_low_l'), '4.978,20');
  assert.equal(beamMouth([6, 20], 'beam_high_r'), '7.022,20');
  const putFrom = (said, beams, at) => beams.map((b) => {
    const put = said.findIndex((w, k) => w[0] === 'part' && w[1] === 'put' && /^beam_/.test(w.at(-1)) && said.slice(0, k).findLast((v) => v[0] === 'part' && v[1] === 'take')?.[3] === b);
    const to = said.slice(0, put).findLast((w) => w[0] === 'carry' && w[1] === 'to');
    return [to[3], at(b, said[put].at(-1))];
  });
  for (const [to, want] of [...putFrom(one, ['b1', 'b2'], (_, slot) => beamMouth(AT.bay, slot)), ...putFrom(six, ids.bays.flatMap((b) => b.beams), (b, slot) => beamMouth(AT6.bays[Number(b[1]) - 1], slot))]) assert.equal(to, want, "a beam's last carry before its put ends at its own bay's mouth");
  // Each beam is laid back by a set-down where it lay: its carriers stand along it, where a put to the ground has no room.
  const laid = (said) => said.filter((w) => w[0] === 'carry' && w[1] === 'set-down').map((w) => said.slice(0, said.indexOf(w)).findLast((v) => v[0] === 'carry' && v[1] === 'to')[3]);
  assert.deepEqual(laid(one), ['-3.7,20', '-4,20'], 'each beam comes down where it lay');
  assert.equal(laid(six).filter((to) => to === '0,0').length, 8, "each of the six's beams comes down at its home");
  assert.ok(![...one, ...six].some((w) => w[0] === 'part' && w[1] === 'put' && w.length === 4 && /^-?[\d.]+,-?[\d.]+$/.test(w[3])), 'no beam is put to a point on the ground');
  for (const w of grips) {
    const from = w.indexOf('--from');
    assert.ok(from > 0, `${w.join(' ')}: names no --from, so the carrier stands at the beam's own place, beyond its end`);
    assert.ok(Number(w[from + 1]) <= most, `${w.join(' ')}: within ${APART} m of a frame's holder`);
  }
});

test("a frame's holders grip again until their places stop moving", async () => {
  // A grip sent while the frame is set in names a place where the frame was on its way (#8978: 0.8 m off, in the way
  // of the beams' carriers); the next names the frame's own, and one more shows it has stopped moving.
  const grips = [['ed', 'carry', 'grip', 'f1', 'left', '--out', HOLD_OUT], ['fy', 'carry', 'grip', 'f1', 'right', '--out', HOLD_OUT]];
  const told = (places) => { const said = []; return { said, both: async (...steps) => { said.push(steps); const p = places[Math.min(said.length, places.length) - 1]; return p.map((to) => ({ ok: true, to })); } }; };
  const late = told([[[4.407, 18.856], [7.603, 18.954]], [[4.4, 18.052], [7.6, 18.052]]]);
  await holdStill(late.both, grips);
  assert.equal(late.said.length, 3, 'a place that moved is named once more');
  assert.deepEqual(late.said[2], grips);
  const still = told([[[4.4, 18.052], [7.6, 18.052]]]);
  await holdStill(still.both, grips);
  assert.equal(still.said.length, 2);
  let k = 0;
  await assert.rejects(holdStill(async () => [{ ok: true, to: [k++, 0] }, { ok: true, to: [0, 0] }], grips), /kept moving/);
});
