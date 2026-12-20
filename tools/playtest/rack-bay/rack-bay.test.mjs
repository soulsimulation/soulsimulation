// The Mars College camp template's own rack yard: exported with the Mars map, its copies are the construction kinds a
// crew builds with, the frames stand in the stand's slots, and each is named; without the map they are plain things.
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { REPO_ROOT } from '../../lib/paths.mjs';
import { exportFacts } from '../arena/new-engine/world.mjs';
import { AT, STEP_IN, TEMPLATE, SPARE, buildAndTakeDown, buildTwoBays, insideOf, spareFrame, stageBatch, takeDownTwoBays, templateFacts } from './rack-bay.mjs';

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

test("a beam's grips, its crew's stop and a frame's holders are the client's plain commands", async () => {
  // #8997: the client's own defaults build a bay under the keep-clear rule (#8406): `carry grip <beam> front|back`
  // stands a beam's carriers between its end grips, `carry to <crew> <bay> <slot>` stops the crew a body's room off the
  // beam's place, and a grip on a frame still being set in walks on to where it comes to rest. The playtest names none
  // of these itself: no --from or --out on a beam's or a holder's grip, no point for the stop before a beam's put, one grip a holder.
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
  for (const w of holds) assert.deepEqual(w.slice(3), [w[3]], `${w.join(' ')}: left or right and no word more`);
  // each beam is laid back by a set-down where it lay (#8978)
  const laid = (said) => said.filter((w) => w[0] === 'carry' && w[1] === 'set-down').map((w) => said.slice(0, said.indexOf(w)).findLast((v) => v[0] === 'carry' && v[1] === 'to')[3]);
  assert.deepEqual(laid(one.said), ['-3.7,20', '-4,20'], 'each beam comes down where it lay');
});

test('a holder who lets go of a frame in the take-down steps inside its bay, out of the frame\'s way (#9022)', async () => {
  // Left where it held (1.6 m along the frame, 0.5 m outside its bay: the stand's side for the bay's south frame), the
  // west holder stood 0.58 m from the frame's back carrier on its way to the stand, and the crew's walk ended
  // `goal-unreachable`. Each steps across the frame's line to STEP_IN inside, where its grip said it stood.
  assert.equal(insideOf([4.4, 24.052], [5.041, 24.552], [6.96, 24.552]), '4.4,25.552', 'the south frame\'s west holder: 1 m north of its line');
  assert.equal(insideOf([7.6, 27.948], [6.96, 27.448], [5.041, 27.448]), '7.6,26.448', 'the north frame\'s east holder: 1 m south of its line');
  assert.equal(insideOf(undefined, [0, 0], [1, 0]), null, 'no place known: no step');
  // where it steps is clear of the carriers' line by two bodies' room and a walk's 0.3 m end tolerance
  const [x, z] = insideOf([4.4, 24.052], [5.041, 24.552], [6.96, 24.552]).split(',').map(Number);
  assert.ok(Math.abs(z - 24.552) >= 0.56 + 0.3 && Math.abs(z - 24.552) === STEP_IN && x === 4.4);
  // The steps: each holder lets go, then walks there, before the frame is unseated; one walk each, by its own command.
  // a bay at 6,20: its frames' lines 1.448 m either side, each holder 0.5 m outside
  const where = { cy: [7.6, 21.948], di: [4.4, 21.948], ed: [4.4, 18.052], fy: [7.6, 18.052] };
  const ends = { f2: [[5.041, 21.448], [6.96, 21.448]], f1: [[5.041, 18.552], [6.96, 18.552]] };
  const said = [];
  const answer = (who, w) => (w[0] === 'carry' && w[1] === 'grip' && ['left', 'right'].includes(w[3]) ? { ok: true, to: where[who] }
    : w[0] === 'carry' && w[1] === 'grip' && /^f\d$/.test(w[2]) ? { ok: true, to: ends[w[2]][w[3] === 'back' ? 0 : 1] } : { ok: true, crew: 'c' });
  const r = { run: async (who, ...w) => { said.push([who, ...w]); return answer(who, w); }, both: async (...steps) => steps.map(([who, ...w]) => { said.push([who, ...w]); return answer(who, w); }) };
  await buildAndTakeDown(r, Object.fromEntries(['ada', 'bo', 'cy', 'di', 'ed', 'fy'].map((n) => [n, `body-${n}`])), { bay: 'bay', stand: 'stand', fa: 'f1', fb: 'f2', beams: ['b1', 'b2'] });
  const walks = said.filter((w) => w[1] === 'act');
  assert.deepEqual(walks, [['cy', 'act', 'walk:7.6,20.448', '--wait'], ['di', 'act', 'walk:4.4,20.448', '--wait'], ['ed', 'act', 'walk:4.4,19.552', '--wait'], ['fy', 'act', 'walk:7.6,19.552', '--wait']]);
  // the first frame's holders, still in the bay as the second's step in, are two bodies' room and 0.3 m from them
  const pt = (who) => walks.find((w) => w[0] === who)[2].slice(5).split(',').map(Number);
  for (const [a, b] of [['cy', 'fy'], ['di', 'ed']]) assert.ok(Math.hypot(pt(a)[0] - pt(b)[0], pt(a)[1] - pt(b)[1]) >= 0.56 + 0.3, `${a} and ${b}`);
  for (const [who, f] of [['cy', 'f2'], ['ed', 'f1']]) {
    const k = said.findIndex((w) => w[0] === who && w[1] === 'act'), leave = said.findLastIndex((w, j) => j < k && w[0] === who && w[2] === 'leave');
    const unseat = said.findIndex((w) => w[1] === 'part' && w[2] === 'unseat' && w[4] === f);
    assert.ok(leave >= 0 && leave < k && k < unseat, `${who}: lets go, steps in, then the frame comes out`);
  }
});
