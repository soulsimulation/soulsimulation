// The Mars College camp template's own rack yard: exported with the Mars map, its copies are the construction kinds a
// crew builds with, the frames stand in the stand's slots, and each is named; without the map they are plain things.
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { REPO_ROOT } from '../../lib/paths.mjs';
import { exportFacts } from '../arena/new-engine/world.mjs';
import { AT, TEMPLATE, SPARE, buildAndTakeDown, buildTwoBays, runner, spareFrame, stageBatch, takeDownTwoBays, templateFacts } from './rack-bay.mjs';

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

test("a beam's grips, its crew's stop and a frame's holders are the client's plain commands", async () => {
  // #8997: the client's own defaults build a bay under the keep-clear rule (#8406): `carry grip <beam> front|back`
  // stands a beam's carriers between its end grips, `carry to <crew> <bay> <slot>` stops the crew a body's room off the
  // beam's place, and a grip on a frame still being set in walks on to where it comes to rest. The playtest names none
  // of these itself: no --from or --out on a beam's grip, no point for the stop before a beam's put, one grip a holder.
  const record = () => { const said = []; return { said, r: { run: async (who, ...w) => { said.push(w); return { ok: true, crew: 'c' }; }, both: async (...steps) => { for (const s of steps) said.push(s.slice(1)); return steps.map(() => ({ ok: true })); } } }; };
  const bodies = Object.fromEntries(['ada', 'bo', 'cy', 'di', 'ed', 'fy'].map((n) => [n, `body-${n}`]));
  const one = record();
  await buildAndTakeDown(one.r, bodies, { bay: 'bay', stand: 'stand', fa: 'f1', fb: 'f2', beams: ['b1', 'b2'] });
  const six = record();
  const ids = { bays: [1, 2].map((k) => ({ bay: `bay${k}`, fa: `f${k}a`, fb: `f${k}b`, beams: [1, 2, 3, 4].map((j) => `b${k}${j}`) })), tall: 'tall', stands: ['s1', 's2'] };
  const homes = Object.fromEntries(ids.bays.flatMap((b) => b.beams.map((x) => [x, '0,0']))), stands = Object.fromEntries(ids.bays.flatMap((b) => [[b.fa, ['s1', 'frame_1']], [b.fb, ['s1', 'frame_2']]]));
  await buildTwoBays(six.r, bodies, ids);
  await takeDownTwoBays(six.r, bodies, ids, homes, stands);
  const all = [...one.said, ...six.said];
  const beamGrips = all.filter((w) => w[0] === 'carry' && w[1] === 'grip' && /^b\d+$/.test(w[2]));
  assert.equal(beamGrips.length, 8 + 32, 'two carriers a beam, in and out: 2 beams in one bay, 8 in two');
  for (const w of beamGrips) assert.deepEqual(w.slice(3), [w[3]], `${w.join(' ')}: front or back and no word more`);
  for (const said of [one.said, six.said]) {
    const puts = said.map((w, k) => [w, k]).filter(([w]) => w[0] === 'part' && w[1] === 'put' && /^beam_/.test(w.at(-1)));
    for (const [put, k] of puts) {
      const to = said.slice(0, k).findLast((w) => w[0] === 'carry' && w[1] === 'to');
      assert.deepEqual(to.slice(3), put.slice(3), `the stop before ${put.join(' ')} is carry to its bay and slot`);
    }
    assert.ok(puts.length >= 2);
  }
  // each pair of holders grips once each time it takes a frame over: in and out of one bay, in and out of two
  const holds = all.filter((w) => w[0] === 'carry' && w[1] === 'grip' && ['left', 'right'].includes(w[3]) && /^f/.test(w[2]));
  assert.equal(holds.length, 2 * (4 + 8));
  // each beam is laid back by a set-down where it lay (#8978)
  const laid = (said) => said.filter((w) => w[0] === 'carry' && w[1] === 'set-down').map((w) => said.slice(0, said.indexOf(w)).findLast((v) => v[0] === 'carry' && v[1] === 'to')[3]);
  assert.deepEqual(laid(one.said), ['-3.7,20', '-4,20'], 'each beam comes down where it lay');
});
